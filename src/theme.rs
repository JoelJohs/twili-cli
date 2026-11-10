use minijinja::{context, Environment};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeState {
    pub version: u32,
    pub mode: String,
    pub mode_override: String,
    pub preset: String,
    pub wallpaper_path: Option<String>,
    pub timestamp: String,
    pub colors: HashMap<String, String>,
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

pub fn save_theme_state(state: &ThemeState) -> Result<(), String> {
    let dir = get_state_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = dir.join("current.json");
    let tmp = dir.join(format!("current.json.tmp.{}", std::process::id()));

    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
    Ok(())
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

pub fn contrast_ratio(hex1: &str, hex2: &str) -> f64 {
    let l1 = relative_luminance(hex1);
    let l2 = relative_luminance(hex2);
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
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
        while contrast_ratio(&term8, bg_hex) < 5.0 && curr_gray_l8 < 0.88 {
            curr_gray_l8 += 0.02;
            let (r, g, b) = hsl_to_rgb(gray_h, 0.25_f64.min(gray_s), curr_gray_l8);
            term8 = rgb_to_hex(r, g, b);
        }
        palette.insert("term8".into(), term8);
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
            while contrast_ratio(&c_hex, bg_hex) < min_cr && curr_l < 0.92 {
                curr_l += 0.02;
                let (r, g, b) = hsl_to_rgb(h, target_s, curr_l);
                c_hex = rgb_to_hex(r, g, b);
            }
            palette.insert(format!("term{}", idx), c_hex);

            let mut bright_l = 0.88_f64.min(curr_l + 0.10);
            let bright_s = 0.75_f64.min(target_s + 0.06);
            let (rb, gb, bb) = hsl_to_rgb(h, bright_s, bright_l);
            let mut b_hex = rgb_to_hex(rb, gb, bb);
            while contrast_ratio(&b_hex, bg_hex) < min_bright_cr && bright_l < 0.96 {
                bright_l += 0.02;
                let (rb, gb, bb) = hsl_to_rgb(h, bright_s, bright_l);
                b_hex = rgb_to_hex(rb, gb, bb);
            }
            palette.insert(format!("term{}", idx + 8), b_hex);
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
        while contrast_ratio(&term8, bg_hex) < 6.5 && curr_gray_l8 > 0.05 {
            curr_gray_l8 -= 0.02;
            let (r, g, b) = hsl_to_rgb(gray_h, 0.20_f64.min(gray_s), curr_gray_l8);
            term8 = rgb_to_hex(r, g, b);
        }
        palette.insert("term8".into(), term8);
        palette.insert("term15".into(), "#000000".into());

        for (idx, target_h) in canonical_hues {
            let h = harmonize_hue(target_h, h_prim, 0.15, 15.0);
            let mut curr_l = target_l;
            let (r, g, b) = hsl_to_rgb(h, target_s, curr_l);
            let mut c_hex = rgb_to_hex(r, g, b);
            while contrast_ratio(&c_hex, bg_hex) < min_cr && curr_l > 0.10 {
                curr_l -= 0.02;
                let (r, g, b) = hsl_to_rgb(h, target_s, curr_l);
                c_hex = rgb_to_hex(r, g, b);
            }
            palette.insert(format!("term{}", idx), c_hex);

            let mut bright_l = 0.20_f64.max(curr_l - 0.10);
            let bright_s = 0.95_f64.min(target_s + 0.12);
            let (rb, gb, bb) = hsl_to_rgb(h, bright_s, bright_l);
            let mut b_hex = rgb_to_hex(rb, gb, bb);
            while contrast_ratio(&b_hex, bg_hex) < min_bright_cr && bright_l > 0.18 {
                bright_l -= 0.01;
                let (rb, gb, bb) = hsl_to_rgb(h, bright_s, bright_l);
                b_hex = rgb_to_hex(rb, gb, bb);
            }
            palette.insert(format!("term{}", idx + 8), b_hex);
        }
    }

    palette
}

pub(crate) fn parse_matugen_palette(json_data: &serde_json::Value, req_mode: &str) -> (String, HashMap<String, String>) {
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
    colors.insert("primary".into(), get_color("primary", "#c8a8e0"));
    colors.insert("on_primary".into(), get_color("on_primary", if is_dark { "#3b255a" } else { "#1a1520" }));
    colors.insert("inverse_primary".into(), get_color("inverse_primary", "#9a7ab5"));
    colors.insert("secondary".into(), get_color("secondary", "#d4b0e8"));
    colors.insert("surface".into(), get_color("surface", if is_dark { "#151218" } else { "#faf1f9" }));
    colors.insert("surface_container".into(), get_color("surface_container", if is_dark { "#211e24" } else { "#f3ebf2" }));
    colors.insert("surface_container_high".into(), get_color("surface_container_high", if is_dark { "#2c292f" } else { "#ede3ec" }));
    colors.insert("on_surface".into(), get_color("on_surface", if is_dark { "#e7e0e8" } else { "#1d1b1e" }));
    colors.insert("on_surface_variant".into(), get_color("on_surface_variant", if is_dark { "#ccc4cf" } else { "#4b454d" }));
    colors.insert("background".into(), get_color("background", if is_dark { "#151218" } else { "#fff7fd" }));
    colors.insert("outline".into(), get_color("outline", if is_dark { "#958e99" } else { "#7c757e" }));
    colors.insert("outline_variant".into(), get_color("outline_variant", if is_dark { "#4a454e" } else { "#cdc4ce" }));
    colors.insert("error".into(), get_color("error", if is_dark { "#ffb4ab" } else { "#ba1a1a" }));
    colors.insert("success".into(), get_color("success", "#92e8ae"));
    colors.insert("warning".into(), get_color("warning", "#e8bd92"));
    colors.insert("scrim".into(), get_color("scrim", "#000000"));

    let ansi = synthesize_ansi_palette(
        &colors["primary"],
        is_dark,
        &colors["background"],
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
        m.insert("color3", "#ca8a04");
        m.insert("color4", "#2563eb");
        m.insert("color5", "#9333ea");
        m.insert("color6", "#0891b2");
        m.insert("color7", "#3f3f46");
        m.insert("color8", "#94a3b8");
        m.insert("color9", "#ef4444");
        m.insert("color10", "#22c55e");
        m.insert("color11", "#eab308");
        m.insert("color12", "#3b82f6");
        m.insert("color13", "#a855f7");
        m.insert("color14", "#06b6d4");
        m.insert("color15", "#000000");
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
    }
    m
}

fn find_templates_dir() -> PathBuf {
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        let cand = dir.join("templates");
        if cand.is_dir() {
            return cand;
        }
        let cand_legacy = dir.join("src").join("twili").join("theme").join("templates");
        if cand_legacy.is_dir() {
            return cand_legacy;
        }
        if !dir.pop() {
            break;
        }
    }
    PathBuf::from("/usr/share/twili/templates")
}

