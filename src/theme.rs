use minijinja::{context, Environment};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::palettes::{self, FixedPalette};

fn default_style_name() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeState {
    pub version: u32,
    pub mode: String,
    pub mode_override: String,
    pub preset: String,
    #[serde(default = "default_style_name")]
    pub style: String,
    pub wallpaper_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wallpaper_luma: Option<f64>,
    pub timestamp: String,
    pub colors: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy)]
pub struct StyleSpec {
    pub name: &'static str,
    matugen_type: Option<&'static str>,
    s_dark: (f64, f64),
    s_light: (f64, f64),
    l_dark: (f64, f64),
    l_light: (f64, f64),
    surface_s_max_dark: f64,
    surface_s_max_light: f64,
}

const STYLE_TABLE: &[StyleSpec] = &[
    StyleSpec {
        name: "auto",
        matugen_type: None,
        s_dark: (0.32, 0.72),
        s_light: (0.40, 0.80),
        l_dark: (0.72, 0.84),
        l_light: (0.32, 0.46),
        surface_s_max_dark: 0.18,
        surface_s_max_light: 0.20,
    },
    StyleSpec {
        name: "pastel",
        matugen_type: Some("scheme-tonal-spot"),
        s_dark: (0.35, 0.60),
        s_light: (0.35, 0.60),
        l_dark: (0.80, 0.86),
        l_light: (0.32, 0.46),
        surface_s_max_dark: 0.18,
        surface_s_max_light: 0.18,
    },
    StyleSpec {
        name: "vivid",
        matugen_type: Some("scheme-vibrant"),
        s_dark: (0.75, 1.00),
        s_light: (0.75, 1.00),
        l_dark: (0.60, 0.70),
        l_light: (0.32, 0.46),
        surface_s_max_dark: 0.30,
        surface_s_max_light: 0.30,
    },
    StyleSpec {
        name: "solid",
        matugen_type: Some("scheme-fidelity"),
        s_dark: (0.40, 0.65),
        s_light: (0.40, 0.65),
        l_dark: (0.58, 0.66),
        l_light: (0.32, 0.46),
        surface_s_max_dark: 0.12,
        surface_s_max_light: 0.12,
    },
    StyleSpec {
        name: "natural",
        matugen_type: Some("scheme-content"),
        s_dark: (0.0, 1.0),
        s_light: (0.0, 1.0),
        l_dark: (0.68, 0.84),
        l_light: (0.32, 0.46),
        surface_s_max_dark: 0.18,
        surface_s_max_light: 0.18,
    },
    StyleSpec {
        name: "expressive",
        matugen_type: Some("scheme-expressive"),
        s_dark: (0.45, 0.80),
        s_light: (0.45, 0.80),
        l_dark: (0.70, 0.80),
        l_light: (0.32, 0.46),
        surface_s_max_dark: 0.25,
        surface_s_max_light: 0.25,
    },
    StyleSpec {
        name: "fruit",
        matugen_type: Some("scheme-fruit-salad"),
        s_dark: (0.45, 0.85),
        s_light: (0.45, 0.85),
        l_dark: (0.68, 0.80),
        l_light: (0.32, 0.46),
        surface_s_max_dark: 0.25,
        surface_s_max_light: 0.25,
    },
    StyleSpec {
        name: "rainbow",
        matugen_type: Some("scheme-rainbow"),
        s_dark: (0.55, 0.90),
        s_light: (0.55, 0.90),
        l_dark: (0.66, 0.78),
        l_light: (0.32, 0.46),
        surface_s_max_dark: 0.0,
        surface_s_max_light: 0.0,
    },
    StyleSpec {
        name: "neutral",
        matugen_type: Some("scheme-neutral"),
        s_dark: (0.00, 0.18),
        s_light: (0.00, 0.18),
        l_dark: (0.72, 0.82),
        l_light: (0.32, 0.46),
        surface_s_max_dark: 0.08,
        surface_s_max_light: 0.08,
    },
    StyleSpec {
        name: "mono",
        matugen_type: Some("scheme-monochrome"),
        s_dark: (0.0, 0.0),
        s_light: (0.0, 0.0),
        l_dark: (0.80, 0.90),
        l_light: (0.32, 0.46),
        surface_s_max_dark: 0.0,
        surface_s_max_light: 0.0,
    },
];

fn default_style() -> &'static StyleSpec {
    &STYLE_TABLE[0]
}

pub fn style_spec(name: &str) -> Option<&'static StyleSpec> {
    let clean = name.trim().to_lowercase();
    STYLE_TABLE.iter().find(|s| s.name == clean)
}

fn resolve_style_name(name: &str) -> String {
    style_spec(name)
        .map(|s| s.name.to_string())
        .unwrap_or_else(|| "auto".to_string())
}

pub fn get_state_dir() -> PathBuf {
    let base = std::env::var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".local").join("state")
        });
    base.join("twili").join("theme")
}

pub fn load_theme_state() -> Option<ThemeState> {
    let file = get_state_dir().join("current.json");
    let content = fs::read_to_string(file).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn atomic_write_bytes(target: &Path, content: &[u8], mode: u32) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let fname = target.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = target.with_file_name(format!(".{}.twili-tmp-{}", fname, std::process::id()));

    let write_res = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp)?;
        file.write_all(content)?;
        file.sync_all()?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))?;
        fs::rename(&tmp, target)?;
        Ok(())
    })();

    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

pub fn atomic_write(target: &Path, content: &str) -> Result<(), String> {
    atomic_write_bytes(target, content.as_bytes(), 0o644)
}

pub struct ThemeLockGuard {
    _file: File,
}

