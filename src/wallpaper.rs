use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperEntry {
    pub id: String,
    pub path: String,
    pub thumb: String,
    pub name: String,
    pub r#type: String,
    pub suggested_scheme: String,
    pub suggested_mode: String,
    pub dominant_color: String,
    #[serde(default)]
    pub mtime: u64,
    #[serde(default)]
    pub size: u64,
}

pub fn get_cache_dir() -> PathBuf {
    let base = std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".cache")
        });
    base.join("twili")
}

pub fn get_thumbs_dir() -> PathBuf {
    get_cache_dir().join("thumbs")
}

pub fn get_catalog_file() -> PathBuf {
    get_cache_dir().join("wallpapers.json")
}

pub fn get_default_wallpapers_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let default_dir = PathBuf::from(&home).join("Pictures").join("Wallpapers");
    if default_dir.is_dir() {
        default_dir
    } else {
        PathBuf::from(home).join("Pictures")
    }
}

pub fn compute_file_id(path: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    path.to_string_lossy().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn is_video_extension(ext: &str) -> bool {
    matches!(ext, "mp4" | "webm" | "mkv")
}

fn is_image_extension(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "png" | "webp")
}

fn is_supported_wallpaper(path: &Path) -> Option<(&'static str, String)> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())?;

    if is_video_extension(&ext) {
        Some(("video", ext))
    } else if is_image_extension(&ext) {
        Some(("image", ext))
    } else {
        None
    }
}

fn collect_wallpaper_files(dir: &Path, files: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                // Ignore hidden directories like .git
                if !entry
                    .file_name()
                    .to_str()
                    .map(|s| s.starts_with('.'))
                    .unwrap_or(false)
                {
                    collect_wallpaper_files(&p, files);
                }
            } else if p.is_file() {
                if is_supported_wallpaper(&p).is_some() {
                    files.push(p);
                }
            }
        }
    }
}

fn compute_chromatic_properties(
    sample_img: &image::RgbImage,
) -> (String, String, String) {
    let mut rg_vals = Vec::with_capacity(128 * 128);
    let mut yb_vals = Vec::with_capacity(128 * 128);
    let mut total_r: f64 = 0.0;
    let mut total_g: f64 = 0.0;
    let mut total_b: f64 = 0.0;

    let mut max_sat = -1.0;
    let mut dominant_r = 26u8;
    let mut dominant_g = 27u8;
    let mut dominant_b = 38u8;

    for pixel in sample_img.pixels() {
        let r = pixel[0] as f64;
        let g = pixel[1] as f64;
        let b = pixel[2] as f64;
        total_r += r;
        total_g += g;
        total_b += b;

        let rg = r - g;
        let yb = 0.5 * (r + g) - b;
        rg_vals.push(rg);
        yb_vals.push(yb);

        // Track dominant chromatic color
        let rf = r / 255.0;
        let gf = g / 255.0;
        let bf = b / 255.0;
        let max = rf.max(gf).max(bf);
        let min = rf.min(gf).min(bf);
        let delta = max - min;
        if max > 0.15 && max < 0.95 {
            let sat = if max > 0.0 { delta / max } else { 0.0 };
            if sat > max_sat {
                max_sat = sat;
                dominant_r = pixel[0];
                dominant_g = pixel[1];
                dominant_b = pixel[2];
            }
        }
    }

    let n = rg_vals.len() as f64;
    let mean_rg = rg_vals.iter().sum::<f64>() / n;
    let mean_yb = yb_vals.iter().sum::<f64>() / n;

    let var_rg = rg_vals.iter().map(|&x| (x - mean_rg).powi(2)).sum::<f64>() / n;
    let var_yb = yb_vals.iter().map(|&x| (x - mean_yb).powi(2)).sum::<f64>() / n;

    let std_rg = var_rg.sqrt();
    let std_yb = var_yb.sqrt();

    let std_rgyb = (std_rg * std_rg + std_yb * std_yb).sqrt();
    let mean_rgyb = (mean_rg * mean_rg + mean_yb * mean_yb).sqrt();

    // Hasler & Süsstrunk metric
    let colorfulness = std_rgyb + 0.3 * mean_rgyb;

    let suggested_scheme = if colorfulness < 10.0 {
        "scheme-neutral".to_string()
    } else if colorfulness < 20.0 {
        "scheme-content".to_string()
    } else {
        "scheme-tonal-spot".to_string()
    };

    // 1x1 downsampling tone / luminance (CIE L* / HCT Tone approximation)
    let avg_r = total_r / n / 255.0;
    let avg_g = total_g / n / 255.0;
    let avg_b = total_b / n / 255.0;

    let to_linear = |c: f64| -> f64 {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };

    let y = 0.2126 * to_linear(avg_r) + 0.7152 * to_linear(avg_g) + 0.0722 * to_linear(avg_b);
    let tone = if y > 0.008856 {
        116.0 * y.cbrt() - 16.0
    } else {
        903.3 * y
    };

    let suggested_mode = if tone > 60.0 {
        "light".to_string()
    } else {
        "dark".to_string()
    };

    if max_sat < 0.0 {
        // Fallback to mean color if image is completely monochrome
        dominant_r = (avg_r * 255.0) as u8;
        dominant_g = (avg_g * 255.0) as u8;
        dominant_b = (avg_b * 255.0) as u8;
    }

    let dominant_color = format!("#{:02x}{:02x}{:02x}", dominant_r, dominant_g, dominant_b);

    (suggested_scheme, suggested_mode, dominant_color)
}

