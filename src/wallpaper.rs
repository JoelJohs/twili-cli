use crate::theme;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::os::unix::io::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<HashMap<String, String>>,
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
    let thumbs = get_cache_dir().join("thumbnails");
    if !thumbs.exists() {
        let old = get_cache_dir().join("thumbs");
        if old.is_dir() {
            #[cfg(unix)]
            let _ = std::os::unix::fs::symlink(&old, &thumbs);
        }
    }
    thumbs
}

pub fn get_catalog_file() -> PathBuf {
    get_cache_dir().join("wallpapers.json")
}

pub fn get_raw_wallpapers_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Pictures").join("raw")
}

pub fn get_default_wallpapers_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let data_home = std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"));
    let candidates = [
        PathBuf::from(&home).join("Pictures").join("Wallpapers"),
        PathBuf::from(&data_home).join("twili").join("wallpapers"),
    ];
    let mut dirs = Vec::new();
    for dir in candidates {
        if dir.is_dir() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

pub fn get_default_wallpapers_dir() -> PathBuf {
    get_default_wallpapers_dirs()
        .into_iter()
        .next()
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            let data_home = std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share"));
            PathBuf::from(data_home).join("twili").join("wallpapers")
        })
}

pub fn compute_file_id(path: &Path) -> String {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut hasher = DefaultHasher::new();
    canonical.to_string_lossy().hash(&mut hasher);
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
                let hidden = entry
                    .file_name()
                    .to_str()
                    .map(|s| s.starts_with('.'))
                    .unwrap_or(false);
                if !hidden {
                    collect_wallpaper_files(&p, files);
                }
            } else if p.is_file() && is_supported_wallpaper(&p).is_some() {
                files.push(p);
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
    let scan_dirs: Vec<PathBuf> = if let Some(d) = dir_opt {
        if !d.is_dir() {
            return Err(format!(
                "El directorio de wallpapers no existe: {}",
                d.display()
            ));
        }
        vec![d.to_path_buf()]
    } else {
        let dirs = get_default_wallpapers_dirs();
        if dirs.is_empty() {
            return Err(format!(
                "El directorio de wallpapers no existe: {}",
                get_default_wallpapers_dir().display()
            ));
        }
        dirs
    };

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
    for dir in &scan_dirs {
        collect_wallpaper_files(dir, &mut files);
    }
    files.sort();
    files.dedup();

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

        let palette = extract_matugen_palette(&thumb_path, &suggested_mode, Some(&suggested_scheme));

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
            palette,
        };

        result_entries.push(entry);
        processed_new += 1;
    }

    // Atomic write of catalog JSON
    // A custom --dir scan only replaces entries inside that directory; keep the rest of the catalog.
    if let Some(d) = dir_opt {
        let scan_root = d
            .canonicalize()
            .unwrap_or_else(|_| d.to_path_buf());
        for (path, entry) in cached_map.drain() {
            let p = Path::new(&path);
            let canonical = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
            if !canonical.starts_with(&scan_root) {
                result_entries.push(entry);
            }
        }
    }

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

pub fn mpvpaper_socket_path() -> PathBuf {
    let runtime = std::env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("/tmp/twili-{}", unsafe { libc::getuid() }));
    PathBuf::from(runtime).join("twili-mpvpaper.sock")
}

pub fn active_wallpaper_state_path() -> PathBuf {
    let base = std::env::var("XDG_STATE_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".local/state")
        });
    base.join("twili").join("active_wallpaper")
}

pub fn load_active_wallpaper() -> Option<PathBuf> {
    let raw = fs::read_to_string(active_wallpaper_state_path()).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let p = PathBuf::from(trimmed);
    p.is_file().then_some(p)
}

pub fn save_active_wallpaper(path: &Path) {
    let state_path = active_wallpaper_state_path();
    let payload = format!("{}\n", path.to_string_lossy());
    let _ = theme::atomic_write_bytes(&state_path, payload.as_bytes(), 0o644);
}

pub fn send_mpv_ipc(cmd: &serde_json::Value) -> Result<(), String> {
    let sock = mpvpaper_socket_path();
    let mut stream = UnixStream::connect(&sock)
        .map_err(|e| format!("No se pudo conectar a {}: {}", sock.display(), e))?;
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let mut line = serde_json::to_string(cmd).map_err(|e| e.to_string())?;
    line.push('\n');
    stream.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())
}

pub fn set_mpvpaper_paused(paused: bool) -> bool {
    send_mpv_ipc(&serde_json::json!({ "command": ["set_property", "pause", paused] })).is_ok()
}