impl Drop for ThemeLockGuard {
    fn drop(&mut self) {
        unsafe {
            libc::flock(self._file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

pub fn acquire_theme_lock() -> Option<ThemeLockGuard> {
    let lock_path = std::env::var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| get_state_dir())
        .join("twili_theme.lock");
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
        Some(ThemeLockGuard { _file: file })
    } else {
        None
    }
}

fn color_scheme_path() -> PathBuf {
    get_state_dir().parent().unwrap_or(&get_state_dir()).join("color_scheme")
}

pub fn read_color_scheme() -> String {
    if let Ok(raw) = fs::read_to_string(color_scheme_path()) {
        let t = raw.trim().to_lowercase();
        if matches!(t.as_str(), "dark" | "light" | "auto") {
            return t;
        }
    }
    "auto".to_string()
}

pub fn save_color_scheme(scheme: &str) -> Result<(), String> {
    let clean = scheme.trim().to_lowercase();
    if !matches!(clean.as_str(), "dark" | "light" | "auto") {
        return Err(format!("Esquema inválido '{}'", scheme));
    }
    atomic_write(&color_scheme_path(), &clean)
}

pub fn save_theme_state(state: &ThemeState) -> Result<(), String> {
    let target = get_state_dir().join("current.json");
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    atomic_write(&target, &json)
}

pub fn hex_to_rgb(hex: &str) -> (f64, f64, f64) {
    let clean = hex.trim_start_matches('#');
    if clean.len() >= 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(0) as f64 / 255.0;
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(0) as f64 / 255.0;
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(0) as f64 / 255.0;
        (r, g, b)
    } else {
        (0.0, 0.0, 0.0)
    }
}

fn rgb_to_hex(r: f64, g: f64, b: f64) -> String {
    let ir = (r * 255.0).round().clamp(0.0, 255.0) as u8;
    let ig = (g * 255.0).round().clamp(0.0, 255.0) as u8;
    let ib = (b * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", ir, ig, ib)
}

fn rgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g.max(b));
    let min = r.min(g.min(b));
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let mut h = if (max - r).abs() < 1e-6 {
        (g - b) / d + (if g < b { 6.0 } else { 0.0 })
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h *= 60.0;
    (h, s, l)
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    if s.abs() < 1e-6 {
        return (l, l, l);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let hk = (h % 360.0 + 360.0) % 360.0 / 360.0;
    let tc = [hk + 1.0 / 3.0, hk, hk - 1.0 / 3.0];
    let mut rgb = [0.0; 3];
    for (i, &t) in tc.iter().enumerate() {
        let mut t = t;
        if t < 0.0 { t += 1.0; }
        if t > 1.0 { t -= 1.0; }
        if t < 1.0 / 6.0 {
            rgb[i] = p + (q - p) * 6.0 * t;
        } else if t < 1.0 / 2.0 {
            rgb[i] = q;
        } else if t < 2.0 / 3.0 {
            rgb[i] = p + (q - p) * (2.0 / 3.0 - t) * 6.0;
        } else {
            rgb[i] = p;
        }
    }
    (rgb[0], rgb[1], rgb[2])
}

fn srgb_to_lin(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn relative_luminance(hex: &str) -> f64 {
    let (r, g, b) = hex_to_rgb(hex);
    0.2126 * srgb_to_lin(r) + 0.7152 * srgb_to_lin(g) + 0.0722 * srgb_to_lin(b)
}

fn measure_wallpaper_luma(wall_path: &Path) -> Option<f64> {
    if !wall_path.is_file() {
        return None;
    }
    let ext = wall_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    let source = if matches!(ext.as_str(), "mp4" | "webm" | "mkv" | "gif") {
        let frame = extract_thumbnail_if_animated(wall_path);
        if frame == wall_path || !frame.is_file() {
            return None;
        }
        frame
    } else {
        let thumb = crate::wallpaper::get_thumbs_dir().join(format!(
            "{}.webp",
            crate::wallpaper::compute_file_id(wall_path)
        ));
        if thumb.is_file() {
            thumb
        } else {
            wall_path.to_path_buf()
        }
    };
    let img = image::open(&source).ok()?.to_rgb8();
    if img.width() == 0 || img.height() == 0 {
        return None;
    }
    let mut sum = 0.0;
    let mut count = 0usize;
    for p in img.pixels() {
        sum += 0.2126 * srgb_to_lin(p[0] as f64 / 255.0)
            + 0.7152 * srgb_to_lin(p[1] as f64 / 255.0)
            + 0.0722 * srgb_to_lin(p[2] as f64 / 255.0);
        count += 1;
    }
    let luma = (sum / count as f64).clamp(0.0, 1.0);
    Some((luma * 100.0).round() / 100.0)
}

pub fn contrast_ratio(hex1: &str, hex2: &str) -> f64 {
    let l1 = relative_luminance(hex1);
    let l2 = relative_luminance(hex2);
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

pub fn ensure_wcag_contrast(fg_hex: &str, bg_hex: &str, min_contrast: f64, _is_dark: bool) -> String {
    if contrast_ratio(fg_hex, bg_hex) >= min_contrast {
        return fg_hex.to_string();
    }
    let (r, g, b) = hex_to_rgb(fg_hex);
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let bg_lum = relative_luminance(bg_hex);
    let preferred_lighten = bg_lum < 0.5;

    let adjust_towards = |lighten: bool| -> String {
        let mut current_l = l;
        let mut current_hex = fg_hex.to_string();
        if lighten {
            while current_l < 1.0 && contrast_ratio(&current_hex, bg_hex) < min_contrast {
                current_l = (current_l + 0.02).min(1.0);
                let (nr, ng, nb) = hsl_to_rgb(h, s, current_l);
                current_hex = rgb_to_hex(nr, ng, nb);
            }
        } else {
            while current_l > 0.0 && contrast_ratio(&current_hex, bg_hex) < min_contrast {
                current_l = (current_l - 0.02).max(0.0);
                let (nr, ng, nb) = hsl_to_rgb(h, s, current_l);
                current_hex = rgb_to_hex(nr, ng, nb);
            }
        }
        current_hex
    };

    let preferred = adjust_towards(preferred_lighten);
    if contrast_ratio(&preferred, bg_hex) >= min_contrast {
        return preferred;
    }
    let opposite = adjust_towards(!preferred_lighten);
    if contrast_ratio(&opposite, bg_hex) >= min_contrast {
        return opposite;
    }
    if contrast_ratio("#ffffff", bg_hex) >= contrast_ratio("#000000", bg_hex) {
        "#ffffff".to_string()
    } else {
        "#000000".to_string()
    }
}

fn refine_accent_color_with_style(hex: &str, is_dark: bool, spec: &StyleSpec) -> String {
    let (r, g, b) = hex_to_rgb(hex);
    let (h, mut s, mut l) = rgb_to_hsl(r, g, b);

    let (s_min, s_max) = if is_dark { spec.s_dark } else { spec.s_light };
    let (l_min, l_max) = if is_dark { spec.l_dark } else { spec.l_light };
    let clamped_s = s.clamp(s_min, s_max);
    let clamped_l = l.clamp(l_min, l_max);
    if (clamped_s - s).abs() < 1e-4 && (clamped_l - l).abs() < 1e-4 {
        return hex.to_string();
    }
    s = clamped_s;
    l = clamped_l;

    let (nr, ng, nb) = hsl_to_rgb(h, s, l);
    rgb_to_hex(nr, ng, nb)
}

pub fn refine_accent_color(hex: &str, is_dark: bool) -> String {
    refine_accent_color_with_style(hex, is_dark, default_style())
}

fn refine_surface_color_with_style(
    hex: &str,
    is_dark: bool,
    target_min_l: f64,
    target_max_l: f64,
    surface_s_max: f64,
) -> String {
    let (r, g, b) = hex_to_rgb(hex);
    let (h, mut s, mut l) = rgb_to_hsl(r, g, b);

    // Limitar la saturación del fondo para evitar niebla o tinte sucio.
    let clamped_s = s.min(surface_s_max);
    let clamped_l = if is_dark {
        l.clamp(target_min_l, target_max_l)
    } else {
        // En modo claro, mantener fondos limpios con saturación controlada.
        let light_min = 1.0 - target_max_l;
        let light_max = 1.0 - target_min_l;
        l.clamp(light_min, light_max)
    };
    if (clamped_s - s).abs() < 1e-4 && (clamped_l - l).abs() < 1e-4 {
        return hex.to_string();
    }
    s = clamped_s;
    l = clamped_l;

    let (nr, ng, nb) = hsl_to_rgb(h, s, l);
    rgb_to_hex(nr, ng, nb)
}

pub fn refine_surface_color(hex: &str, is_dark: bool, target_min_l: f64, target_max_l: f64) -> String {
    let spec = default_style();
    let surface_s_max = if is_dark {
        spec.surface_s_max_dark
    } else {
        spec.surface_s_max_light
    };
    refine_surface_color_with_style(hex, is_dark, target_min_l, target_max_l, surface_s_max)
}

fn shortest_angle_dist(a: f64, b: f64) -> f64 {
    (b - a + 180.0) % 360.0 - 180.0
}

fn harmonize_hue(target_hue: f64, source_hue: f64, factor: f64, max_shift: f64) -> f64 {
    let diff = shortest_angle_dist(target_hue, source_hue);
    let shift = (-max_shift).max(max_shift.min(diff * factor));
    (target_hue + shift + 360.0) % 360.0
}

fn synthesize_ansi_palette(
    primary_hex: &str,
    is_dark: bool,
    bg_hex: &str,
    sel_bg_hex: &str,
    on_surface_hex: &str,
    outline_hex: &str,
) -> HashMap<String, String> {
    let (r, g, b) = hex_to_rgb(primary_hex);
    let (h_prim, s_prim, _) = rgb_to_hsl(r, g, b);

    let canonical_hues = [
        (1, 0.0),    // Red
        (2, 125.0),  // Green
        (3, 45.0),   // Yellow
        (4, 220.0),  // Blue
        (5, 290.0),  // Magenta
        (6, 180.0),  // Cyan
    ];

    let mut palette = HashMap::new();

    if is_dark {
        let target_s = 0.40_f64.max(0.65_f64.min(s_prim));
        let target_l = 0.74;
        let min_cr = 5.5;
        let min_bright_cr = 8.0;

        let (r0, g0, b0) = hsl_to_rgb(h_prim, 0.10_f64.max(s_prim * 0.3), 0.25);
        palette.insert("term0".into(), rgb_to_hex(r0, g0, b0));
        palette.insert("term7".into(), on_surface_hex.to_string());

        let (ro, go, bo) = hex_to_rgb(outline_hex);
        let (gray_h, gray_s, gray_l) = rgb_to_hsl(ro, go, bo);
        let mut curr_gray_l8 = 0.62_f64.max(gray_l);
        let mut term8 = {
            let (r, g, b) = hsl_to_rgb(gray_h, 0.25_f64.min(gray_s), curr_gray_l8);
            rgb_to_hex(r, g, b)
        };
        while contrast_ratio(&term8, bg_hex) < 3.5 && curr_gray_l8 < 0.88 {
            curr_gray_l8 += 0.02;
            let (r, g, b) = hsl_to_rgb(gray_h, 0.25_f64.min(gray_s), curr_gray_l8);
            term8 = rgb_to_hex(r, g, b);
        }
        palette.insert("term8".into(), ensure_wcag_contrast(&term8, bg_hex, 3.0, true));
        palette.insert("term15".into(), "#ffffff".into());

        // term_command
        let mut cmd_l = 0.78;
        let mut term_cmd = {
            let (r, g, b) = hsl_to_rgb(h_prim, s_prim, cmd_l);
            rgb_to_hex(r, g, b)
        };
        while contrast_ratio(&term_cmd, bg_hex) < 7.0 && cmd_l < 0.96 {
            cmd_l += 0.02;
            let (r, g, b) = hsl_to_rgb(h_prim, s_prim, cmd_l);
            term_cmd = rgb_to_hex(r, g, b);
        }
        palette.insert("term_command".into(), term_cmd);

        for (idx, target_h) in canonical_hues {
            let h = harmonize_hue(target_h, h_prim, 0.15, 15.0);
            let mut curr_l = target_l;
            let (r, g, b) = hsl_to_rgb(h, target_s, curr_l);
            let mut c_hex = rgb_to_hex(r, g, b);
            while contrast_ratio(&c_hex, bg_hex) < min_cr && curr_l < 0.94 {
                curr_l += 0.02;
                let (r, g, b) = hsl_to_rgb(h, target_s, curr_l);
                c_hex = rgb_to_hex(r, g, b);
            }
            palette.insert(format!("term{}", idx), ensure_wcag_contrast(&c_hex, bg_hex, 4.5, true));

            let mut bright_l = 0.88_f64.min(curr_l + 0.10);
            let bright_s = 0.75_f64.min(target_s + 0.06);
            let (rb, gb, bb) = hsl_to_rgb(h, bright_s, bright_l);
            let mut b_hex = rgb_to_hex(rb, gb, bb);
            while contrast_ratio(&b_hex, bg_hex) < min_bright_cr && bright_l < 0.96 {
                bright_l += 0.02;
                let (rb, gb, bb) = hsl_to_rgb(h, bright_s, bright_l);
                b_hex = rgb_to_hex(rb, gb, bb);
            }
            palette.insert(format!("term{}", idx + 8), ensure_wcag_contrast(&b_hex, bg_hex, 4.5, true));
        }
    } else {
        let target_s = 0.60_f64.max(0.85_f64.min(s_prim * 1.2));
        let target_l = 0.32;
        let min_cr = 7.0;
        let min_bright_cr = 9.0;

        palette.insert("term0".into(), on_surface_hex.to_string());

        let (ro, go, bo) = hex_to_rgb(outline_hex);
        let (gray_h, gray_s, _) = rgb_to_hsl(ro, go, bo);
        let mut curr_gray_l7 = 0.34;
        let mut term7 = {
            let (r, g, b) = hsl_to_rgb(gray_h, 0.20_f64.min(gray_s), curr_gray_l7);
            rgb_to_hex(r, g, b)
        };
        while contrast_ratio(&term7, bg_hex) < 7.0 && curr_gray_l7 > 0.05 {
            curr_gray_l7 -= 0.02;
            let (r, g, b) = hsl_to_rgb(gray_h, 0.20_f64.min(gray_s), curr_gray_l7);
            term7 = rgb_to_hex(r, g, b);
        }
        palette.insert("term7".into(), term7);

        let mut curr_gray_l8 = 0.36;
        let mut term8 = {
            let (r, g, b) = hsl_to_rgb(gray_h, 0.20_f64.min(gray_s), curr_gray_l8);
            rgb_to_hex(r, g, b)
        };
        while contrast_ratio(&term8, bg_hex) < 4.5 && curr_gray_l8 > 0.08 {
            curr_gray_l8 -= 0.02;
            let (r, g, b) = hsl_to_rgb(gray_h, 0.20_f64.min(gray_s), curr_gray_l8);
            term8 = rgb_to_hex(r, g, b);
        }
        palette.insert("term8".into(), ensure_wcag_contrast(&term8, bg_hex, 3.0, false));
        palette.insert("term15".into(), "#000000".into());

        for (idx, target_h) in canonical_hues {
            let h = harmonize_hue(target_h, h_prim, 0.15, 15.0);
            let mut curr_l = target_l;
            let (r, g, b) = hsl_to_rgb(h, target_s, curr_l);
            let mut c_hex = rgb_to_hex(r, g, b);
            while contrast_ratio(&c_hex, bg_hex) < min_cr && curr_l > 0.06 {
                curr_l -= 0.02;
                let (r, g, b) = hsl_to_rgb(h, target_s, curr_l);
                c_hex = rgb_to_hex(r, g, b);
            }
            palette.insert(format!("term{}", idx), ensure_wcag_contrast(&c_hex, bg_hex, 4.5, false));

            let mut bright_l = 0.20_f64.max(curr_l - 0.10);
            let bright_s = 0.95_f64.min(target_s + 0.12);
            let (rb, gb, bb) = hsl_to_rgb(h, bright_s, bright_l);
            let mut b_hex = rgb_to_hex(rb, gb, bb);
            while contrast_ratio(&b_hex, bg_hex) < min_bright_cr && bright_l > 0.06 {
                bright_l -= 0.02;
                let (rb, gb, bb) = hsl_to_rgb(h, bright_s, bright_l);
                b_hex = rgb_to_hex(rb, gb, bb);
            }
            palette.insert(format!("term{}", idx + 8), ensure_wcag_contrast(&b_hex, bg_hex, 4.5, false));
        }
    }

    let term_fg = ensure_wcag_contrast(on_surface_hex, bg_hex, 7.0, is_dark);
    let term_sel_fg = ensure_wcag_contrast(&term_fg, sel_bg_hex, 4.5, is_dark);
    let term_cursor = ensure_wcag_contrast(primary_hex, bg_hex, 4.5, is_dark);
    let term_cursor_text = ensure_wcag_contrast(bg_hex, &term_cursor, 4.5, !is_dark);
    let term_url = ensure_wcag_contrast(primary_hex, bg_hex, 4.5, is_dark);

    palette.insert("term_bg".into(), bg_hex.to_string());
    palette.insert("term_fg".into(), term_fg);
    palette.insert("term_sel_bg".into(), sel_bg_hex.to_string());
    palette.insert("term_sel_fg".into(), term_sel_fg);
    palette.insert("term_cursor".into(), term_cursor);
    palette.insert("term_cursor_text".into(), term_cursor_text);
    palette.insert("term_url".into(), term_url);

    palette
}

pub(crate) fn parse_matugen_palette(json_data: &serde_json::Value, req_mode: &str) -> (String, HashMap<String, String>) {
    parse_matugen_palette_with_style(json_data, req_mode, default_style())
}

pub(crate) fn parse_matugen_palette_with_style(
    json_data: &serde_json::Value,
    req_mode: &str,
    spec: &StyleSpec,
) -> (String, HashMap<String, String>) {
    let mode = req_mode.to_string();
    let is_dark = mode == "dark";

    let raw_colors = json_data.get("colors");

    let get_color = |key: &str, fallback: &str| -> String {
        if let Some(colors) = raw_colors {
            if let Some(entry) = colors.get(key) {
                if let Some(color_str) = entry.as_str() {
                    return color_str.to_string();
                }
                if let Some(mode_obj) = entry.get(&mode) {
                    if let Some(c) = mode_obj.get("color").and_then(|v| v.as_str()) {
                        return c.to_string();
                    }
                }
                if let Some(def_obj) = entry.get("default") {
                    if let Some(c) = def_obj.get("color").and_then(|v| v.as_str()) {
                        return c.to_string();
                    }
                }
                if let Some(c) = entry.get("color").and_then(|v| v.as_str()) {
                    return c.to_string();
                }
            }
        }
        fallback.to_string()
    };

    let mut colors = HashMap::new();

    // Primary, Secondary, Tertiary accents with chroma & tone curves
    let raw_primary = get_color("primary", "#c8a8e0");
    let primary = refine_accent_color_with_style(&raw_primary, is_dark, spec);
    colors.insert("primary".into(), primary.clone());

    let raw_secondary = get_color("secondary", "#d4b0e8");
    let secondary = refine_accent_color_with_style(&raw_secondary, is_dark, spec);
    colors.insert("secondary".into(), secondary.clone());

    let raw_tertiary = get_color("tertiary", if is_dark { "#efb8c8" } else { "#7d5260" });
    let tertiary = refine_accent_color_with_style(&raw_tertiary, is_dark, spec);
    colors.insert("tertiary".into(), tertiary.clone());

    let raw_on_primary = get_color("on_primary", if is_dark { "#3b255a" } else { "#1a1520" });
    let on_primary = ensure_wcag_contrast(&raw_on_primary, &primary, 4.5, !is_dark);
    colors.insert("on_primary".into(), on_primary);

    colors.insert("primary_container".into(), get_color("primary_container", if is_dark { "#4f378b" } else { "#eaddff" }));
    colors.insert("on_primary_container".into(), get_color("on_primary_container", if is_dark { "#eaddff" } else { "#21005d" }));
    colors.insert("inverse_primary".into(), get_color("inverse_primary", "#9a7ab5"));

    let raw_on_secondary = get_color("on_secondary", if is_dark { "#381e72" } else { "#ffffff" });
    let on_secondary = ensure_wcag_contrast(&raw_on_secondary, &secondary, 4.5, !is_dark);
    colors.insert("on_secondary".into(), on_secondary);

    colors.insert("secondary_container".into(), get_color("secondary_container", if is_dark { "#4a4458" } else { "#e8def8" }));
    colors.insert("on_secondary_container".into(), get_color("on_secondary_container", if is_dark { "#e8def8" } else { "#1d192b" }));

    let raw_on_tertiary = get_color("on_tertiary", if is_dark { "#492532" } else { "#ffffff" });
    let on_tertiary = ensure_wcag_contrast(&raw_on_tertiary, &tertiary, 4.5, !is_dark);
    colors.insert("on_tertiary".into(), on_tertiary);

    colors.insert("tertiary_container".into(), get_color("tertiary_container", if is_dark { "#633b48" } else { "#ffd8e4" }));
    colors.insert("on_tertiary_container".into(), get_color("on_tertiary_container", if is_dark { "#ffd8e4" } else { "#31111d" }));

    // HCT Surface Elevation Hierarchy
    let raw_surface = get_color("surface", if is_dark { "#151218" } else { "#faf1f9" });
    let raw_surface_dim = get_color("surface_dim", if is_dark { "#151218" } else { "#ded8e1" });
    let raw_surface_bright = get_color("surface_bright", if is_dark { "#3b383e" } else { "#faf1f9" });
    let raw_surface_lowest = get_color("surface_container_lowest", if is_dark { "#0f0d13" } else { "#ffffff" });
    let raw_surface_low = get_color("surface_container_low", if is_dark { "#1d1a20" } else { "#f7f2fa" });
    let raw_surface_container = get_color("surface_container", if is_dark { "#211e24" } else { "#f3ebf2" });
    let raw_surface_high = get_color("surface_container_high", if is_dark { "#2c292f" } else { "#ede3ec" });
    let raw_surface_highest = get_color("surface_container_highest", if is_dark { "#36333a" } else { "#e6dde5" });
    let raw_surface_variant = get_color("surface_variant", if is_dark { "#49454f" } else { "#e7e0ec" });

    let surface_s_max = if is_dark {
        spec.surface_s_max_dark
    } else {
        spec.surface_s_max_light
    };
    colors.insert("surface".into(), refine_surface_color_with_style(&raw_surface, is_dark, 0.06, 0.12, surface_s_max));
    colors.insert("surface_dim".into(), refine_surface_color_with_style(&raw_surface_dim, is_dark, 0.05, 0.12, surface_s_max));
    colors.insert("surface_bright".into(), refine_surface_color_with_style(&raw_surface_bright, is_dark, 0.18, 0.28, surface_s_max));
    colors.insert("surface_container_lowest".into(), refine_surface_color_with_style(&raw_surface_lowest, is_dark, 0.03, 0.08, surface_s_max));
    colors.insert("surface_container_low".into(), refine_surface_color_with_style(&raw_surface_low, is_dark, 0.09, 0.14, surface_s_max));
    colors.insert("surface_container".into(), refine_surface_color_with_style(&raw_surface_container, is_dark, 0.11, 0.16, surface_s_max));
    colors.insert("surface_container_high".into(), refine_surface_color_with_style(&raw_surface_high, is_dark, 0.15, 0.20, surface_s_max));
    colors.insert("surface_container_highest".into(), refine_surface_color_with_style(&raw_surface_highest, is_dark, 0.18, 0.24, surface_s_max));
    colors.insert("surface_variant".into(), refine_surface_color_with_style(&raw_surface_variant, is_dark, 0.22, 0.32, surface_s_max));

    // Raw text & icon tokens from matugen
    let raw_on_surface = get_color("on_surface", if is_dark { "#e7e0e8" } else { "#1d1b1e" });
    let raw_on_surface_variant = get_color("on_surface_variant", if is_dark { "#ccc4cf" } else { "#4b454d" });

    // Validate and enforce WCAG AA (>= 4.5:1) against Level 2 card containers
    let card_bg = colors.get("surface_container_highest").cloned().unwrap_or_else(|| colors["surface_container"].clone());
    let on_surface = ensure_wcag_contrast(&raw_on_surface, &card_bg, 4.5, is_dark);
    let on_surface_variant = ensure_wcag_contrast(&raw_on_surface_variant, &card_bg, 4.5, is_dark);

    let error_hex = get_color("error", if is_dark { "#ffb4ab" } else { "#ba1a1a" });
    let raw_on_error = get_color("on_error", if is_dark { "#690005" } else { "#ffffff" });
    let on_error = ensure_wcag_contrast(&raw_on_error, &error_hex, 4.5, !is_dark);

    colors.insert("on_surface".into(), on_surface);
    colors.insert("on_surface_variant".into(), on_surface_variant);
    colors.insert("background".into(), colors["surface"].clone());
    colors.insert("outline".into(), get_color("outline", if is_dark { "#958e99" } else { "#7c757e" }));
    colors.insert("outline_variant".into(), get_color("outline_variant", if is_dark { "#4a454e" } else { "#cdc4ce" }));
    colors.insert("error".into(), error_hex);
    colors.insert("on_error".into(), on_error);
    colors.insert("success".into(), get_color("success", "#92e8ae"));
    colors.insert("warning".into(), get_color("warning", "#e8bd92"));
    colors.insert("scrim".into(), get_color("scrim", "#000000"));

    let ansi = synthesize_ansi_palette(
        &colors["primary"],
        is_dark,
        &colors["surface"],
        &colors["surface_container_high"],
        &colors["on_surface"],
        &colors["outline"],
    );
    for (k, v) in ansi {
        colors.insert(k, v);
    }

    if let Some(t2) = colors.get("term2") {
        colors.insert("success".into(), t2.clone());
    }
    if let Some(t3) = colors.get("term3") {
        colors.insert("warning".into(), t3.clone());
    }
    if let Some(t1) = colors.get("term1") {
        colors.insert("error".into(), t1.clone());
    }

    (mode, colors)
}

pub fn get_standard_terminal_palette(mode: &str) -> HashMap<&'static str, &'static str> {
    let mut m = HashMap::new();
    if mode == "light" {
        m.insert("background", "#ffffff");
        m.insert("foreground", "#000000");
        m.insert("cursor", "#000000");
        m.insert("cursor_text", "#ffffff");
        m.insert("selection_background", "#cbd5e1");
        m.insert("selection_foreground", "#000000");
        m.insert("color0", "#ffffff");
        m.insert("color1", "#dc2626");
        m.insert("color2", "#16a34a");
        m.insert("color3", "#a16207");
        m.insert("color4", "#2563eb");
        m.insert("color5", "#9333ea");
        m.insert("color6", "#0891b2");
        m.insert("color7", "#3f3f46");
        m.insert("color8", "#64748b");
        m.insert("color9", "#dc2626");
        m.insert("color10", "#15803d");
        m.insert("color11", "#a16207");
        m.insert("color12", "#1d4ed8");
        m.insert("color13", "#7e22ce");
        m.insert("color14", "#0e7490");
        m.insert("color15", "#000000");
        m.insert("url_color", "#1d4ed8");
    } else {
        m.insert("background", "#000000");
        m.insert("foreground", "#ffffff");
        m.insert("cursor", "#ffffff");
        m.insert("cursor_text", "#000000");
        m.insert("selection_background", "#334155");
        m.insert("selection_foreground", "#ffffff");
        m.insert("color0", "#000000");
        m.insert("color1", "#ef4444");
        m.insert("color2", "#22c55e");
        m.insert("color3", "#eab308");
        m.insert("color4", "#3b82f6");
        m.insert("color5", "#a855f7");
        m.insert("color6", "#06b6d4");
        m.insert("color7", "#e4e4e7");
        m.insert("color8", "#808080");
        m.insert("color9", "#f87171");
        m.insert("color10", "#4ade80");
        m.insert("color11", "#fde047");
        m.insert("color12", "#60a5fa");
        m.insert("color13", "#c084fc");
        m.insert("color14", "#22d3ee");
        m.insert("color15", "#ffffff");
        m.insert("url_color", "#60a5fa");
    }
    m
}

fn find_templates_dir() -> PathBuf {
    let state_templates = get_state_dir()
        .parent()
        .map(|p| p.join("repos").join("twili-cli").join("templates"));
    if let Some(p) = state_templates.filter(|p| p.is_dir()) {
        return p;
    }
    // Dev builds: only accept `target/{debug,release}/twili -> ../templates`.
    // Never walk the caller's working directory, which could belong to another project.
    if let Ok(exe) = std::env::current_exe() {
        let target_dir = exe.parent().and_then(|p| p.parent());
        if target_dir
            .and_then(|p| p.file_name())
            .is_some_and(|n| n.to_string_lossy() == "target")
        {
            let cand = target_dir
                .and_then(|p| p.parent())
                .map(|p| p.join("templates"));
            if let Some(p) = cand.filter(|p| p.is_dir()) {
                return p;
            }
        }
    }
    PathBuf::from("/usr/share/twili/templates")
}

pub fn resolve_lock_wallpaper(wall_path: &Path, out_filename: &str) -> String {
    if !wall_path.is_file() {
        return "screenshot".to_string();
    }
    let ext = wall_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    if matches!(ext.as_str(), "mp4" | "webm" | "mkv" | "gif" | "webp") {
        let png_path = crate::wallpaper::get_cache_dir().join(out_filename);
        if let Some(p) = png_path.parent() {
            let _ = fs::create_dir_all(p);
        }
        let stamp_path = png_path.with_extension("src");
        let expected_stamp = fs::metadata(wall_path).ok().map(|m| {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| format!("{}:{}", d.as_secs(), d.subsec_nanos()))
                .unwrap_or_default();
            format!("{}\n{}\n{}", wall_path.display(), mtime, m.len())
        });
        if let Some(ref stamp) = expected_stamp {
            if png_path.is_file()
                && fs::read_to_string(&stamp_path).ok().as_deref() == Some(stamp.as_str())
            {
                return png_path.to_string_lossy().into_owned();
            }
        }
        let mut args = vec!["-y"];
        if matches!(ext.as_str(), "mp4" | "webm" | "mkv") {
            args.extend(["-ss", "00:00:01"]);
        }
        let in_str = wall_path.to_string_lossy();
        let out_str = png_path.to_string_lossy();
        args.extend(["-i", in_str.as_ref(), "-frames:v", "1", "-update", "1", out_str.as_ref()]);
        if Command::new("ffmpeg").args(&args).output().is_ok_and(|o| o.status.success()) && png_path.is_file() {
            if let Some(ref stamp) = expected_stamp {
                let _ = fs::write(&stamp_path, stamp);
            }
            return out_str.into_owned();
        }
        return "screenshot".to_string();
    }

    wall_path.to_string_lossy().into_owned()
}

pub fn apply_subtle_dither(img: &mut image::RgbaImage) {
    for (x, y, px) in img.enumerate_pixels_mut() {
        let h = x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663);
        let d0 = ((h & 0x3) as i16) - 1;
        let d1 = (((h >> 2) & 0x3) as i16) - 1;
        let d2 = (((h >> 4) & 0x3) as i16) - 1;
        px[0] = (px[0] as i16 + d0).clamp(0, 255) as u8;
        px[1] = (px[1] as i16 + d1).clamp(0, 255) as u8;
        px[2] = (px[2] as i16 + d2).clamp(0, 255) as u8;
    }
}

pub fn generate_blurred_to(src_str: &str, out_filename: &str) -> String {
    if src_str == "screenshot" {
        return "screenshot".to_string();
    }
    let src_path = Path::new(src_str);
    if !src_path.is_file() {
        return src_str.to_string();
    }
    let out_path = crate::wallpaper::get_cache_dir().join(out_filename);
    if let Some(parent) = out_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let stamp_path = out_path.with_extension("src");
    let expected_stamp = fs::metadata(src_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| format!("{src_str}\n{}:{}", d.as_secs(), d.subsec_nanos()));

    if out_path.is_file() {
        if let Some(ref stamp) = expected_stamp {
            if fs::read_to_string(&stamp_path).ok().as_deref() == Some(stamp.as_str()) {
                return out_path.to_string_lossy().into_owned();
            }
        }
    }
    if let Ok(img) = image::open(src_path) {
        let scaled = if img.width() > 1920 {
            img.thumbnail(1920, 1080)
        } else {
            img
        };
        let mut blurred = image::imageops::blur(&scaled, 18.0);
        apply_subtle_dither(&mut blurred);
        if blurred.save(&out_path).is_ok() && out_path.is_file() {
            if let Some(ref stamp) = expected_stamp {
                let _ = fs::write(&stamp_path, stamp);
            }
            return out_path.to_string_lossy().into_owned();
        }
    }
    let out_str = out_path.to_string_lossy().into_owned();
    if Command::new("ffmpeg")
        .args(["-y", "-i", src_str, "-vf", "scale=1920:-2,gblur=sigma=18", "-frames:v", "1", &out_str])
        .output()
        .is_ok_and(|o| o.status.success())
        && out_path.is_file()
    {
        if let Some(ref stamp) = expected_stamp {
            let _ = fs::write(&stamp_path, stamp);
        }
        return out_str;
    }
    src_str.to_string()
}

pub fn generate_blurred_lock_wallpaper(src_str: &str) -> String {
    generate_blurred_to(src_str, "lock_wallpaper_blurred.png")
}

fn copy_wallpaper_to_cache(src: &str, out_filename: &str) {
    let src_path = Path::new(src);
    let out_path = crate::wallpaper::get_cache_dir().join(out_filename);
    if !src_path.is_file() || src_path == out_path.as_path() {
        return;
    }
    if let Some(parent) = out_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::copy(src_path, &out_path).is_ok() {
        let _ = fs::remove_file(out_path.with_extension("src"));
    }
}

pub fn read_sddm_wallpaper_path(state_home: &Path) -> Option<PathBuf> {
    let p = state_home.join("twili").join("sddm_wallpaper_path");
    let raw = fs::read_to_string(p).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let cand = PathBuf::from(trimmed);
    if cand.is_file() { Some(cand) } else { None }
}

/// Resolves the active Zen Browser profile directory from `<zen_dir>/profiles.ini`,
/// falling back to subdirectories containing `prefs.js` (preferring `Default`/`release`).
pub fn resolve_zen_profile_dir(zen_dir: &Path) -> Option<PathBuf> {
    if let Ok(raw) = fs::read_to_string(zen_dir.join("profiles.ini")) {
        let mut section = String::new();
        let mut install_default: Option<PathBuf> = None;
        let mut default_profile: Option<PathBuf> = None;
        let mut first_profile: Option<PathBuf> = None;

        let mut cur_path: Option<String> = None;
        let mut cur_relative = true;
        let mut cur_default = false;

        let flush_profile = |sec: &str,
                             path: &mut Option<String>,
                             rel: &mut bool,
                             def: &mut bool,
                             def_slot: &mut Option<PathBuf>,
                             first_slot: &mut Option<PathBuf>| {
            if sec.starts_with("Profile") {
                if let Some(p) = path.take() {
                    let resolved = if *rel { zen_dir.join(&p) } else { PathBuf::from(&p) };
                    if resolved.is_dir() {
                        if *def && def_slot.is_none() {
                            *def_slot = Some(resolved.clone());
                        }
                        if first_slot.is_none() {
                            *first_slot = Some(resolved);
                        }
                    }
                }
            }
            *path = None;
            *rel = true;
            *def = false;
        };

        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if let Some(sec) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                flush_profile(&section, &mut cur_path, &mut cur_relative, &mut cur_default, &mut default_profile, &mut first_profile);
                section = sec.trim().to_string();
                continue;
            }
            let Some((k, v)) = trimmed.split_once('=') else { continue };
            let (key, val) = (k.trim(), v.trim());
            if section.starts_with("Install") && key == "Default" && !val.is_empty() && install_default.is_none() {
                let cand = zen_dir.join(val);
                if cand.is_dir() {
                    install_default = Some(cand);
                }
            } else if section.starts_with("Profile") {
                match key {
                    "Path" if !val.is_empty() => cur_path = Some(val.to_string()),
                    "IsRelative" => cur_relative = val != "0",
                    "Default" => cur_default = val == "1",
                    _ => {}
                }
            }
        }
        flush_profile(&section, &mut cur_path, &mut cur_relative, &mut cur_default, &mut default_profile, &mut first_profile);

        if let Some(found) = install_default.or(default_profile).or(first_profile) {
            return Some(found);
        }
    }