fn generate_video_thumbnail(video_path: &Path, thumb_path: &Path) -> Result<(), String> {
    if let Some(p) = thumb_path.parent() {
        let _ = fs::create_dir_all(p);
    }

    // Try at second 00:00:02 first
    let res = Command::new("ffmpeg")
        .args([
            "-y",
            "-ss",
            "00:00:02",
            "-i",
            video_path.to_str().unwrap(),
            "-vframes",
            "1",
            "-vf",
            "scale=360:200:force_original_aspect_ratio=decrease",
            thumb_path.to_str().unwrap(),
        ])
        .output();

    if let Ok(out) = res {
        if out.status.success() && thumb_path.is_file() {
            return Ok(());
        }
    }

    // Fallback to second 00:00:00 if video is short
    let res2 = Command::new("ffmpeg")
        .args([
            "-y",
            "-ss",
            "00:00:00",
            "-i",
            video_path.to_str().unwrap(),
            "-vframes",
            "1",
            "-vf",
            "scale=360:200:force_original_aspect_ratio=decrease",
            thumb_path.to_str().unwrap(),
        ])
        .output()
        .map_err(|e| format!("Fallo al invocar ffmpeg: {}", e))?;

    if res2.status.success() && thumb_path.is_file() {
        Ok(())
    } else {
        Err(format!(
            "ffmpeg error: {}",
            String::from_utf8_lossy(&res2.stderr)
        ))
    }
}

pub fn scan_wallpapers(dir_opt: Option<&Path>) -> Result<Vec<WallpaperEntry>, String> {
    let start_instant = std::time::Instant::now();
    let default_dir = get_default_wallpapers_dir();
    let scan_dir = dir_opt.unwrap_or(&default_dir);

    if !scan_dir.is_dir() {
        return Err(format!(
            "El directorio de wallpapers no existe: {}",
            scan_dir.display()
        ));
    }

    let cache_dir = get_cache_dir();
    let thumbs_dir = get_thumbs_dir();
    fs::create_dir_all(&thumbs_dir).map_err(|e| e.to_string())?;

    // Load existing cache
    let catalog_path = get_catalog_file();
    let mut cached_map: HashMap<String, WallpaperEntry> = HashMap::new();
    if let Ok(content) = fs::read_to_string(&catalog_path) {
        if let Ok(entries) = serde_json::from_str::<Vec<WallpaperEntry>>(&content) {
            for entry in entries {
                cached_map.insert(entry.path.clone(), entry);
            }
        }
    }

    let mut files = Vec::new();
    collect_wallpaper_files(scan_dir, &mut files);
    files.sort();

    let mut result_entries = Vec::with_capacity(files.len());
    let mut cached_hits = 0;
    let mut processed_new = 0;

    for file in &files {
        let meta = match fs::metadata(file) {
            Ok(m) => m,
            Err(_) => continue,
        };

        let size = meta.len();
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let canonical_str = file
            .canonicalize()
            .unwrap_or_else(|_| file.clone())
            .to_string_lossy()
            .to_string();

        let (kind, _) = match is_supported_wallpaper(file) {
            Some(k) => k,
            None => continue,
        };

        let name = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("wallpaper")
            .to_string();

        let id = compute_file_id(file);
        let thumb_path = thumbs_dir.join(format!("{}.webp", id));
        let thumb_str = thumb_path.to_string_lossy().to_string();

        // Check if cached entry is valid
        if let Some(cached) = cached_map.get(&canonical_str) {
            if cached.mtime == mtime && cached.size == size && thumb_path.is_file() {
                result_entries.push(cached.clone());
                cached_hits += 1;
                continue;
            }
        }

        // Process thumbnail & chromatic properties
        let sample_img = if kind == "video" {
            if let Err(e) = generate_video_thumbnail(file, &thumb_path) {
                eprintln!("Advertencia: no se pudo generar miniatura para {}: {}", file.display(), e);
                continue;
            }
            match image::open(&thumb_path) {
                Ok(img) => img.resize_exact(128, 128, image::imageops::FilterType::Triangle).to_rgb8(),
                Err(e) => {
                    eprintln!("Error leyendo thumbnail generado {}: {}", thumb_path.display(), e);
                    continue;
                }
            }
        } else {
            // Static image
            let img = match image::open(file) {
                Ok(i) => i,
                Err(e) => {
                    eprintln!("Advertencia: error abriendo imagen {}: {}", file.display(), e);
                    continue;
                }
            };
            let thumb = img.thumbnail(360, 200);
            if let Err(e) = thumb.save(&thumb_path) {
                eprintln!("Error guardando miniatura WebP {}: {}", thumb_path.display(), e);
                continue;
            }
            thumb.resize_exact(128, 128, image::imageops::FilterType::Triangle).to_rgb8()
        };

        let (suggested_scheme, suggested_mode, dominant_color) =
            compute_chromatic_properties(&sample_img);

        let entry = WallpaperEntry {
            id,
            path: canonical_str,
            thumb: thumb_str,
            name,
            r#type: kind.to_string(),
            suggested_scheme,
            suggested_mode,
            dominant_color,
            mtime,
            size,
        };

        result_entries.push(entry);
        processed_new += 1;
    }

    // Atomic write of catalog JSON
    let tmp_path = cache_dir.join(format!("wallpapers.json.tmp.{}", std::process::id()));
    let json_bytes = serde_json::to_vec_pretty(&result_entries).map_err(|e| e.to_string())?;
    fs::write(&tmp_path, json_bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, &catalog_path).map_err(|e| e.to_string())?;

    let elapsed = start_instant.elapsed();
    eprintln!(
        "twili wallpaper scan: {} fondos catalogados ({} en caché, {} procesados) en {:?}",
        result_entries.len(),
        cached_hits,
        processed_new,
        elapsed
    );

    Ok(result_entries)
}