pub fn render_all_templates(state: &ThemeState) -> Result<(), String> {
    let config_home = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".config")
        });

    let templates_dir = find_templates_dir();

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
    let terminal_palette = get_standard_terminal_palette(terminal_mode);

    let targets: Vec<(&str, PathBuf, PathBuf)> = vec![
        ("hyprland_lua", templates_dir.join("hyprland").join("generated.lua.j2"), config_home.join("hypr").join("scheme").join("generated.lua")),
        ("hyprland_conf", templates_dir.join("hyprland").join("colors.conf.j2"), config_home.join("hypr").join("colors.conf")),
        ("kitty", templates_dir.join("kitty").join("colors.conf.j2"), config_home.join("kitty").join("colors.conf")),
        ("fish", templates_dir.join("fish").join("colors.fish.j2"), config_home.join("fish").join("colors.fish")),
        ("gtk3", templates_dir.join("gtk").join("colors.css.j2"), config_home.join("gtk-3.0").join("colors.css")),
        ("gtk4", templates_dir.join("gtk").join("colors.css.j2"), config_home.join("gtk-4.0").join("colors.css")),
        ("kvantum_conf", templates_dir.join("kvantum").join("Twili.kvconfig.j2"), config_home.join("Kvantum").join("Twili").join("Twili.kvconfig")),
        ("kvantum_svg", templates_dir.join("kvantum").join("Twili.svg.j2"), config_home.join("Kvantum").join("Twili").join("Twili.svg")),
    ];

    let env = Environment::new();
    for (name, tmpl_path, out_path) in targets {
        if !tmpl_path.is_file() {
            continue;
        }
        let template_content = fs::read_to_string(&tmpl_path)
            .map_err(|e| format!("Error leyendo {}: {}", tmpl_path.display(), e))?;

        let rendered = env.render_str(&template_content, context! {
            mode => state.mode,
            colors => colors_dict,
            terminal => terminal_palette,
        }).map_err(|e| format!("Error renderizando {}: {}", name, e))?;

        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&out_path, rendered)
            .map_err(|e| format!("Error escribiendo {}: {}", out_path.display(), e))?;
    }

    // Asegurar kvantum.kvconfig con theme=Twili
    let kvantum_general = config_home.join("Kvantum").join("kvantum.kvconfig");
    if let Some(p) = kvantum_general.parent() {
        let _ = fs::create_dir_all(p);
    }
    let _ = fs::write(kvantum_general, "[General]\ntheme=Twili\n");

    Ok(())
}