    // Fallback when profiles.ini is absent or points to missing dirs: scan for prefs.js
    let mut candidates: Vec<PathBuf> = fs::read_dir(zen_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.join("prefs.js").is_file())
        .collect();
    candidates.sort();
    candidates
        .iter()
        .find(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
            name.contains("default") || name.contains("release")
        })
        .cloned()
        .or_else(|| candidates.into_iter().next())
}

pub fn read_lock_preset() -> String {
    let state_home = std::env::var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".local").join("state")
        });
    let path = state_home.join("twili").join("lock_preset");
    if let Ok(raw) = fs::read_to_string(path) {
        let trimmed = raw.trim();
        if matches!(trimmed, "notch-frame" | "minimal-center" | "side-card" | "caelestia-bento") {
            return trimmed.to_string();
        }
    }
    "notch-frame".to_string()
}

fn read_configured_avatar_path(state_home: &Path, home_dir: &Path) -> Option<String> {
    let cfg_path = state_home.join("twili").join("config.json");
    if let Ok(raw) = fs::read_to_string(cfg_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(avatar) = val.get("avatarPath").and_then(|v| v.as_str()) {
                let trimmed = avatar.trim();
                let stripped = trimmed.strip_prefix("file://").unwrap_or(trimmed);
                let path = Path::new(stripped);
                if path.is_file() {
                    let ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.to_ascii_lowercase());
                    if matches!(ext.as_deref(), Some("png" | "jpg" | "jpeg" | "webp")) {
                        return Some(stripped.to_string());
                    }
                }
            }
        }
    }
    if home_dir.join(".face").is_file() {
        return Some("~/.face".to_string());
    }
    None
}