pub fn list_wallpapers() -> Result<(), String> {
    let catalog_path = get_catalog_file();
    if !catalog_path.is_file() {
        // Trigger auto-scan if catalog does not exist
        let entries = scan_wallpapers(None)?;
        let json = serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?;
        println!("{}", json);
        return Ok(());
    }

    let content = fs::read_to_string(&catalog_path).map_err(|e| e.to_string())?;
    println!("{}", content);
    Ok(())
}

pub fn set_wallpaper(
    target_path: &Path,
    mode_arg: &str,
    scheme_arg: Option<&str>,
) -> Result<(), String> {
    let canonical = target_path
        .canonicalize()
        .map_err(|e| format!("Archivo no encontrado: {}: {}", target_path.display(), e))?;

    let (kind, _) = is_supported_wallpaper(&canonical)
        .ok_or_else(|| format!("Formato no soportado para wallpaper: {}", canonical.display()))?;

    // Look up entry in catalog for suggested properties
    let catalog_path = get_catalog_file();
    let mut matching_entry: Option<WallpaperEntry> = None;
    if let Ok(content) = fs::read_to_string(&catalog_path) {
        if let Ok(entries) = serde_json::from_str::<Vec<WallpaperEntry>>(&content) {
            let canon_str = canonical.to_string_lossy();
            let stem = canonical.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            for e in entries {
                let e_stem = Path::new(&e.path).file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if e.path == canon_str || (!stem.is_empty() && stem == e_stem) {
                    matching_entry = Some(e);
                    break;
                }
            }
        }
    }

    let resolved_mode = if mode_arg == "auto" {
        matching_entry
            .as_ref()
            .map(|e| e.suggested_mode.as_str())
            .unwrap_or("dark")
    } else {
        mode_arg
    };

    let resolved_scheme = scheme_arg.or_else(|| {
        matching_entry.as_ref().map(|e| e.suggested_scheme.as_str())
    });

    // 1. Dispatch to skwd wall apply
    let wall_type = if kind == "video" { "video" } else { "static" };
    let json_payload = format!(
        r#"{{"path":"{}","type":"{}"}}"#,
        canonical.to_string_lossy(),
        wall_type
    );

    let skwd_status = Command::new("skwd")
        .args(["wall", "apply", &json_payload])
        .status();

    match skwd_status {
        Ok(s) if s.success() => {
            eprintln!("skwd: Fondo aplicado correctamente ({})", wall_type);
        }
        Ok(s) => {
            eprintln!("skwd advierte: código de salida {:?}", s.code());
        }
        Err(e) => {
            eprintln!("Advertencia: no se pudo invocar skwd: {}", e);
        }
    }

    // 2. Theming: Use thumbnail if video (never raw video), or original path if static image
    let theme_source = if kind == "video" {
        let entry_thumb = matching_entry
            .as_ref()
            .map(|e| PathBuf::from(&e.thumb))
            .filter(|p| p.is_file());

        match entry_thumb {
            Some(p) => p,
            None => {
                let id = compute_file_id(&canonical);
                let thumb_path = get_thumbs_dir().join(format!("{}.webp", id));
                if !thumb_path.is_file() {
                    let _ = fs::create_dir_all(get_thumbs_dir());
                    let _ = generate_video_thumbnail(&canonical, &thumb_path);
                }
                if thumb_path.is_file() {
                    thumb_path
                } else {
                    return Err(format!(
                        "No se pudo generar miniatura para el video: {}",
                        canonical.display()
                    ));
                }
            }
        }
    } else {
        canonical.clone()
    };

    crate::theme::apply_theme_from_wallpaper(&theme_source, resolved_mode, resolved_scheme)?;

    println!(
        "twili wallpaper set: '{}' aplicado (modo: {}, esquema: {})",
        canonical.display(),
        resolved_mode,
        resolved_scheme.unwrap_or("scheme-tonal-spot")
    );

    Ok(())
}