pub fn reload_all_components(mode: &str) {
    // 1. Hyprland
    let _ = Command::new("hyprctl").arg("reload").output();

    // 2. Kitty
    let config_home = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".config")
        });
    let kitty_conf = config_home.join("kitty").join("colors.conf");
    if kitty_conf.is_file() {
        let _ = Command::new("kitty")
            .args(["@", "set-colors", "--all", kitty_conf.to_str().unwrap()])
            .output();
    }

    // 3. GTK
    let gsettings_val = if mode == "dark" { "prefer-dark" } else { "prefer-light" };
    let _ = Command::new("gsettings")
        .args(["set", "org.gnome.desktop.interface", "color-scheme", gsettings_val])
        .output();

    // 4. Fish
    let fish_conf = config_home.join("fish").join("colors.fish");
    if fish_conf.is_file() {
        let _ = Command::new("fish")
            .args(["-c", &format!("source {}", fish_conf.display())])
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
            .args([
                "-y",
                "-ss", "00:00:01",
                "-i", wall_path.to_str().unwrap(),
                "-vframes", "1",
                "-update", "1",
                thumb_path.to_str().unwrap(),
            ])
            .output();
        if thumb_path.is_file() {
            return thumb_path;
        }
    }
    wall_path.to_path_buf()
}