fn read_configured_fonts(state_home: &Path) -> (String, String) {
    let cfg_path = state_home.join("twili").join("config.json");
    if let Ok(raw) = fs::read_to_string(cfg_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            let ui = val
                .get("uiFontFamily")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("sans-serif")
                .to_string();
            let mono = val
                .get("monoFontFamily")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("monospace")
                .to_string();
            return (ui, mono);
        }
    }
    ("sans-serif".to_string(), "monospace".to_string())
}

pub fn resolve_template_content(
    user_dir: &Path,
    sys_dir: &Path,
    rel_path: &str,
    embedded: Option<&str>,
) -> Option<String> {
    for base in [user_dir, sys_dir] {
        let p = base.join(rel_path);
        if p.is_file() {
            if let Ok(c) = fs::read_to_string(&p) {
                return Some(c);
            }
        }
    }
    embedded.map(|s| s.to_string())
}

struct TemplateTarget {
    name: &'static str,
    rel_path: &'static str,
    out_path: PathBuf,
    embedded: Option<&'static str>,
    only_if_parent_exists: bool,
}

pub fn render_all_templates(state: &ThemeState) -> Result<(), String> {
    let config_home = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".config")
        });
    let state_home = std::env::var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".local").join("state")
        });

    let templates_dir = find_templates_dir();
    let user_templates_dir = config_home.join("twili").join("templates");

    let mut colors_dict: HashMap<String, String> = state.colors.clone();
    for (k, v) in &state.colors {
        if v.starts_with('#') {
            colors_dict.insert(format!("{}_strip", k), v.trim_start_matches('#').to_string());
        }
    }
    if !colors_dict.contains_key("term_command") {
        if let Some(p) = colors_dict.get("primary").cloned() {
            colors_dict.insert("term_command".into(), p);
        }
    }

    let terminal_mode = if state.mode == "light" { "light" } else { "dark" };
    let mut terminal_palette: HashMap<String, String> = get_standard_terminal_palette(terminal_mode)
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    for i in 0..16 {
        let tk = format!("term{}", i);
        if let Some(val) = state.colors.get(&tk) {
            terminal_palette.insert(format!("color{}", i), val.clone());
        }
    }
    for (src_key, dst_key) in [
        ("term_bg", "background"),
        ("term_fg", "foreground"),
        ("term_sel_bg", "selection_background"),
        ("term_sel_fg", "selection_foreground"),
        ("term_cursor", "cursor"),
        ("term_cursor_text", "cursor_text"),
        ("term_url", "url_color"),
    ] {
        if let Some(val) = state.colors.get(src_key) {
            terminal_palette.insert(dst_key.to_string(), val.clone());
        }
    }

    let home_dir = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let mut targets: Vec<TemplateTarget> = vec![
        TemplateTarget { name: "hyprland_lua", rel_path: "hyprland/generated.lua.j2", out_path: config_home.join("hypr/scheme/generated.lua"), embedded: None, only_if_parent_exists: false },
        TemplateTarget { name: "hyprland_conf", rel_path: "hyprland/colors.conf.j2", out_path: config_home.join("hypr/colors.conf"), embedded: None, only_if_parent_exists: false },
        TemplateTarget { name: "kitty", rel_path: "kitty/colors.conf.j2", out_path: config_home.join("kitty/colors.conf"), embedded: None, only_if_parent_exists: false },
        TemplateTarget { name: "fish", rel_path: "fish/colors.fish.j2", out_path: config_home.join("fish/colors.fish"), embedded: None, only_if_parent_exists: false },
        TemplateTarget { name: "starship", rel_path: "starship/starship.toml.j2", out_path: config_home.join("starship.toml"), embedded: Some(include_str!("../templates/starship/starship.toml.j2")), only_if_parent_exists: false },
        TemplateTarget { name: "fastfetch", rel_path: "fastfetch/config.jsonc.j2", out_path: config_home.join("fastfetch/config.jsonc"), embedded: Some(include_str!("../templates/fastfetch/config.jsonc.j2")), only_if_parent_exists: false },
        TemplateTarget { name: "cava", rel_path: "cava/config.j2", out_path: config_home.join("cava/config"), embedded: Some(include_str!("../templates/cava/config.j2")), only_if_parent_exists: false },
        TemplateTarget { name: "gtk3", rel_path: "gtk/colors.css.j2", out_path: config_home.join("gtk-3.0/colors.css"), embedded: None, only_if_parent_exists: false },
        TemplateTarget { name: "gtk4", rel_path: "gtk/colors.css.j2", out_path: config_home.join("gtk-4.0/colors.css"), embedded: None, only_if_parent_exists: false },
        TemplateTarget { name: "kvantum_conf", rel_path: "kvantum/Twili.kvconfig.j2", out_path: config_home.join("Kvantum/Twili/Twili.kvconfig"), embedded: None, only_if_parent_exists: false },
        TemplateTarget { name: "kvantum_svg", rel_path: "kvantum/Twili.svg.j2", out_path: config_home.join("Kvantum/Twili/Twili.svg"), embedded: None, only_if_parent_exists: false },
        TemplateTarget { name: "hyprlock_preset", rel_path: "hyprland/hyprlock_preset.conf.j2", out_path: state_home.join("twili/hyprlock_preset.conf"), embedded: None, only_if_parent_exists: false },
        TemplateTarget { name: "sddm", rel_path: "sddm/theme.conf.j2", out_path: state_home.join("twili/sddm_theme.conf"), embedded: Some(include_str!("../templates/sddm/theme.conf.j2")), only_if_parent_exists: false },
        // Targets opcionales estilo Caelestia: solo se escriben si la app existe en ~/.config
        TemplateTarget { name: "btop", rel_path: "extras/btop.theme", out_path: config_home.join("btop/themes/twili.theme"), embedded: Some("theme[main_bg]=\"{{ colors.background }}\"\ntheme[main_fg]=\"{{ colors.on_surface }}\"\ntheme[title]=\"{{ colors.primary }}\"\ntheme[hi_fg]=\"{{ colors.secondary }}\"\ntheme[selected_bg]=\"{{ colors.primary_container }}\"\ntheme[selected_fg]=\"{{ colors.on_primary_container }}\"\n"), only_if_parent_exists: true },
        TemplateTarget { name: "discord", rel_path: "extras/discord.scss", out_path: config_home.join("Vencord/themes/twili.theme.css"), embedded: Some(":root { --background-primary: {{ colors.background }}; --background-secondary: {{ colors.surface_container }}; --text-normal: {{ colors.on_surface }}; --brand-experiment: {{ colors.primary }}; }\n"), only_if_parent_exists: true },
        TemplateTarget { name: "htop", rel_path: "extras/htop.theme", out_path: config_home.join("htop/twili.theme"), embedded: Some("# Twili htop palette: {{ colors.primary }} / {{ colors.surface }}\n"), only_if_parent_exists: true },
        TemplateTarget { name: "nvtop", rel_path: "extras/nvtop.colors", out_path: config_home.join("nvtop/nvtop.colors"), embedded: Some("background = {{ colors.background }}\nforeground = {{ colors.on_surface }}\naccent = {{ colors.primary }}\n"), only_if_parent_exists: true },
        TemplateTarget { name: "spicetify", rel_path: "extras/spicetify.ini", out_path: config_home.join("spicetify/Themes/Twili/color.ini"), embedded: Some("[Twili]\ntext = {{ colors.on_surface_strip }}\nsubtext = {{ colors.on_surface_variant_strip }}\nmain = {{ colors.background_strip }}\nsidebar = {{ colors.surface_container_strip }}\nbutton = {{ colors.primary_strip }}\n"), only_if_parent_exists: true },
        TemplateTarget { name: "thunar", rel_path: "extras/thunar.css", out_path: config_home.join("gtk-3.0/thunar-twili.css"), embedded: Some(".thunar { background-color: {{ colors.background }}; color: {{ colors.on_surface }}; }\n"), only_if_parent_exists: true },
        TemplateTarget { name: "warp", rel_path: "extras/warp.yaml", out_path: config_home.join("warp-terminal/themes/twili.yaml"), embedded: Some("accent: \"{{ colors.primary }}\"\nbackground: \"{{ colors.background }}\"\nforeground: \"{{ colors.on_surface }}\"\n"), only_if_parent_exists: true },
        TemplateTarget { name: "zed", rel_path: "extras/zed.json", out_path: config_home.join("zed/themes/twili.json"), embedded: Some("{\"name\":\"Twili\",\"themes\":[{\"name\":\"Twili\",\"appearance\":\"{{ mode }}\",\"style\":{\"background\":\"{{ colors.background }}\",\"text\":\"{{ colors.on_surface }}\"}}]}\n"), only_if_parent_exists: true },
        TemplateTarget { name: "qtengine", rel_path: "extras/qtengine.json", out_path: config_home.join("qtengine/theme.json"), embedded: Some("{\"palette\":{\"window\":\"{{ colors.background }}\",\"windowText\":\"{{ colors.on_surface }}\",\"highlight\":\"{{ colors.primary }}\"}}\n"), only_if_parent_exists: true },
    ];
    let zen_bases = [config_home.join("zen"), PathBuf::from(&home_dir).join(".zen")];
    if let Some(zen_profile) = zen_bases.iter().find_map(|b| resolve_zen_profile_dir(b)) {
        let chrome_dir = zen_profile.join("chrome");
        let _ = fs::create_dir_all(&chrome_dir);
        targets.push(TemplateTarget {
            name: "zen_chrome",
            rel_path: "zen/userChrome.css.j2",
            out_path: chrome_dir.join("userChrome.css"),
            embedded: Some(include_str!("../templates/zen/userChrome.css.j2")),
            only_if_parent_exists: false,
        });
        targets.push(TemplateTarget {
            name: "zen_content",
            rel_path: "zen/userContent.css.j2",
            out_path: chrome_dir.join("userContent.css"),
            embedded: Some(include_str!("../templates/zen/userContent.css.j2")),
            only_if_parent_exists: false,
        });
        targets.push(TemplateTarget {
            name: "zen_userjs",
            rel_path: "zen/user.js.j2",
            out_path: zen_profile.join("user.js"),
            embedded: Some(include_str!("../templates/zen/user.js.j2")),
            only_if_parent_exists: false,
        });
    }

    let desktop_src_path = state.wallpaper_path.as_deref().map(Path::new);
    let raw_lock_wallpaper = desktop_src_path
        .map(|p| resolve_lock_wallpaper(p, "lock_wallpaper.png"))
        .unwrap_or_else(|| "screenshot".to_string());
    let lock_wallpaper = generate_blurred_lock_wallpaper(&raw_lock_wallpaper);
    let sddm_src_path = read_sddm_wallpaper_path(&state_home)
        .or_else(|| state.wallpaper_path.as_deref().map(PathBuf::from));
    let sddm_ext = sddm_src_path
        .as_deref()
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    let sddm_is_video = matches!(sddm_ext.as_str(), "mp4" | "webm" | "mkv");
    let (sddm_background, sddm_blurred_background) = if let Some(ref sp) = sddm_src_path {
        let same_source = desktop_src_path.is_some_and(|dp| {
            dp == sp.as_path()
                || dp
                    .canonicalize()
                    .ok()
                    .zip(sp.canonicalize().ok())
                    .is_some_and(|(a, b)| a == b)
        });
        if same_source {
            copy_wallpaper_to_cache(&raw_lock_wallpaper, "sddm_wallpaper.png");
            copy_wallpaper_to_cache(&lock_wallpaper, "sddm_wallpaper_blurred.png");
        } else {
            let resolved_sddm_img = resolve_lock_wallpaper(sp, "sddm_wallpaper.png");
            copy_wallpaper_to_cache(&resolved_sddm_img, "sddm_wallpaper.png");
            let _ = generate_blurred_to(&resolved_sddm_img, "sddm_wallpaper_blurred.png");
        }
        let sharp = if sddm_is_video {
            format!("background.{}", sddm_ext)
        } else {
            "background.png".to_string()
        };
        (sharp, "background_blurred.png".to_string())
    } else {
        ("background.png".to_string(), "background_blurred.png".to_string())
    };
    let lock_preset = read_lock_preset();
    let (ui_font, mono_font) = read_configured_fonts(&state_home);
    let avatar_path = read_configured_avatar_path(&state_home, Path::new(&home_dir)).unwrap_or_default();

    let env = Environment::new();
    for t in targets {
        if t.only_if_parent_exists && !t.out_path.parent().is_some_and(|p| p.is_dir()) {
            continue;
        }
        let Some(template_content) = resolve_template_content(&user_templates_dir, &templates_dir, t.rel_path, t.embedded) else {
            continue;
        };

        let rendered = env.render_str(&template_content, context! {
            mode => state.mode,
            colors => colors_dict,
            terminal => terminal_palette,
            lock_wallpaper => lock_wallpaper,
            sddm_background => sddm_background,
            sddm_blurred_background => sddm_blurred_background,
            lock_preset => lock_preset,
            ui_font => ui_font,
            mono_font => mono_font,
            avatar_path => avatar_path,
        }).map_err(|e| format!("Error renderizando {}: {}", t.name, e))?;

        if t.name.starts_with("zen_") || matches!(t.name, "fastfetch" | "cava") {
            backup_if_unmanaged(&t.out_path);
        }

        atomic_write(&t.out_path, &rendered)
            .map_err(|e| format!("Error escribiendo {}: {}", t.out_path.display(), e))?;
    }

    // KDE (polkit-kde-agent, diálogos Qt): solo se sustituyen las secciones de color.
    let kdeglobals_path = config_home.join("kdeglobals");
    let existing_kdeglobals = match fs::read_to_string(&kdeglobals_path) {
        Ok(content) => content,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("Error leyendo {}: {}", kdeglobals_path.display(), e)),
    };
    let merged_kdeglobals =
        merge_kdeglobals(&existing_kdeglobals, &render_kdeglobals_sections(state));
    backup_if_unmanaged(&kdeglobals_path);
    atomic_write(&kdeglobals_path, &merged_kdeglobals)
        .map_err(|e| format!("Error escribiendo {}: {}", kdeglobals_path.display(), e))?;

    // Asegurar kvantum.kvconfig con theme=Twili
    let kvantum_general = config_home.join("Kvantum").join("kvantum.kvconfig");
    backup_if_unmanaged(&kvantum_general);
    let _ = atomic_write(&kvantum_general, "[General]\ntheme=Twili\n");

    Ok(())
}