pub fn is_mpvpaper_alive() -> bool {
    send_mpv_ipc(&serde_json::json!({ "command": ["get_property", "pid"] })).is_ok()
}

struct MpvpaperLockGuard {
    _file: File,
}

impl Drop for MpvpaperLockGuard {
    fn drop(&mut self) {
        unsafe {
            libc::flock(self._file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

fn acquire_mpvpaper_lock() -> Option<MpvpaperLockGuard> {
    let lock_path = mpvpaper_socket_path().with_extension("lock");
    if let Some(p) = lock_path.parent() {
        let _ = fs::create_dir_all(p);
    }
    let file = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&lock_path)
        .ok()?;
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) };
    if rc == 0 {
        Some(MpvpaperLockGuard { _file: file })
    } else {
        None
    }
}

fn process_running(pid: i32) -> bool {
    let Ok(stat) = fs::read_to_string(format!("/proc/{}/stat", pid)) else {
        return false;
    };
    let state = stat
        .rsplit_once(')')
        .and_then(|(_, rest)| rest.trim_start().chars().next());
    matches!(state, Some(c) if c != 'Z' && c != 'X')
}

fn argument_matches_socket(arg: &str, sock: &str) -> bool {
    arg.match_indices(sock).any(|(idx, _)| {
        let before = arg[..idx].chars().last();
        let after = arg[idx + sock.len()..].chars().next();
        before.is_none_or(|c| c == '=' || c.is_whitespace())
            && after.is_none_or(|c| c.is_whitespace())
    })
}

fn is_mpvpaper_process(pid: i32, args: &[String]) -> bool {
    let comm = fs::read_to_string(format!("/proc/{}/comm", pid)).unwrap_or_default();
    if comm.trim() == "mpvpaper" {
        return true;
    }
    let basename = |s: &str| -> String {
        Path::new(s)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string()
    };
    if args.first().is_some_and(|a| basename(a) == "mpvpaper") {
        return true;
    }
    // Shebang scripts: argv = [intérprete, /ruta/mpvpaper, ...]
    args.len() > 1 && basename(&args[1]) == "mpvpaper"
}

fn terminate_stale_mpvpaper(sock: &Path) {
    let sock_str = sock.to_string_lossy();
    let uid = unsafe { libc::getuid() };
    let self_pid = std::process::id() as i32;
    let Ok(entries) = fs::read_dir("/proc") else {
        return;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else {
            continue;
        };
        if pid == self_pid {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.uid() != uid {
            continue;
        }
        let Ok(raw_cmdline) = fs::read(format!("/proc/{}/cmdline", pid)) else {
            continue;
        };
        let args: Vec<String> = raw_cmdline
            .split(|&b| b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .collect();
        if args.is_empty()
            || !is_mpvpaper_process(pid, &args)
            || !args.iter().any(|a| argument_matches_socket(a, &sock_str))
        {
            continue;
        }
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
        let deadline = Instant::now() + Duration::from_millis(800);
        while Instant::now() < deadline && process_running(pid) {
            std::thread::sleep(Duration::from_millis(20));
        }
        if process_running(pid) {
            unsafe {
                libc::kill(pid, libc::SIGKILL);
            }
            let deadline = Instant::now() + Duration::from_millis(500);
            while Instant::now() < deadline && process_running(pid) {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

fn wait_for_socket(child: &mut Child, sock: &Path) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let _ = fs::remove_file(sock);
                return Err(format!("mpvpaper terminó antes de abrir el socket ({})", status));
            }
            Ok(None) => {}
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_file(sock);
                return Err(format!("No se pudo comprobar mpvpaper: {}", e));
            }
        }
        if UnixStream::connect(sock).is_ok() {
            if let Ok(None) = child.try_wait() {
                return Ok(());
            }
            let _ = fs::remove_file(sock);
            return Err("mpvpaper terminó al abrir el socket".into());
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(sock);
            return Err(format!(
                "mpvpaper no abrió el socket {} en 10 s",
                sock.display()
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn apply_or_spawn_mpvpaper(path: &Path, start_paused: bool) -> Result<(), String> {
    let load_cmd = serde_json::json!({
        "command": ["loadfile", path.to_string_lossy(), "replace"]
    });
    if send_mpv_ipc(&load_cmd).is_ok() {
        let _ = set_mpvpaper_paused(start_paused);
        return Ok(());
    }

    let sock = mpvpaper_socket_path();
    terminate_stale_mpvpaper(&sock);
    if sock.exists() {
        let _ = fs::remove_file(&sock);
    }
    let mut mpv_opts = format!(
        "no-audio loop-file=inf image-display-duration=inf hwdec=auto-safe keep-open=yes input-ipc-server={}",
        sock.to_string_lossy()
    );
    if start_paused {
        mpv_opts.push_str(" pause=yes");
    }

    let mut child = Command::new("mpvpaper")
        .args(["-o", &mpv_opts, "*", &path.to_string_lossy()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Error al lanzar mpvpaper: {}", e))?;
    wait_for_socket(&mut child, &sock)?;
    // Reap child on exit so long-running daemons (twili guard) never leave <defunct> zombies
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn spawn_mpvpaper(path: &Path, start_paused: bool) -> Result<(), String> {
    let _lock = acquire_mpvpaper_lock().ok_or_else(|| "No se pudo tomar el candado de mpvpaper".to_string())?;
    apply_or_spawn_mpvpaper(path, start_paused)
}

pub fn apply_mpvpaper(path: &Path, start_paused: bool) -> Result<(), String> {
    let _lock = acquire_mpvpaper_lock().ok_or_else(|| "No se pudo tomar el candado de mpvpaper".to_string())?;
    apply_or_spawn_mpvpaper(path, start_paused)
}

pub fn restore_active_wallpaper(start_paused: bool) -> Result<PathBuf, String> {
    let path = load_active_wallpaper().or_else(|| {
        let content = fs::read_to_string(get_catalog_file()).ok()?;
        let entries: Vec<WallpaperEntry> = serde_json::from_str(&content).ok()?;
        entries
            .into_iter()
            .map(|e| PathBuf::from(e.path))
            .find(|p| p.is_file())
    });
    let target = path.ok_or_else(|| "No hay wallpaper activo ni catálogo disponible para restaurar".to_string())?;
    apply_mpvpaper(&target, start_paused)?;
    Ok(target)
}

fn resolve_preview_for_transition(path: &Path) -> Option<PathBuf> {
    if let Some((kind, _)) = is_supported_wallpaper(path) {
        if kind != "video" && path.is_file() {
            return Some(path.to_path_buf());
        }
        let thumb = get_thumbs_dir().join(format!("{}.webp", compute_file_id(path)));
        if thumb.is_file() {
            return Some(thumb);
        }
    }
    let fallback = get_cache_dir().join("lock_wallpaper.png");
    fallback.is_file().then_some(fallback)
}

fn trigger_quickshell_transition(prev_wallpaper: Option<&Path>) {
    let prev_img = prev_wallpaper
        .and_then(resolve_preview_for_transition)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    if let Ok(mut child) = Command::new("quickshell")
        .args(["ipc", "call", "wallpapers", "transition", &prev_img])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

pub fn active_workspace_window_count() -> i32 {
    let out = Command::new("hyprctl")
        .args(["activeworkspace", "-j"])
        .output();
    if let Ok(output) = out {
        if output.status.success() {
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                if let Some(w) = val.get("windows").and_then(|v| v.as_i64()) {
                    return w as i32;
                }
            }
        }
    }
    0
}

pub fn should_pause_mpvpaper() -> bool {
    active_workspace_window_count() > 0 || crate::gamer::is_gamer_mode_active()
}

pub fn find_catalog_entry(path: &Path) -> Option<WallpaperEntry> {
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let content = fs::read_to_string(get_catalog_file()).ok()?;
    let entries: Vec<WallpaperEntry> = serde_json::from_str(&content).ok()?;
    let canon_str = canonical.to_string_lossy();
    let stem = canonical.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    entries.into_iter().find(|e| {
        let e_stem = Path::new(&e.path).file_stem().and_then(|s| s.to_str()).unwrap_or("");
        e.path == canon_str || (!stem.is_empty() && stem == e_stem)
    })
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
    let matching_entry = find_catalog_entry(&canonical);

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

    // 1. Dispara transición suave en Quickshell y aplica el fondo vía mpvpaper IPC
    let prev_wallpaper = load_active_wallpaper();
    trigger_quickshell_transition(prev_wallpaper.as_deref());

    if let Err(e) = apply_mpvpaper(&canonical, should_pause_mpvpaper()) {
        eprintln!("Advertencia mpvpaper: {}", e);
    } else {
        save_active_wallpaper(&canonical);
        eprintln!("mpvpaper: Fondo aplicado correctamente ({})", kind);
    }

    // 2. Ensure thumbnail exists for video (extract_thumbnail_if_animated feeds it to matugen,
    //    while apply_theme_from_wallpaper keeps the real video path for LockScreen/SDDM).
    if kind == "video" {
        let id = compute_file_id(&canonical);
        let thumb_path = get_thumbs_dir().join(format!("{}.webp", id));
        if !thumb_path.is_file() {
            let _ = fs::create_dir_all(get_thumbs_dir());
            let _ = generate_video_thumbnail(&canonical, &thumb_path);
        }
    }

    let theme_mode = if mode_arg == "auto" { "auto" } else { resolved_mode };
    crate::theme::apply_theme_from_wallpaper(&canonical, theme_mode, resolved_scheme)?;

    println!(
        "twili wallpaper set: '{}' aplicado (modo: {}, esquema: {})",
        canonical.display(),
        resolved_mode,
        resolved_scheme.unwrap_or("scheme-tonal-spot")
    );

    Ok(())
}

pub fn extract_matugen_palette(
    thumb_path: &Path,
    mode: &str,
    scheme: Option<&str>,
) -> Option<HashMap<String, String>> {
    let path_str = thumb_path.to_str()?;
    let mut args = vec![
        "image",
        path_str,
        "-m",
        mode,
        "-j",
        "hex",
        "--source-color-index",
        "0",
    ];
    if let Some(s) = scheme {
        args.push("-t");
        args.push(s);
    }

    let output = Command::new("matugen").args(&args).output().ok()?;
    if !output.status.success() {
        return None;
    }

    let json_data: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let (_resolved_mode, colors) = crate::theme::parse_matugen_palette(&json_data, mode);
    Some(colors)
}

#[derive(Debug)]
struct VideoInfo {
    width: u32,
    height: u32,
    codec: String,
    fps: f64,
}

fn inspect_video(path: &Path) -> Result<VideoInfo, String> {
    let path_str = path.to_str().ok_or_else(|| "Ruta no válida".to_string())?;
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,codec_name,r_frame_rate",
            "-of",
            "json",
            path_str,
        ])
        .output()
        .map_err(|e| format!("Fallo al invocar ffprobe: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "ffprobe error: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let val: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Error decodificando json de ffprobe: {}", e))?;

    let stream = val
        .get("streams")
        .and_then(|s| s.get(0))
        .ok_or_else(|| "No se encontró stream de video en el archivo".to_string())?;

    let width = stream.get("width").and_then(|w| w.as_u64()).unwrap_or(0) as u32;
    let height = stream.get("height").and_then(|h| h.as_u64()).unwrap_or(0) as u32;
    let codec = stream
        .get("codec_name")
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .to_lowercase();

    let mut fps = 30.0;
    if let Some(fps_str) = stream.get("r_frame_rate").and_then(|f| f.as_str()) {
        if let Some((num, den)) = fps_str.split_once('/') {
            if let (Ok(n), Ok(d)) = (num.parse::<f64>(), den.parse::<f64>()) {
                if d > 0.0 {
                    fps = n / d;
                }
            }
        } else if let Ok(f) = fps_str.parse::<f64>() {
            fps = f;
        }
    }

    Ok(VideoInfo {
        width,
        height,
        codec,
        fps,
    })
}

fn transcode_video(
    src_path: &Path,
    dest_path: &Path,
    target_fps: &str,
) -> Result<bool, String> {
    if let Some(parent) = dest_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let temp_dest = dest_path.with_extension(format!("tmp.transcode.{}.mp4", std::process::id()));

    // 1. Try hardware-accelerated VA-API encoding over /dev/dri/renderD128 if available
    let mut vaapi_success = false;
    let render_node = Path::new("/dev/dri/renderD128");
    if render_node.exists() {
        let status = Command::new("ffmpeg")
            .args([
                "-y",
                "-init_hw_device",
                "vaapi=va:/dev/dri/renderD128",
                "-filter_hw_device",
                "va",
                "-i",
                src_path.to_str().unwrap(),
                "-vf",
                "format=nv12,hwupload,scale_vaapi=w=1920:h=-2",
                "-c:v",
                "h264_vaapi",
                "-b:v",
                "5M",
                "-r",
                target_fps,
                "-an",
                temp_dest.to_str().unwrap(),
            ])
            .status();

        if let Ok(s) = status {
            if s.success() && temp_dest.is_file() {
                vaapi_success = true;
            } else {
                let _ = fs::remove_file(&temp_dest);
            }
        }
    }

    // 2. Clean fallback to libx264 with -preset fast -crf 20
    if !vaapi_success {
        // shortcut: libx264 software encoder fallback when VA-API DRM node is absent or restricted
        let status = Command::new("ffmpeg")
            .args([
                "-y",
                "-i",
                src_path.to_str().unwrap(),
                "-vf",
                "scale=1920:-2",
                "-c:v",
                "libx264",
                "-preset",
                "fast",
                "-crf",
                "20",
                "-r",
                target_fps,
                "-an",
                temp_dest.to_str().unwrap(),
            ])
            .status()
            .map_err(|e| format!("Fallo al invocar ffmpeg (libx264 fallback): {}", e))?;

        if !status.success() || !temp_dest.is_file() {
            let _ = fs::remove_file(&temp_dest);
            return Err("Falló la transcodificación de video con ffmpeg".to_string());
        }
    }

    if let Err(_e) = fs::rename(&temp_dest, dest_path) {
        fs::copy(&temp_dest, dest_path)
            .map_err(|ce| format!("Error moviendo video transcodificado: {}", ce))?;
        let _ = fs::remove_file(&temp_dest);
    }

    Ok(vaapi_success)
}

/// Returns `dir/name`, or `dir/name-1`, `name-2`... if it already exists,
/// so ingest never silently overwrites a previous wallpaper.
fn unique_destination(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("wallpaper");
    let ext = Path::new(file_name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    for i in 1.. {
        let name = if ext.is_empty() {
            format!("{stem}-{i}")
        } else {
            format!("{stem}-{i}.{ext}")
        };
        let p = dir.join(name);
        if !p.exists() {
            return p;
        }
    }
    unreachable!()
}

fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::rename(from, to).is_err() {
        fs::copy(from, to).map_err(|e| format!("Error copiando {}: {}", from.display(), e))?;
        fs::remove_file(from).map_err(|e| format!("Error eliminando {}: {}", from.display(), e))?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestSummary {
    pub total: usize,
    pub imported: usize,
    pub transcoded: usize,
    pub errors: usize,
    pub details: Vec<IngestDetail>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestDetail {
    pub filename: String,
    pub destination: String,
    pub r#type: String,
    pub transcoded: bool,
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub fn ingest_wallpapers(
    source_opt: Option<&Path>,
    dest_opt: Option<&Path>,
    json_output: bool,
) -> Result<IngestSummary, String> {
    let source_dir = source_opt
        .map(PathBuf::from)
        .unwrap_or_else(get_raw_wallpapers_dir);
    let dest_dir = dest_opt
        .map(PathBuf::from)
        .unwrap_or_else(get_default_wallpapers_dir);

    fs::create_dir_all(&source_dir).map_err(|e| format!("No se pudo crear origen: {}", e))?;
    fs::create_dir_all(&dest_dir).map_err(|e| format!("No se pudo crear destino: {}", e))?;

    let thumbs_dir = get_thumbs_dir();
    fs::create_dir_all(&thumbs_dir).map_err(|e| format!("No se pudo crear miniaturas: {}", e))?;

    // Load existing catalog
    let catalog_path = get_catalog_file();
    let mut catalog_map: HashMap<String, WallpaperEntry> = HashMap::new();
    if let Ok(content) = fs::read_to_string(&catalog_path) {
        if let Ok(entries) = serde_json::from_str::<Vec<WallpaperEntry>>(&content) {
            for entry in entries {
                catalog_map.insert(entry.path.clone(), entry);
            }
        }
    }

    let mut raw_files = Vec::new();
    if let Ok(entries) = fs::read_dir(&source_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && is_supported_wallpaper(&p).is_some() {
                raw_files.push(p);
            }
        }
    }
    raw_files.sort();

    let total = raw_files.len();
    if !json_output {
        println!("twili wallpaper ingest: {} archivos detectados en {}", total, source_dir.display());
    }

    let mut summary = IngestSummary {
        total,
        imported: 0,
        transcoded: 0,
        errors: 0,
        details: Vec::with_capacity(total),
    };

    for (idx, raw_file) in raw_files.iter().enumerate() {
        let (kind, _) = is_supported_wallpaper(raw_file).unwrap();
        let stem = raw_file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("wallpaper");
        let filename = raw_file
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("wallpaper")
            .to_string();

        let mut transcoded = false;
        let final_dest: PathBuf;

        if kind == "video" {
            let info_res = inspect_video(raw_file);
            let needs_transcode = match &info_res {
                Ok(info) => {
                    info.width > 1920 || info.height > 1080 || info.codec != "h264" || info.fps > 60.0
                }
                Err(_) => true,
            };

            let fps_target = match &info_res {
                Ok(info) if info.fps >= 45.0 => "60",
                _ => "30",
            };

            final_dest = unique_destination(&dest_dir, &format!("{stem}.mp4"));
            let dest_name = final_dest
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("wallpaper.mp4")
                .to_string();

            if needs_transcode {
                if !json_output {
                    println!("[{}/{}] Transcodificando video {} -> {}", idx + 1, total, filename, dest_name);
                }
                match transcode_video(raw_file, &final_dest, fps_target) {
                    Ok(vaapi) => {
                        transcoded = true;
                        summary.transcoded += 1;
                        if !json_output {
                            println!("  ✓ Transcodificado con éxito ({})", if vaapi { "VA-API" } else { "libx264" });
                        }
                        // Keep the original instead of deleting it: a bad transcode stays recoverable.
                        let ingested_dir = source_dir.join(".ingested");
                        let _ = fs::create_dir_all(&ingested_dir);
                        let _ = fs::rename(raw_file, ingested_dir.join(&filename));
                    }
                    Err(e) => {
                        summary.errors += 1;
                        summary.details.push(IngestDetail {
                            filename,
                            destination: final_dest.to_string_lossy().to_string(),
                            r#type: kind.to_string(),
                            transcoded: false,
                            success: false,
                            error: Some(e),
                        });
                        continue;
                    }
                }
            } else {
                if !json_output {
                    println!("[{}/{}] Moviendo video optimizado {}", idx + 1, total, filename);
                }
                if let Err(e) = move_file(raw_file, &final_dest) {
                    summary.errors += 1;
                    summary.details.push(IngestDetail {
                        filename,
                        destination: final_dest.to_string_lossy().to_string(),
                        r#type: kind.to_string(),
                        transcoded: false,
                        success: false,
                        error: Some(e),
                    });
                    continue;
                }
            }
        } else {
            // Image
            let dest_name = raw_file
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("wallpaper")
                .to_string();
            final_dest = unique_destination(&dest_dir, &dest_name);
            if !json_output {
                println!("[{}/{}] Procesando imagen {}", idx + 1, total, filename);
            }
            if let Err(e) = move_file(raw_file, &final_dest) {
                summary.errors += 1;
                summary.details.push(IngestDetail {
                    filename,
                    destination: final_dest.to_string_lossy().to_string(),
                    r#type: kind.to_string(),
                    transcoded: false,
                    success: false,
                    error: Some(e),
                });
                continue;
            }
        }

        // Generate thumbnail & extract chromatic properties
        let canonical_str = final_dest
            .canonicalize()
            .unwrap_or_else(|_| final_dest.clone())
            .to_string_lossy()
            .to_string();
        let id = compute_file_id(&final_dest);
        let thumb_path = thumbs_dir.join(format!("{}.webp", id));
        let thumb_str = thumb_path.to_string_lossy().to_string();

        let sample_img = if kind == "video" {
            if let Err(e) = generate_video_thumbnail(&final_dest, &thumb_path) {
                eprintln!("Advertencia: thumbnail de video falló para {}: {}", final_dest.display(), e);
            }
            image::open(&thumb_path)
                .ok()
                .map(|img| img.resize_exact(128, 128, image::imageops::FilterType::Triangle).to_rgb8())
        } else {
            match image::open(&final_dest) {
                Ok(img) => {
                    let thumb = img.thumbnail(360, 200);
                    let _ = thumb.save(&thumb_path);
                    Some(thumb.resize_exact(128, 128, image::imageops::FilterType::Triangle).to_rgb8())
                }
                Err(_) => None,
            }
        };

        let (suggested_scheme, suggested_mode, dominant_color) = if let Some(ref s) = sample_img {
            compute_chromatic_properties(s)
        } else {
            ("scheme-tonal-spot".to_string(), "dark".to_string(), "#1a1b26".to_string())
        };

        let palette = extract_matugen_palette(&thumb_path, &suggested_mode, Some(&suggested_scheme));

        let meta = fs::metadata(&final_dest).ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let mtime = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let entry = WallpaperEntry {
            id,
            path: canonical_str.clone(),
            thumb: thumb_str,
            name: stem.to_string(),
            r#type: kind.to_string(),
            suggested_scheme,
            suggested_mode,
            dominant_color,
            mtime,
            size,
            palette,
        };

        catalog_map.insert(canonical_str, entry);
        summary.imported += 1;
        summary.details.push(IngestDetail {
            filename,
            destination: final_dest.to_string_lossy().to_string(),
            r#type: kind.to_string(),
            transcoded,
            success: true,
            error: None,
        });
    }

    // Save updated catalog
    let mut catalog_entries: Vec<WallpaperEntry> = catalog_map.into_values().collect();
    catalog_entries.sort_by(|a, b| a.name.cmp(&b.name));

    if let Ok(bytes) = serde_json::to_vec_pretty(&catalog_entries) {
        let _ = theme::atomic_write_bytes(&catalog_path, &bytes, 0o644);
    }

    if json_output {
        let json_str = serde_json::to_string(&summary).unwrap_or_else(|_| "{}".to_string());
        println!("{}", json_str);
    } else {
        println!(
            "twili wallpaper ingest: Finalizado. {} importados ({} transcodificados), {} errores.",
            summary.imported, summary.transcoded, summary.errors
        );
    }

    Ok(summary)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WallhavenItem {
    pub id: String,
    pub thumb_url: String,
    pub full_url: String,
    pub resolution: String,
}

#[derive(Debug, Deserialize)]
struct WallhavenApiResponse {
    data: Vec<WallhavenApiEntry>,
}

#[derive(Debug, Deserialize)]
struct WallhavenApiEntry {
    id: String,
    path: String,
    resolution: String,
    thumbs: WallhavenThumbs,
}

#[derive(Debug, Deserialize)]
struct WallhavenThumbs {
    #[serde(default)]
    large: String,
    #[serde(default)]
    small: String,
}

pub fn parse_wallhaven_search_json(raw: &str) -> Result<Vec<WallhavenItem>, String> {
    let parsed: WallhavenApiResponse =
        serde_json::from_str(raw).map_err(|e| format!("JSON Wallhaven inválido: {}", e))?;
    Ok(parsed
        .data
        .into_iter()
        .map(|e| WallhavenItem {
            id: e.id,
            thumb_url: if !e.thumbs.large.is_empty() {
                e.thumbs.large
            } else {
                e.thumbs.small
            },
            full_url: e.path,
            resolution: e.resolution,
        })
        .collect())
}

pub fn wallhaven_dest_path(id: &str, url: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("ID de Wallhaven inválido".to_string());
    }
    let clean_url = url.split('?').next().unwrap_or(url);
    let ext = Path::new(clean_url)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .filter(|s| matches!(s.as_str(), "jpg" | "jpeg" | "png" | "webp"))
        .unwrap_or_else(|| "jpg".to_string());
    Ok(get_default_wallpapers_dir().join(format!("wallhaven_{}.{}", id, ext)))
}

pub fn search_wallhaven(query: &str, category: &str, purity: &str) -> Result<(), String> {
    let encoded_q: String = query
        .trim()
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect();
    let api_url = format!(
        "https://wallhaven.cc/api/v1/search?q={}&categories={}&purity={}&sorting=relevance",
        encoded_q, category, purity
    );
    let out = Command::new("curl")
        .args(["-sS", "--fail", "--max-time", "5", "-A", "Twili/1.1", &api_url])
        .output()
        .map_err(|e| format!("No se pudo ejecutar curl: {}", e))?;
    if !out.status.success() {
        return Err(format!("Wallhaven API falló ({})", out.status));
    }
    let raw = String::from_utf8(out.stdout).map_err(|e| e.to_string())?;
    let items = parse_wallhaven_search_json(&raw)?;
    println!(
        "{}",
        serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string())
    );
    Ok(())
}

pub fn download_wallhaven(url: &str, id: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("URL de descarga debe usar https://".to_string());
    }
    let dest = wallhaven_dest_path(id, url)?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let part = dest.with_extension("part");
    let out = Command::new("curl")
        .args(["-sS", "--fail", "--max-time", "20", "-A", "Twili/1.1", "-o"])
        .arg(&part)
        .arg(url)
        .output()
        .map_err(|e| format!("No se pudo ejecutar curl: {}", e))?;
    if !out.status.success() {
        let _ = fs::remove_file(&part);
        return Err(format!("Descarga Wallhaven falló ({})", out.status));
    }
    fs::rename(&part, &dest).map_err(|e| {
        let _ = fs::remove_file(&part);
        e.to_string()
    })?;
    scan_wallpapers(None)?;
    println!("{}", dest.display());
    Ok(())
}

pub fn active_monitor_resolution() -> Option<(u32, u32)> {
    let out = Command::new("hyprctl").args(["monitors", "-j"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let arr = val.as_array()?;
    let mon = arr
        .iter()
        .find(|m| m["focused"].as_bool() == Some(true))
        .or_else(|| arr.first())?;
    let w = mon["width"].as_u64()? as u32;
    let h = mon["height"].as_u64()? as u32;
    Some((w, h))
}

pub fn pick_random_wallpaper(dir: &Path, monitor_res: Option<(u32, u32)>) -> Result<PathBuf, String> {
    if !dir.is_dir() {
        return Err(format!("Directorio de wallpapers no existe: {}", dir.display()));
    }
    let mut all_imgs = Vec::new();
    let mut files = Vec::new();
    collect_wallpaper_files(dir, &mut files);
    for p in files {
        if matches!(is_supported_wallpaper(&p), Some(("image", _))) {
            all_imgs.push(p);
        }
    }
    if all_imgs.is_empty() {
        return Err(format!("No hay imágenes soportadas en {}", dir.display()));
    }

    let pool: Vec<PathBuf> = if let Some((mw, mh)) = monitor_res {
        let min_w = (mw * 80) / 100;
        let min_h = (mh * 80) / 100;
        let filtered: Vec<PathBuf> = all_imgs
            .iter()
            .filter(|p| {
                image::image_dimensions(p)
                    .map(|(w, h)| w >= min_w && h >= min_h)
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        if filtered.is_empty() { all_imgs } else { filtered }
    } else {
        all_imgs
    };

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(0);
    Ok(pool[nanos % pool.len()].clone())
}

pub fn print_wallpaper_scheme(target_path: &Path, no_smart: bool) -> Result<(), String> {
    let canonical = target_path
        .canonicalize()
        .map_err(|e| format!("Archivo no encontrado: {}: {}", target_path.display(), e))?;
    let mode = if no_smart {
        theme::load_theme_state()
            .map(|s| s.mode)
            .unwrap_or_else(|| "dark".into())
    } else {
        "dark".into()
    };
    let (kind, _) = is_supported_wallpaper(&canonical)
        .ok_or_else(|| format!("Formato no soportado para wallpaper: {}", canonical.display()))?;
    let source = if kind == "video" {
        theme::extract_thumbnail_if_animated(&canonical)
    } else {
        canonical.clone()
    };
    let json = theme::generate_palette_preview(&source, &mode)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{parse_wallhaven_search_json, pick_random_wallpaper, unique_destination, wallhaven_dest_path};

    #[test]
    fn test_parse_wallhaven_search_json() {
        let sample = r#"{
            "data": [
                {
                    "id": "ab12cd",
                    "path": "https://w.wallhaven.cc/full/ab/wallhaven-ab12cd.png",
                    "resolution": "1920x1080",
                    "thumbs": { "large": "https://th.wallhaven.cc/lg/ab/ab12cd.jpg", "small": "" }
                }
            ]
        }"#;
        let items = parse_wallhaven_search_json(sample).expect("parse ok");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "ab12cd");
        assert_eq!(items[0].resolution, "1920x1080");
        assert_eq!(items[0].thumb_url, "https://th.wallhaven.cc/lg/ab/ab12cd.jpg");
    }

    #[test]
    fn test_wallhaven_dest_path_validation() {
        let p = wallhaven_dest_path("ab12cd", "https://w.wallhaven.cc/full/ab/wallhaven-ab12cd.png?x=1").unwrap();
        assert_eq!(p.file_name().and_then(|n| n.to_str()), Some("wallhaven_ab12cd.png"));
        assert_eq!(p.parent(), Some(super::get_default_wallpapers_dir().as_path()));
        assert!(wallhaven_dest_path("../evil", "https://example.com/a.jpg").is_err());
    }

    #[test]
    fn test_random_wallpaper_filters_80_percent_resolution() {
        let tmp = tempfile::tempdir().unwrap();
        let small = tmp.path().join("small.png");
        let large = tmp.path().join("large.png");
        image::RgbaImage::new(100, 100).save(&small).unwrap();
        image::RgbaImage::new(1600, 900).save(&large).unwrap();

        // Monitor 1920x1080 -> 80% threshold is 1536x864 -> only large.png qualifies
        let chosen = pick_random_wallpaper(tmp.path(), Some((1920, 1080))).unwrap();
        assert_eq!(chosen, large);
    }

    #[test]
    fn test_unique_destination_never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let first = unique_destination(tmp.path(), "wall.mp4");
        assert_eq!(first, tmp.path().join("wall.mp4"));
        std::fs::write(&first, b"x").unwrap();

        let second = unique_destination(tmp.path(), "wall.mp4");
        assert_eq!(second, tmp.path().join("wall-1.mp4"));
        assert!(!second.exists());
    }
}