pub fn apply_theme_from_wallpaper(
    wall_path: &Path,
    mode_arg: &str,
    scheme_type: Option<&str>,
) -> Result<ThemeState, String> {
    let current_state = load_theme_state();

    // Inhibit redundant background apply (e.g. from skwd generic postProcessing)
    if (mode_arg == "smart" || mode_arg == "auto") && scheme_type.is_none() {
        if let Some(ref state) = current_state {
            if let Some(ref wp) = state.wallpaper_path {
                if Path::new(wp) == wall_path {
                    eprintln!("Inhibiendo llamada redundante de post-procesado para '{}'", wall_path.display());
                    return Ok(state.clone());
                }
            }
        }
    }

    let mode_override = current_state
        .as_ref()
        .map(|s| s.mode_override.clone())
        .unwrap_or_else(|| "auto".into());

    let req_mode = if mode_arg == "dark" || mode_arg == "light" {
        mode_arg
    } else if mode_override == "dark" || mode_override == "light" {
        mode_override.as_str()
    } else {
        "dark"
    };

    let target_img = extract_thumbnail_if_animated(wall_path);
    let mut args = vec![
        "image",
        target_img.to_str().unwrap(),
        "-m",
        req_mode,
        "-j",
        "hex",
        "--source-color-index",
        "0",
    ];
    if let Some(st) = scheme_type {
        args.push("-t");
        args.push(st);
    }

    let output = Command::new("matugen")
        .args(&args)
        .output()
        .map_err(|e| format!("Fallo al ejecutar matugen: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("matugen error: {}", err));
    }

    let json_data: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Error decodificando json de matugen: {}", e))?;

    let (resolved_mode, colors) = parse_matugen_palette(&json_data, req_mode);

    let now_str = unsafe {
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
    };

    let new_mode_override = if mode_arg == "dark" || mode_arg == "light" {
        mode_arg.to_string()
    } else {
        mode_override
    };

    let new_state = ThemeState {
        version: 1,
        mode: resolved_mode,
        mode_override: new_mode_override,
        preset: "auto".into(),
        wallpaper_path: Some(wall_path.to_string_lossy().to_string()),
        timestamp: now_str,
        colors,
    };

    render_all_templates(&new_state)?;
    save_theme_state(&new_state)?;
    reload_all_components(&new_state.mode);

    Ok(new_state)
}

pub fn apply_preset(name: &str) -> Result<ThemeState, String> {
    let clean = name.to_lowercase().trim().to_string();
    if clean == "auto" {
        let state = load_theme_state();
        if let Some(s) = state {
            if let Some(wp) = s.wallpaper_path {
                let p = PathBuf::from(wp);
                if p.is_file() {
                    return apply_theme_from_wallpaper(&p, "smart", None);
                }
            }
        }
        return Err("No hay wallpaper previo para aplicar preset auto".into());
    }

    let (seed_color, mode, scheme_type) = match clean.as_str() {
        "dark" => ("#7b5ba6", "dark", "scheme-tonal-spot"),
        "light" => ("#6750a4", "light", "scheme-tonal-spot"),
        "pastel" => ("#c8a8e0", "dark", "scheme-fruit-salad"),
        "solid" => ("#7c4dff", "dark", "scheme-fidelity"),
        "cappuccino" => ("#c6a0f6", "dark", "scheme-expressive"),
        "mocha" => ("#89b4fa", "dark", "scheme-content"),
        "nord" => ("#88c0d0", "dark", "scheme-neutral"),
        "dracula" => ("#bd93f9", "dark", "scheme-vibrant"),
        "gruvbox" => ("#fabd2f", "dark", "scheme-tonal-spot"),
        _ => return Err(format!("Preset desconocido: '{}'", clean)),
    };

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

    let (resolved_mode, colors) = parse_matugen_palette(&json_data, mode);

    let current = load_theme_state();
    let wp = current.and_then(|s| s.wallpaper_path);

    let now_str = unsafe {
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
    };

    let new_state = ThemeState {
        version: 1,
        mode: resolved_mode,
        mode_override: "auto".into(),
        preset: clean,
        wallpaper_path: wp,
        timestamp: now_str,
        colors,
    };

    render_all_templates(&new_state)?;
    save_theme_state(&new_state)?;
    reload_all_components(&new_state.mode);

    Ok(new_state)
}

pub fn set_theme_mode(mode: &str) -> Result<ThemeState, String> {
    let clean = mode.to_lowercase().trim().to_string();
    if clean != "dark" && clean != "light" && clean != "auto" {
        return Err(format!("Modo inválido '{}'. Debe ser 'dark', 'light' o 'auto'.", mode));
    }

    let mut state = match load_theme_state() {
        Some(s) => s,
        None => ThemeState {
            version: 1,
            mode: if clean == "light" { "light".into() } else { "dark".into() },
            mode_override: clean.clone(),
            preset: "auto".into(),
            wallpaper_path: None,
            timestamp: "".into(),
            colors: HashMap::new(),
        },
    };

    state.mode_override = clean.clone();
    save_theme_state(&state)?;

    if state.preset != "auto" {
        return apply_preset(&state.preset);
    }

    if let Some(wp) = &state.wallpaper_path {
        let p = PathBuf::from(wp);
        if p.is_file() {
            return apply_theme_from_wallpaper(&p, &clean, None);
        }
    }

    Ok(state)
}