const KDE_COLOR_SECTIONS: &[&str] = &[
    "Colors:Window",
    "Colors:View",
    "Colors:Button",
    "Colors:Selection",
    "Colors:Tooltip",
    "Colors:Header",
    "Colors:Complementary",
];

fn kde_ensure_contrast(fg: &str, bg: &str, alt: &str, is_dark: bool) -> String {
    let bg_lum = relative_luminance(bg);
    let alt_lum = relative_luminance(alt);
    let worst = if is_dark {
        if bg_lum >= alt_lum { bg } else { alt }
    } else if bg_lum <= alt_lum {
        bg
    } else {
        alt
    };
    ensure_wcag_contrast(fg, worst, 4.5, is_dark)
}

fn render_kde_section(
    name: &str,
    bg: &str,
    alt: &str,
    colors: &HashMap<String, String>,
    is_dark: bool,
) -> String {
    let fallback = if is_dark { "#ffffff" } else { "#000000" };
    let pick = |key: &str| colors.get(key).map(String::as_str).unwrap_or(fallback);
    let fg = |key: &str| kde_ensure_contrast(pick(key), bg, alt, is_dark);
    let selected = name == "Colors:Selection";
    let normal_key = if selected { "on_primary" } else { "on_surface" };
    let active_key = if selected { "on_primary" } else { "primary" };
    let inactive_key = if selected { "on_primary" } else { "on_surface_variant" };
    let link_key = if selected { "on_primary" } else { "primary" };
    let visited_key = if selected { "on_primary" } else { "secondary" };
    let decoration_focus = fg("primary");
    let decoration_hover = fg("primary");

    format!(
        "[{name}]\nBackgroundAlternate={alt}\nBackgroundNormal={bg}\nDecorationFocus={decoration_focus}\nDecorationHover={decoration_hover}\nForegroundActive={}\nForegroundInactive={}\nForegroundLink={}\nForegroundNegative={}\nForegroundNeutral={}\nForegroundNormal={}\nForegroundPositive={}\nForegroundVisited={}\n",
        fg(active_key),
        fg(inactive_key),
        fg(link_key),
        fg("error"),
        fg("warning"),
        fg(normal_key),
        fg("success"),
        fg(visited_key),
    )
}

fn render_kdeglobals_sections(state: &ThemeState) -> String {
    let is_dark = state.mode != "light";
    let fallback = if is_dark { "#000000" } else { "#ffffff" };
    let pick = |key: &str, default: &str| {
        state
            .colors
            .get(key)
            .cloned()
            .unwrap_or_else(|| default.to_string())
    };
    let surface = pick("surface", fallback);
    let background = pick("background", &surface);
    let container = pick("surface_container", &surface);
    let container_low = pick("surface_container_low", &surface);
    let container_lowest = pick("surface_container_lowest", &container_low);
    let container_high = pick("surface_container_high", &container);
    let container_highest = pick("surface_container_highest", &container_high);
    let primary = pick("primary", "");
    let primary = if primary.is_empty() {
        pick("on_surface", if is_dark { "#ffffff" } else { "#000000" })
    } else {
        primary
    };

    [
        ("Colors:Window", background.as_str(), container.as_str()),
        ("Colors:View", container_lowest.as_str(), container_low.as_str()),
        ("Colors:Button", container_high.as_str(), container.as_str()),
        ("Colors:Selection", primary.as_str(), primary.as_str()),
        ("Colors:Tooltip", container_highest.as_str(), container_high.as_str()),
        ("Colors:Header", container.as_str(), container_high.as_str()),
        ("Colors:Complementary", container_low.as_str(), surface.as_str()),
    ]
    .into_iter()
    .map(|(name, bg, alt)| render_kde_section(name, bg, alt, &state.colors, is_dark))
    .collect::<Vec<_>>()
    .join("\n")
}

fn merge_kdeglobals(existing: &str, sections: &str) -> String {
    let mut kept = String::with_capacity(existing.len() + sections.len() + 1);
    let mut skipping = false;
    for line in existing.split_inclusive('\n') {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            skipping = KDE_COLOR_SECTIONS.contains(&name);
        }
        if !skipping {
            kept.push_str(line);
        }
    }
    if !kept.is_empty() && !kept.ends_with('\n') {
        kept.push('\n');
    }
    kept.push_str(sections);
    kept
}

fn backup_if_unmanaged(path: &Path) {
    if !path.is_file() {
        return;
    }
    let fname = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let bak = path.with_file_name(format!("{fname}.twili-bak"));
    if bak.exists() {
        return;
    }
    if let Ok(content) = fs::read_to_string(path) {
        if content.contains("Twili") {
            return;
        }
    }
    let _ = fs::copy(path, bak);
}

pub fn reload_all_components(mode: &str) {
    // 1. Hyprland
    let _ = Command::new("hyprctl").arg("reload").output();

    // 2. Kitty (socket + SIGUSR1 para recarga instantánea en vivo)
    let config_home = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".config")
        });
    let kitty_conf = config_home.join("kitty").join("colors.conf");
    if kitty_conf.is_file() {
        let _ = Command::new("kitty")
            .args(["@", "--to", "unix:@mykitty", "set-colors", "--all", "--configured"])
            .arg(&kitty_conf)
            .output();
    }
    let _ = Command::new("pkill").args(["-USR1", "-x", "kitty"]).output();

    // 3. GTK / xdg-desktop-portal / Navegadores (Firefox, Chromium, Electron)
    let gsettings_val = if mode == "dark" { "prefer-dark" } else { "prefer-light" };
    let _ = Command::new("gsettings")
        .args(["set", "org.gnome.desktop.interface", "color-scheme", gsettings_val])
        .output();
    if let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
        .output()
    {
        if out.status.success() {
            let cur = String::from_utf8_lossy(&out.stdout).trim().trim_matches('\'').to_string();
            if !cur.is_empty() {
                // Toggle via empty value so GSettings emits a live reload signal to GTK/Gecko apps.
                let _ = Command::new("gsettings")
                    .args(["set", "org.gnome.desktop.interface", "gtk-theme", ""])
                    .output();
                let _ = Command::new("gsettings")
                    .args(["set", "org.gnome.desktop.interface", "gtk-theme", &cur])
                    .output();
            }
        }
    }

    // 4. Fish
    let fish_conf = config_home.join("fish").join("colors.fish");
    if fish_conf.is_file() {
        let _ = Command::new("fish")
            .args(["-c", "source \"$argv[1]\"", "--", &fish_conf.to_string_lossy()])
            .output();
    }
}

pub fn extract_thumbnail_if_animated(wall_path: &Path) -> PathBuf {
    let ext = wall_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    if ext == "mp4" || ext == "webm" || ext == "mkv" || ext == "gif" {
        let id = crate::wallpaper::compute_file_id(wall_path);
        let twili_thumb = crate::wallpaper::get_thumbs_dir().join(format!("{}.webp", id));
        if twili_thumb.is_file() {
            return twili_thumb;
        }

        let thumb_path = get_state_dir().join("wallpaper_thumbnail.jpg");
        if let Some(p) = thumb_path.parent() {
            let _ = fs::create_dir_all(p);
        }
        let _ = Command::new("ffmpeg")
            .args(["-y", "-ss", "00:00:01", "-i"])
            .arg(wall_path)
            .args(["-vframes", "1", "-update", "1"])
            .arg(&thumb_path)
            .output();
        if thumb_path.is_file() {
            return thumb_path;
        }
    }
    wall_path.to_path_buf()
}

pub fn compute_wallpaper_palette(
    wall_path: &Path,
    mode_arg: &str,
    style: &StyleSpec,
    scheme_type: Option<&str>,
) -> Result<(String, HashMap<String, String>), String> {
    let resolved_mode = if mode_arg == "light" { "light" } else { "dark" };
    let effective_scheme = if let Some(t) = style.matugen_type {
        Some(t.to_string())
    } else if let Some(t) = scheme_type {
        Some(t.to_string())
    } else {
        crate::wallpaper::find_catalog_entry(wall_path).map(|e| e.suggested_scheme)
    };
    let target_img = extract_thumbnail_if_animated(wall_path);
    let mut cmd = Command::new("matugen");
    cmd.arg("image")
        .arg(&target_img)
        .args(["-m", resolved_mode, "-j", "hex", "--source-color-index", "0"]);
    if let Some(st) = effective_scheme.as_deref() {
        cmd.args(["-t", st]);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Fallo al ejecutar matugen: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("matugen error: {}", err));
    }

    let json_data: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Error decodificando json de matugen: {}", e))?;

    Ok(parse_matugen_palette_with_style(&json_data, resolved_mode, style))
}

fn auto_mode_for_wallpaper(wall_path: &Path) -> &'static str {
    if crate::wallpaper::find_catalog_entry(wall_path)
        .is_some_and(|e| e.suggested_mode == "light")
    {
        "light"
    } else {
        "dark"
    }
}

pub fn apply_theme_from_wallpaper(
    wall_path: &Path,
    mode_arg: &str,
    scheme_type: Option<&str>,
) -> Result<ThemeState, String> {
    let _lock = acquire_theme_lock();
    apply_theme_from_wallpaper_inner(wall_path, mode_arg, scheme_type, None, false)
}

fn apply_theme_from_wallpaper_inner(
    wall_path: &Path,
    mode_arg: &str,
    scheme_type: Option<&str>,
    style_override: Option<&str>,
    reset_fixed_palette: bool,
) -> Result<ThemeState, String> {
    let current_state = load_theme_state();
    if !reset_fixed_palette && style_override.is_none() {
        if let Some(ref current) = current_state {
            if palettes::find(&current.preset).is_some() {
                let mut kept = current.clone();
                kept.wallpaper_path = Some(wall_path.to_string_lossy().to_string());
                kept.wallpaper_luma = None;
                kept.timestamp = iso8601_now();
                render_all_templates(&kept)?;
                kept.wallpaper_luma = measure_wallpaper_luma(wall_path);
                save_theme_state(&kept)?;
                reload_all_components(&kept.mode);
                return Ok(kept);
            }
        }
    }
    let stored_style = current_state
        .as_ref()
        .map(|s| resolve_style_name(&s.style))
        .unwrap_or_else(|| "auto".to_string());
    let requested_style = style_override
        .map(|s| s.trim().to_lowercase())
        .unwrap_or(stored_style);
    let style = style_spec(&requested_style)
        .ok_or_else(|| format!("Estilo desconocido: '{}'", requested_style))?;
    let style_name = style.name.to_string();

    let saved_scheme = read_color_scheme();
    let stored_mode_override = current_state
        .as_ref()
        .map(|s| s.mode_override.clone())
        .filter(|m| m == "dark" || m == "light" || m == "auto")
        .unwrap_or(saved_scheme);

    let req_mode = if mode_arg == "dark" || mode_arg == "light" {
        mode_arg
    } else if mode_arg == "auto" || (mode_arg == "smart" && stored_mode_override == "auto") {
        auto_mode_for_wallpaper(wall_path)
    } else if stored_mode_override == "dark" || stored_mode_override == "light" {
        stored_mode_override.as_str()
    } else {
        "dark"
    };

    let requested_mode_override = if mode_arg == "dark" || mode_arg == "light" || mode_arg == "auto" {
        mode_arg.to_string()
    } else {
        stored_mode_override.clone()
    };

    // Inhibit redundant background apply only when wallpaper, effective mode, override and style match
    if style_override.is_none() && (mode_arg == "smart" || mode_arg == "auto") && scheme_type.is_none() {
        if let Some(ref state) = current_state {
            if state.preset == "auto"
                && state.style == style_name
                && state.mode_override == requested_mode_override
            {
                if let Some(ref wp) = state.wallpaper_path {
                    if Path::new(wp) == wall_path && state.mode == req_mode {
                        eprintln!("Inhibiendo llamada redundante de post-procesado para '{}'", wall_path.display());
                        return Ok(state.clone());
                    }
                }
            }
        }
    }

    let (resolved_mode, colors) = compute_wallpaper_palette(wall_path, req_mode, style, scheme_type)?;
    let now_str = iso8601_now();

    if mode_arg == "dark" || mode_arg == "light" || mode_arg == "auto" {
        let _ = save_color_scheme(mode_arg);
    }
    let new_mode_override = requested_mode_override;

    let mut new_state = ThemeState {
        version: 1,
        mode: resolved_mode,
        mode_override: new_mode_override,
        preset: "auto".into(),
        style: style_name,
        wallpaper_path: Some(wall_path.to_string_lossy().to_string()),
        wallpaper_luma: None,
        timestamp: now_str,
        colors,
    };

    let mut early_state = new_state.clone();
    early_state.wallpaper_path = current_state
        .as_ref()
        .and_then(|s| s.wallpaper_path.clone());
    early_state.wallpaper_luma = current_state.as_ref().and_then(|s| s.wallpaper_luma);
    save_theme_state(&early_state)?;

    let render_result = render_all_templates(&new_state).and_then(|()| {
        new_state.wallpaper_luma = measure_wallpaper_luma(wall_path);
        save_theme_state(&new_state)
    });
    if let Err(err) = render_result {
        if let Some(prev) = current_state.as_ref() {
            let _ = save_theme_state(prev);
        } else {
            let _ = fs::remove_file(get_state_dir().join("current.json"));
        }
        return Err(err);
    }
    reload_all_components(&new_state.mode);

    Ok(new_state)
}

pub fn apply_preset(name: &str) -> Result<ThemeState, String> {
    let _lock = acquire_theme_lock();
    apply_preset_with_mode(name, None)
}

fn current_effective_mode(state: Option<&ThemeState>) -> &'static str {
    if let Some(s) = state {
        if s.mode == "light" {
            return "light";
        }
        if s.mode == "dark" {
            return "dark";
        }
    }
    if read_color_scheme() == "light" {
        "light"
    } else {
        "dark"
    }
}

fn resolve_fixed_mode(
    palette: &FixedPalette,
    requested: Option<&str>,
    current: Option<&ThemeState>,
) -> Result<&'static str, String> {
    if let Some(req) = requested {
        let clean = req.trim().to_lowercase();
        if clean != "dark" && clean != "light" {
            return Err(format!(
                "Modo inválido '{}'. Debe ser 'dark' o 'light'.",
                req
            ));
        }
        if let Some(file) = palette.files.iter().find(|f| f.mode == clean) {
            return Ok(file.mode);
        }
        return Err(format!(
            "La paleta '{}' no tiene modo '{}' (disponible: {})",
            palette.id,
            clean,
            palette.modes().join(", ")
        ));
    }
    let current_mode = current_effective_mode(current);
    if let Some(file) = palette.files.iter().find(|f| f.mode == current_mode) {
        return Ok(file.mode);
    }
    palette
        .files
        .first()
        .map(|f| f.mode)
        .ok_or_else(|| format!("La paleta '{}' no tiene modos", palette.id))
}

pub fn apply_fixed_palette(
    palette: &FixedPalette,
    requested_mode: Option<&str>,
) -> Result<ThemeState, String> {
    let current = load_theme_state();
    let mode = resolve_fixed_mode(palette, requested_mode, current.as_ref())?;
    let colors = palettes::load_colors(palette, mode)?;
    let style_name = current
        .as_ref()
        .map(|s| resolve_style_name(&s.style))
        .unwrap_or_else(|| "auto".to_string());
    let mode_override = current
        .as_ref()
        .map(|s| s.mode_override.clone())
        .filter(|m| m == "dark" || m == "light" || m == "auto")
        .unwrap_or_else(|| read_color_scheme());
    let wallpaper_path = current.as_ref().and_then(|s| s.wallpaper_path.clone());

    let mut new_state = ThemeState {
        version: 1,
        mode: mode.to_string(),
        mode_override,
        preset: palette.id.to_string(),
        style: style_name,
        wallpaper_path,
        wallpaper_luma: None,
        timestamp: iso8601_now(),
        colors,
    };

    render_all_templates(&new_state)?;
    new_state.wallpaper_luma = new_state
        .wallpaper_path
        .as_deref()
        .map(Path::new)
        .and_then(measure_wallpaper_luma);
    save_theme_state(&new_state)?;
    reload_all_components(&new_state.mode);
    Ok(new_state)
}

fn apply_preset_with_mode(name: &str, mode_override: Option<&str>) -> Result<ThemeState, String> {
    let clean = name.to_lowercase().trim().to_string();
    if clean == "auto" {
        let state = load_theme_state();
        if let Some(s) = state {
            if let Some(wp) = s.wallpaper_path {
                let p = PathBuf::from(wp);
                if p.is_file() {
                    let m = mode_override.unwrap_or("smart");
                    return apply_theme_from_wallpaper_inner(&p, m, None, None, true);
                }
            }
        }
        return Err("No hay wallpaper previo para aplicar preset auto".into());
    }

    if let Some(palette) = palettes::resolve_preset(&clean) {
        return apply_fixed_palette(palette, mode_override);
    }

    let (seed_color, default_mode, scheme_type): (&str, &str, String) = match clean.as_str() {
        "dark" => ("#7b5ba6", "dark", "scheme-tonal-spot".into()),
        "light" => ("#6750a4", "light", "scheme-tonal-spot".into()),
        "pastel" => ("#c8a8e0", "dark", "scheme-fruit-salad".into()),
        "solid" => ("#7c4dff", "dark", "scheme-fidelity".into()),
        "cappuccino" => ("#c6a0f6", "dark", "scheme-expressive".into()),
        _ => {
            if let Some(sp) = crate::scheme::find_scheme(&clean, None) {
                (sp.seed, sp.mode, format!("scheme-{}", sp.variant))
            } else {
                return Err(format!("Preset desconocido: '{}'", clean));
            }
        }
    };

    let resolved_mode = mode_override
        .filter(|&m| m == "dark" || m == "light")
        .or(Some(default_mode));
    apply_seed_palette(&clean, seed_color, resolved_mode, &scheme_type)
}

pub fn iso8601_now() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&t, &mut tm);
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec
        )
    }
}

pub fn apply_seed_palette(
    label: &str,
    seed_color: &str,
    mode_override: Option<&str>,
    scheme_type: &str,
) -> Result<ThemeState, String> {
    let mode = match mode_override {
        Some("light") => "light",
        _ => "dark",
    };

    let current = load_theme_state();
    let style_name = current
        .as_ref()
        .map(|s| resolve_style_name(&s.style))
        .unwrap_or_else(|| "auto".to_string());
    let spec = style_spec(&style_name).unwrap_or_else(default_style);

    let output = Command::new("matugen")
        .args([
            "color",
            "hex",
            seed_color,
            "-m",
            mode,
            "-t",
            scheme_type,
            "-j",
            "hex",
        ])
        .output()
        .map_err(|e| format!("Fallo al ejecutar matugen: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("matugen error: {}", err));
    }

    let json_data: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Error decodificando json de matugen: {}", e))?;

    let (resolved_mode, colors) = parse_matugen_palette_with_style(&json_data, mode, spec);

    let wp = current.and_then(|s| s.wallpaper_path);
    let now_str = iso8601_now();

    let mut new_state = ThemeState {
        version: 1,
        mode: resolved_mode,
        mode_override: mode_override.unwrap_or("auto").to_string(),
        preset: label.to_string(),
        style: style_name,
        wallpaper_path: wp,
        wallpaper_luma: None,
        timestamp: now_str,
        colors,
    };

    render_all_templates(&new_state)?;
    new_state.wallpaper_luma = new_state
        .wallpaper_path
        .as_deref()
        .map(Path::new)
        .and_then(measure_wallpaper_luma);
    save_theme_state(&new_state)?;
    reload_all_components(&new_state.mode);

    Ok(new_state)
}

pub fn generate_palette_preview(img_path: &Path, mode_arg: &str) -> Result<serde_json::Value, String> {
    let resolved_mode = match mode_arg {
        "dark" | "light" => mode_arg,
        _ => "dark",
    };
    let saved_style = load_theme_state()
        .map(|s| resolve_style_name(&s.style))
        .unwrap_or_else(|| "auto".to_string());
    let spec = style_spec(&saved_style).unwrap_or_else(default_style);
    let (mode, colors) = compute_wallpaper_palette(img_path, resolved_mode, spec, None)?;
    Ok(serde_json::json!({ "mode": mode, "colors": colors }))
}

#[derive(Debug, Clone, Serialize)]
pub struct StyleSample {
    pub name: String,
    pub primary: String,
    pub secondary: String,
    pub tertiary: String,
    pub surface_container: String,
}

pub fn style_samples() -> Result<Vec<StyleSample>, String> {
    let current = load_theme_state();
    let mode = current
        .as_ref()
        .map(|s| s.mode.clone())
        .filter(|m| m == "dark" || m == "light")
        .unwrap_or_else(|| {
            if read_color_scheme() == "light" {
                "light".to_string()
            } else {
                "dark".to_string()
            }
        });
    let wall_path = current
        .as_ref()
        .and_then(|s| s.wallpaper_path.as_deref())
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(crate::wallpaper::load_active_wallpaper)
        .ok_or_else(|| "No hay un fondo actual para calcular los estilos".to_string())?;

    let mut samples = Vec::with_capacity(STYLE_TABLE.len());
    for spec in STYLE_TABLE {
        let (_resolved_mode, colors) = compute_wallpaper_palette(&wall_path, &mode, spec, None)?;
        let color = |key: &str| colors.get(key).cloned().unwrap_or_default();
        samples.push(StyleSample {
            name: spec.name.to_string(),
            primary: color("primary"),
            secondary: color("secondary"),
            tertiary: color("tertiary"),
            surface_container: color("surface_container"),
        });
    }
    Ok(samples)
}

#[derive(Debug, Clone, Serialize)]
pub struct PaletteSample {
    pub id: String,
    pub name: String,
    pub modes: Vec<String>,
    pub primary: String,
    pub secondary: String,
    pub tertiary: String,
    pub surface_container: String,
}

pub fn palette_samples() -> Result<Vec<PaletteSample>, String> {
    let current = load_theme_state();
    let current_mode = current_effective_mode(current.as_ref());
    let mut samples = Vec::with_capacity(palettes::PALETTES.len());
    for palette in palettes::PALETTES {
        let mode = if palette.has_mode(current_mode) {
            current_mode
        } else {
            palette
                .files
                .first()
                .map(|f| f.mode)
                .ok_or_else(|| format!("La paleta '{}' no tiene modos", palette.id))?
        };
        let colors = palettes::load_colors(palette, mode)?;
        let color = |key: &str| colors.get(key).cloned().unwrap_or_default();
        samples.push(PaletteSample {
            id: palette.id.to_string(),
            name: palette.name.to_string(),
            modes: palette.modes().into_iter().map(|m| m.to_string()).collect(),
            primary: color("primary"),
            secondary: color("secondary"),
            tertiary: color("tertiary"),
            surface_container: color("surface_container"),
        });
    }
    Ok(samples)
}

pub fn set_theme_style(name: &str) -> Result<ThemeState, String> {
    let clean = name.trim().to_lowercase();
    let spec = style_spec(&clean).ok_or_else(|| {
        let names: Vec<&str> = STYLE_TABLE.iter().map(|s| s.name).collect();
        format!(
            "Estilo desconocido '{}'. Estilos disponibles: {}",
            name,
            names.join(", ")
        )
    })?;
    let _lock = acquire_theme_lock();
    let current = load_theme_state();
    let wall_path = current
        .as_ref()
        .and_then(|s| s.wallpaper_path.as_deref())
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(crate::wallpaper::load_active_wallpaper)
        .ok_or_else(|| "No hay un fondo actual para aplicar el estilo".to_string())?;
    apply_theme_from_wallpaper_inner(&wall_path, "smart", None, Some(spec.name), false)
}

pub fn set_theme_mode(mode: &str) -> Result<ThemeState, String> {
    let clean = mode.to_lowercase().trim().to_string();
    if clean != "dark" && clean != "light" && clean != "auto" {
        return Err(format!("Modo inválido '{}'. Debe ser 'dark', 'light' o 'auto'.", mode));
    }
    let _lock = acquire_theme_lock();

    let state = match load_theme_state() {
        Some(s) => s,
        None => ThemeState {
            version: 1,
            mode: if clean == "light" { "light".into() } else { "dark".into() },
            mode_override: clean.clone(),
            preset: "auto".into(),
            style: "auto".into(),
            wallpaper_path: None,
            wallpaper_luma: None,
            timestamp: "".into(),
            colors: HashMap::new(),
        },
    };

    let effective_mode = if clean == "auto" {
        state
            .wallpaper_path
            .as_deref()
            .map(Path::new)
            .map(auto_mode_for_wallpaper)
            .unwrap_or("dark")
    } else {
        clean.as_str()
    };

    let mut result = if state.preset != "auto" {
        apply_preset_with_mode(&state.preset, Some(effective_mode))?
    } else if let Some(wp) = &state.wallpaper_path {
        let p = PathBuf::from(wp);
        if p.is_file() {
            apply_theme_from_wallpaper_inner(&p, &clean, None, None, false)?
        } else {
            apply_preset_with_mode(effective_mode, Some(&clean))?
        }
    } else {
        apply_preset_with_mode(effective_mode, Some(&clean))?
    };

    result.mode_override = clean.clone();
    save_theme_state(&result)?;
    let _ = save_color_scheme(&clean);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read_configured_fonts_reads_state_home() {
        let tmp = tempfile::tempdir().unwrap();
        let state_home = tmp.path();
        std::fs::create_dir_all(state_home.join("twili")).unwrap();
        std::fs::write(
            state_home.join("twili/config.json"),
            r#"{"uiFontFamily":"Inter","monoFontFamily":"JetBrains Mono"}"#,
        )
        .unwrap();

        let (ui, mono) = read_configured_fonts(state_home);
        assert_eq!(ui, "Inter");
        assert_eq!(mono, "JetBrains Mono");
    }

    #[test]
    fn test_ensure_wcag_contrast_dark_mode() {
        let bg = "#211e24";
        let low_contrast_fg = "#4a454e";
        let adjusted = ensure_wcag_contrast(low_contrast_fg, bg, 4.5, true);
        let ratio = contrast_ratio(&adjusted, bg);
        assert!(
            ratio >= 4.5,
            "Adjusted contrast in dark mode must be >= 4.5:1, got {}",
            ratio
        );
    }

    #[test]
    fn test_ensure_wcag_contrast_light_mode() {
        let bg = "#f3ebf2";
        let low_contrast_fg = "#b0a8b4";
        let adjusted = ensure_wcag_contrast(low_contrast_fg, bg, 4.5, false);
        let ratio = contrast_ratio(&adjusted, bg);
        assert!(
            ratio >= 4.5,
            "Adjusted contrast in light mode must be >= 4.5:1, got {}",
            ratio
        );
    }

    #[test]
    fn test_ensure_wcag_contrast_preserves_compliant() {
        let bg = "#151218";
        let compliant_fg = "#f0dfd6";
        let result = ensure_wcag_contrast(compliant_fg, bg, 4.5, true);
        assert_eq!(result, compliant_fg);
    }

    #[test]
    fn test_ensure_wcag_contrast_falls_back_to_opposite_direction() {
        // White can only reach ~3.4:1 against this accent; it must darken instead.
        let bg = "#667aff";
        let adjusted = ensure_wcag_contrast("#f7f9ff", bg, 4.5, true);
        let ratio = contrast_ratio(&adjusted, bg);
        assert!(
            ratio >= 4.5,
            "Adjusted contrast must reach 4.5:1 when lightening cannot, got {} ({})",
            ratio,
            adjusted
        );
    }

    #[test]
    fn test_parse_matugen_palette_surface_hierarchy() {
        let mock_json = serde_json::json!({
            "colors": {
                "surface": { "color": "#151218" },
                "surface_container_low": { "color": "#1d1a20" },
                "surface_container": { "color": "#211e24" },
                "surface_container_high": { "color": "#2c292f" },
                "surface_container_highest": { "color": "#36333a" },
                "on_surface": { "color": "#e7e0e8" },
                "on_surface_variant": { "color": "#ccc4cf" },
                "primary": { "color": "#c8a8e0" },
                "outline": { "color": "#958e99" },
                "outline_variant": { "color": "#4a454e" }
            }
        });

        let (mode, colors) = parse_matugen_palette(&mock_json, "dark");
        assert_eq!(mode, "dark");
        assert_eq!(colors.get("surface").unwrap(), "#151218");
        assert_eq!(colors.get("surface_container_low").unwrap(), "#1d1a20");
        assert_eq!(colors.get("surface_container").unwrap(), "#211e24");
        assert_eq!(colors.get("surface_container_high").unwrap(), "#2c292f");
        assert_eq!(colors.get("surface_container_highest").unwrap(), "#36333a");

        let cr_on_surface = contrast_ratio(
            colors.get("on_surface").unwrap(),
            colors.get("surface_container_highest").unwrap()
        );
        let cr_on_surface_var = contrast_ratio(
            colors.get("on_surface_variant").unwrap(),
            colors.get("surface_container_highest").unwrap()
        );
        assert!(cr_on_surface >= 4.5, "on_surface contrast {} < 4.5", cr_on_surface);
        assert!(cr_on_surface_var >= 4.5, "on_surface_variant contrast {} < 4.5", cr_on_surface_var);
    }

    #[test]
    fn test_refine_accent_color_clamps_saturation_and_tone() {
        // Washed out accent (muddy gray) should be boosted to minimal aesthetic saturation
        let washed_out = "#808080";
        let refined_dark = refine_accent_color(washed_out, true);
        let (_, s_dark, l_dark) = rgb_to_hsl(
            hex_to_rgb(&refined_dark).0,
            hex_to_rgb(&refined_dark).1,
            hex_to_rgb(&refined_dark).2,
        );
        assert!(s_dark >= 0.30, "Dark mode accent saturation {} should be >= 0.30", s_dark);
        assert!((0.70..=0.85).contains(&l_dark), "Dark mode accent lightness {} should be in [0.70, 0.85]", l_dark);

        // Blinding neon accent should be clamped to avoid eye strain
        let neon = "#00ffff"; // 100% saturation
        let refined_neon = refine_accent_color(neon, true);
        let (_, s_neon, _) = rgb_to_hsl(
            hex_to_rgb(&refined_neon).0,
            hex_to_rgb(&refined_neon).1,
            hex_to_rgb(&refined_neon).2,
        );
        assert!(s_neon <= 0.73, "Neon accent saturation {} should be clamped <= 0.73", s_neon);
    }

    #[test]
    fn test_refine_surface_color_bounds_elevation() {
        // Washed out bright surface in dark mode should be clamped into deep range
        let washed_surface = "#4a4a55";
        let refined = refine_surface_color(washed_surface, true, 0.06, 0.12);
        let (_, s, l) = rgb_to_hsl(
            hex_to_rgb(&refined).0,
            hex_to_rgb(&refined).1,
            hex_to_rgb(&refined).2,
        );
        assert!(l <= 0.13, "Refined dark surface lightness {} should be <= 0.13", l);
        assert!(s <= 0.19, "Refined dark surface saturation {} should be <= 0.19", s);
    }

    #[test]
    fn test_ansi_and_gtk_wcag_contrast_both_modes() {
        let mock_matugen = serde_json::json!({
            "colors": {
                "primary": { "dark": { "color": "#b9bff4" }, "light": { "color": "#4f568c" } },
                "secondary": { "dark": { "color": "#c2c3df" }, "light": { "color": "#5b5d72" } },
                "surface": { "dark": { "color": "#131318" }, "light": { "color": "#fbf8ff" } },
                "surface_container": { "dark": { "color": "#1f1f25" }, "light": { "color": "#efedf4" } },
                "surface_container_high": { "dark": { "color": "#29292f" }, "light": { "color": "#e9e7ef" } },
                "surface_container_highest": { "dark": { "color": "#34343a" }, "light": { "color": "#e4e1e9" } },
                "on_surface": { "dark": { "color": "#e4e1e9" }, "light": { "color": "#1b1b21" } },
                "on_surface_variant": { "dark": { "color": "#c7c5d0" }, "light": { "color": "#46464f" } },
                "outline": { "dark": { "color": "#90909a" }, "light": { "color": "#777680" } },
                "error": { "dark": { "color": "#ffb4ab" }, "light": { "color": "#ba1a1a" } }
            }
        });

        for mode in ["dark", "light"] {
            let (_, colors) = parse_matugen_palette(&mock_matugen, mode);
            let bg = &colors["term_bg"];
            for idx in (1..=6).chain(9..=14) {
                let key = format!("term{}", idx);
                let cr = contrast_ratio(&colors[&key], bg);
                assert!(cr >= 4.5, "{} in {} mode has contrast {:.2} < 4.5", key, mode, cr);
            }
            assert!(contrast_ratio(&colors["term8"], bg) >= 3.0, "term8 in {} mode < 3.0", mode);
            assert!(contrast_ratio(&colors["term_fg"], bg) >= 7.0, "term_fg in {} mode < 7.0", mode);
            assert!(contrast_ratio(&colors["term_url"], bg) >= 4.5, "term_url in {} mode < 4.5", mode);
            assert!(contrast_ratio(&colors["term_cursor"], bg) >= 4.5, "term_cursor in {} mode < 4.5", mode);
            assert!(
                contrast_ratio(&colors["term_sel_fg"], &colors["term_sel_bg"]) >= 4.5,
                "selection_foreground in {} mode < 4.5",
                mode
            );
            assert!(
                contrast_ratio(&colors["on_surface"], &colors["surface"]) >= 4.5,
                "GTK window_fg_color in {} mode < 4.5",
                mode
            );
            assert!(
                contrast_ratio(&colors["on_primary"], &colors["primary"]) >= 4.5,
                "GTK accent_fg_color in {} mode < 4.5",
                mode
            );
            assert!(
                contrast_ratio(&colors["on_error"], &colors["error"]) >= 4.5,
                "GTK destructive_fg_color in {} mode < 4.5",
                mode
            );
        }
    }

    #[test]
    fn test_subtle_dither_preserves_dimensions_on_dark_image() {
        let mut img = image::RgbaImage::from_pixel(32, 24, image::Rgba([14, 16, 22, 255]));
        apply_subtle_dither(&mut img);
        assert_eq!(img.dimensions(), (32, 24));
        assert!(img.pixels().all(|p| p[3] == 255));
        assert!(img.pixels().any(|p| p[0] != 14 || p[1] != 16 || p[2] != 22));
    }

    #[test]
    fn test_atomic_write_and_color_scheme_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("twili_atomic_test_{}", std::process::id()));
        let target = tmp.join("state").join("color_scheme");
        atomic_write(&target, "light").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "light");
        atomic_write(&target, "dark").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "dark");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_user_template_override_precedence() {
        let tmp = tempfile::tempdir().unwrap();
        let user_dir = tmp.path().join("user");
        let sys_dir = tmp.path().join("sys");
        fs::create_dir_all(user_dir.join("kitty")).unwrap();
        fs::create_dir_all(sys_dir.join("kitty")).unwrap();

        fs::write(sys_dir.join("kitty/colors.conf.j2"), "sys").unwrap();
        assert_eq!(
            resolve_template_content(&user_dir, &sys_dir, "kitty/colors.conf.j2", Some("emb")).as_deref(),
            Some("sys")
        );

        fs::write(user_dir.join("kitty/colors.conf.j2"), "user_override").unwrap();
        assert_eq!(
            resolve_template_content(&user_dir, &sys_dir, "kitty/colors.conf.j2", Some("emb")).as_deref(),
            Some("user_override")
        );

        assert_eq!(
            resolve_template_content(&user_dir, &sys_dir, "extras/missing.conf", Some("emb")).as_deref(),
            Some("emb")
        );
    }
}
