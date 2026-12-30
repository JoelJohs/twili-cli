use minijinja::{context, Environment};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use twili::theme::{contrast_ratio, get_standard_terminal_palette, relative_luminance};

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn test_relative_luminance_extremes() {
    let black_lum = relative_luminance("#000000");
    let white_lum = relative_luminance("#ffffff");

    assert!((black_lum - 0.0).abs() < 1e-4, "Black luminance should be 0.0, got {}", black_lum);
    assert!((white_lum - 1.0).abs() < 1e-4, "White luminance should be 1.0, got {}", white_lum);
}

#[test]
fn test_contrast_ratio_wcag_properties() {
    let max_contrast = contrast_ratio("#000000", "#ffffff");
    assert!(
        (max_contrast - 21.0).abs() < 0.1,
        "Max contrast between black and white should be 21:1, got {}",
        max_contrast
    );

    let identity_white = contrast_ratio("#ffffff", "#ffffff");
    let identity_black = contrast_ratio("#000000", "#000000");
    assert!((identity_white - 1.0).abs() < 1e-4);
    assert!((identity_black - 1.0).abs() < 1e-4);

    // Commutativity
    let cr1 = contrast_ratio("#1e1e2e", "#89b4fa");
    let cr2 = contrast_ratio("#89b4fa", "#1e1e2e");
    assert!((cr1 - cr2).abs() < 1e-4, "Contrast ratio must be commutative");
}

#[test]
fn test_wcag_thresholds_for_standard_palettes() {
    // Dark mode terminal palette
    let dark_palette = get_standard_terminal_palette("dark");
    let dark_bg = dark_palette.get("background").expect("background required");
    let dark_fg = dark_palette.get("foreground").expect("foreground required");

    let dark_ratio = contrast_ratio(dark_bg, dark_fg);
    assert!(
        dark_ratio >= 4.5,
        "Dark mode terminal contrast ratio {} must meet WCAG AA normal text threshold (>= 4.5)",
        dark_ratio
    );

    // Light mode terminal palette
    let light_palette = get_standard_terminal_palette("light");
    let light_bg = light_palette.get("background").expect("background required");
    let light_fg = light_palette.get("foreground").expect("foreground required");

    let light_ratio = contrast_ratio(light_bg, light_fg);
    assert!(
        light_ratio >= 4.5,
        "Light mode terminal contrast ratio {} must meet WCAG AA normal text threshold (>= 4.5)",
        light_ratio
    );

    for (mode, pal) in [("dark", &dark_palette), ("light", &light_palette)] {
        let bg = pal.get("background").unwrap();
        for idx in 1..=6 {
            let k = format!("color{}", idx);
            let cr = contrast_ratio(pal.get(k.as_str()).unwrap(), bg);
            assert!(cr >= 3.0, "Standard {} {} contrast {:.2} < 3.0", mode, k, cr);
        }
        let c8 = contrast_ratio(pal.get("color8").unwrap(), bg);
        assert!(c8 >= 3.0, "Standard {} color8 contrast {:.2} < 3.0", mode, c8);
        let sel = contrast_ratio(
            pal.get("selection_foreground").unwrap(),
            pal.get("selection_background").unwrap(),
        );
        assert!(sel >= 4.5, "Standard {} selection contrast {:.2} < 4.5", mode, sel);
    }
}

#[test]
fn test_minijinja_template_rendering_all_targets() {
    let templates_dir = Path::new("templates");
    assert!(templates_dir.is_dir(), "templates directory must exist");

    let template_files = [
        "cava/config.j2",
        "fastfetch/config.jsonc.j2",
        "fish/colors.fish.j2",
        "gtk/colors.css.j2",
        "hyprland/colors.conf.j2",
        "hyprland/generated.lua.j2",
        "kitty/colors.conf.j2",
        "kvantum/Twili.kvconfig.j2",
        "kvantum/Twili.svg.j2",
        "sddm/theme.conf.j2",
    ];

    let mut colors_dict: HashMap<&str, &str> = HashMap::new();
    colors_dict.insert("background", "#1e1e2e");
    colors_dict.insert("surface", "#181825");
    colors_dict.insert("surface_container_lowest", "#11111b");
    colors_dict.insert("surface_container_low", "#1e1e2e");
    colors_dict.insert("surface_container", "#313244");
    colors_dict.insert("surface_container_high", "#45475a");
    colors_dict.insert("on_surface", "#cdd6f4");
    colors_dict.insert("on_surface_variant", "#a6adc8");
    colors_dict.insert("primary", "#89b4fa");
    colors_dict.insert("on_primary", "#11111b");
    colors_dict.insert("inverse_primary", "#1e66f5");
    colors_dict.insert("secondary", "#f5c2e7");
    colors_dict.insert("outline", "#585b70");
    colors_dict.insert("outline_variant", "#45475a");
    colors_dict.insert("error", "#f38ba8");
    colors_dict.insert("on_error", "#11111b");
    colors_dict.insert("success", "#a6e3a1");
    colors_dict.insert("warning", "#f9e2af");
    colors_dict.insert("scrim", "#000000");

    for i in 0..16 {
        colors_dict.insert(
            Box::leak(format!("term{}", i).into_boxed_str()),
            "#89b4fa",
        );
    }

    let terminal_palette = get_standard_terminal_palette("dark");
    let env = Environment::new();

    for tmpl_rel in template_files {
        let tmpl_path = templates_dir.join(tmpl_rel);
        assert!(tmpl_path.is_file(), "Template file missing: {}", tmpl_path.display());

        let raw = fs::read_to_string(&tmpl_path)
            .unwrap_or_else(|e| panic!("Error reading {}: {}", tmpl_path.display(), e));

        let rendered = env
            .render_str(
                &raw,
                context! {
                    mode => "dark",
                    colors => colors_dict,
                    terminal => terminal_palette,
                },
            )
            .unwrap_or_else(|e| panic!("Error rendering {}: {}", tmpl_rel, e));

        assert!(!rendered.is_empty(), "Rendered output of {} must not be empty", tmpl_rel);
        assert!(
            !rendered.contains("{{") && !rendered.contains("}}"),
            "Rendered output of {} contains unrendered Jinja tags:\n{}",
            tmpl_rel,
            rendered
        );

        if tmpl_rel == "hyprland/colors.conf.j2" {
            for alias in [
                "$text_primary",
                "$text_secondary",
                "$text_muted",
                "$accent",
                "$surface_bg",
                "$surface_border",
                "$error_color",
                "$lock_wallpaper = screenshot",
            ] {
                assert!(
                    rendered.contains(alias),
                    "colors.conf.j2 must export Hyprlock variable '{}'",
                    alias
                );
            }
        }
    }
}

fn parse_fastfetch_jsonc(content: &str) -> serde_json::Value {
    let stripped: String = content
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    serde_json::from_str(&stripped).expect("fastfetch config debe ser JSON válido")
}

#[test]
fn test_fastfetch_and_cava_created_when_missing() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (config_home, _state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let state = state_from_palette("caelestia-default", "dark");
    let fastfetch_path = config_home.join("fastfetch/config.jsonc");
    let cava_path = config_home.join("cava/config");
    assert!(!fastfetch_path.exists());
    assert!(!cava_path.exists());

    twili::theme::render_all_templates(&state).expect("render_all_templates");

    assert!(fastfetch_path.is_file(), "fastfetch config debe crearse si no existe");
    assert!(cava_path.is_file(), "cava config debe crearse si no existe");
    assert!(!config_home.join("fastfetch/config.jsonc.twili-bak").exists());
    assert!(!config_home.join("cava/config.twili-bak").exists());

    let fastfetch_raw = fs::read_to_string(&fastfetch_path).expect("read fastfetch config");
    assert!(fastfetch_raw.contains("Twili"));
    let fastfetch = parse_fastfetch_jsonc(&fastfetch_raw);
    assert_eq!(fastfetch["logo"]["type"], "small");
    assert_eq!(fastfetch["logo"]["source"], "arch");
    assert_eq!(fastfetch["logo"]["color"]["1"], state.colors["primary"]);
    assert_eq!(fastfetch["logo"]["color"]["2"], state.colors["primary"]);
    assert_eq!(fastfetch["display"]["color"]["keys"], state.colors["primary"]);
    let modules = fastfetch["modules"].as_array().expect("modules array");
    let modules: Vec<&str> = modules.iter().map(|m| m["type"].as_str().expect("module type")).collect();
    assert_eq!(
        modules,
        vec!["os", "kernel", "wm", "shell", "packages", "memory", "uptime", "colors"]
    );
    for forbidden in ["localip", "publicip", "wifi", "host", "bios", "board", "title"] {
        assert!(!modules.contains(&forbidden), "módulo no permitido: {forbidden}");
    }

    let cava = fs::read_to_string(&cava_path).expect("read cava config");
    assert!(cava.contains("Twili"));
    assert!(cava.contains("gradient = 1"), "cava:\n{cava}");
    assert!(cava.contains(&format!("gradient_color_1 = '{}'", state.colors["primary"])));
    assert!(cava.contains(&format!("gradient_color_2 = '{}'", state.colors["tertiary"])));
}

#[test]
fn test_cava_uses_secondary_when_tertiary_missing() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (config_home, _state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let mut state = state_from_palette("caelestia-default", "dark");
    state.colors.remove("tertiary");

    twili::theme::render_all_templates(&state).expect("render_all_templates");

    let cava = fs::read_to_string(config_home.join("cava/config")).expect("read cava config");
    assert!(cava.contains("gradient = 1"), "cava:\n{cava}");
    assert!(cava.contains(&format!("gradient_color_1 = '{}'", state.colors["primary"])));
    assert!(cava.contains(&format!("gradient_color_2 = '{}'", state.colors["secondary"])));
    assert!(!cava.contains("tertiary"));
}

#[test]
fn test_fastfetch_and_cava_foreign_files_backup_and_apply_twice() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (config_home, _state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let fastfetch_path = config_home.join("fastfetch/config.jsonc");
    let cava_path = config_home.join("cava/config");
    fs::create_dir_all(fastfetch_path.parent().unwrap()).expect("create fastfetch dir");
    fs::create_dir_all(cava_path.parent().unwrap()).expect("create cava dir");
    let fastfetch_original = "{\"modules\":[\"localip\",\"publicip\"]}\n";
    let cava_original = "[color]\ngradient = 0\ngradient_color_1 = '#111111'\ngradient_color_2 = '#222222'\n";
    fs::write(&fastfetch_path, fastfetch_original).expect("write foreign fastfetch config");
    fs::write(&cava_path, cava_original).expect("write foreign cava config");
    let shader_path = config_home.join("cava/shaders/custom.frag");
    let theme_path = config_home.join("cava/themes/custom");
    fs::create_dir_all(shader_path.parent().unwrap()).expect("create shaders dir");
    fs::create_dir_all(theme_path.parent().unwrap()).expect("create themes dir");
    fs::write(&shader_path, "shader ajeno\n").expect("write shader");
    fs::write(&theme_path, "theme ajeno\n").expect("write theme");

    let dark = state_from_palette("caelestia-default", "dark");
    twili::theme::render_all_templates(&dark).expect("render dark");

    assert_eq!(
        fs::read_to_string(config_home.join("fastfetch/config.jsonc.twili-bak")).expect("fastfetch backup"),
        fastfetch_original
    );
    assert_eq!(
        fs::read_to_string(config_home.join("cava/config.twili-bak")).expect("cava backup"),
        cava_original
    );
    let fastfetch_first = fs::read_to_string(&fastfetch_path).expect("read fastfetch dark");
    let cava_first = fs::read_to_string(&cava_path).expect("read cava dark");
    assert!(fastfetch_first.contains("Twili"));
    assert!(cava_first.contains("Twili"));
    assert!(!fastfetch_first.contains("localip"));
    assert!(cava_first.contains(&format!("gradient_color_1 = '{}'", dark.colors["primary"])));
    assert!(cava_first.contains(&format!("gradient_color_2 = '{}'", dark.colors["tertiary"])));
    parse_fastfetch_jsonc(&fastfetch_first);

    let light = state_from_palette("caelestia-default", "light");
    twili::theme::render_all_templates(&light).expect("render light");
    let fastfetch_second = fs::read_to_string(&fastfetch_path).expect("read fastfetch light");
    let cava_second = fs::read_to_string(&cava_path).expect("read cava light");
    assert_ne!(fastfetch_first, fastfetch_second);
    assert_ne!(cava_first, cava_second);
    assert!(fastfetch_second.contains(&format!("\"{}\"", light.colors["primary"])));
    parse_fastfetch_jsonc(&fastfetch_second);
    assert!(cava_second.contains(&format!("gradient_color_1 = '{}'", light.colors["primary"])));
    assert!(cava_second.contains(&format!("gradient_color_2 = '{}'", light.colors["tertiary"])));
    assert_eq!(
        fs::read_to_string(config_home.join("fastfetch/config.jsonc.twili-bak")).expect("fastfetch backup"),
        fastfetch_original,
        "el segundo render no debe sobrescribir el respaldo original"
    );
    assert_eq!(
        fs::read_to_string(config_home.join("cava/config.twili-bak")).expect("cava backup"),
        cava_original,
        "el segundo render no debe sobrescribir el respaldo original"
    );
    assert_eq!(fs::read_to_string(&shader_path).expect("read shader"), "shader ajeno\n");
    assert_eq!(fs::read_to_string(&theme_path).expect("read theme"), "theme ajeno\n");
}

#[test]
fn test_sddm_layout_preset_and_blurred_lock_wallpaper() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmpl = std::fs::read_to_string("templates/sddm/theme.conf.j2").expect("read sddm template");
    let env = minijinja::Environment::new();
    let mut colors: HashMap<&str, &str> = HashMap::new();
    for k in [
        "background",
        "surface_container",
        "surface_container_high",
        "on_surface",
        "primary",
        "on_surface_variant",
        "outline_variant",
        "error",
    ] {
        colors.insert(k, "#1e1e2e");
    }
    let rendered = env
        .render_str(
            &tmpl,
            minijinja::context! {
                colors => colors,
                lock_preset => "side-card",
                ui_font => "Inter",
                mono_font => "JetBrains Mono",
            },
        )
        .expect("render sddm template");
    assert!(rendered.contains("LayoutPreset=side-card"));
    assert!(rendered.contains("FontFamily=Inter"));
    assert!(rendered.contains("Background=background.png"));

    let tmp = tempfile::tempdir().expect("tempdir");
    let temp_cache = tempfile::tempdir().expect("tempdir for cache");
    std::env::set_var("XDG_CACHE_HOME", temp_cache.path());
    let src_img = tmp.path().join("wall.png");
    let mut img = image::RgbaImage::new(64, 64);
    for p in img.pixels_mut() {
        *p = image::Rgba([40, 120, 200, 255]);
    }
    img.save(&src_img).expect("save sample png");
    let blurred_path = twili::theme::generate_blurred_lock_wallpaper(src_img.to_str().unwrap());
    assert!(Path::new(&blurred_path).is_file(), "blurred lock wallpaper must exist");
}

fn ffmpeg_available() -> bool {
    std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn parse_theme_conf(content: &str) -> HashMap<String, String> {
    content
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            Some((key.trim().to_string(), value.trim().to_string()))
        })
        .collect()
}

fn assert_sddm_conf_has_no_absolute_paths(content: &str, case: &str) {
    for line in content.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        assert!(
            !value.starts_with('/'),
            "caso {case}: {key} contiene ruta absoluta: {value}"
        );
        assert!(
            !value.contains("://"),
            "caso {case}: {key} contiene ruta/URL absoluta: {value}"
        );
    }
}

fn setup_isolated_theme_env(
    tmp: &Path,
) -> (
    std::path::PathBuf,
    std::path::PathBuf,
    std::path::PathBuf,
) {
    let home = tmp.join("home");
    let config = tmp.join("config");
    let state = tmp.join("state");
    let cache = tmp.join("cache");
    let runtime = tmp.join("runtime");
    fs::create_dir_all(&home).expect("create home");
    fs::create_dir_all(&runtime).expect("create runtime");
    fs::create_dir_all(state.join("twili/repos/twili-cli")).expect("create state repos");
    let templates = Path::new("templates").canonicalize().expect("templates dir");
    std::os::unix::fs::symlink(&templates, state.join("twili/repos/twili-cli/templates"))
        .expect("symlink templates");
    std::env::set_var("HOME", &home);
    std::env::set_var("XDG_CONFIG_HOME", &config);
    std::env::set_var("XDG_STATE_HOME", &state);
    std::env::set_var("XDG_CACHE_HOME", &cache);
    std::env::set_var("XDG_RUNTIME_DIR", &runtime);
    (config, state, cache)
}

fn sample_theme_colors() -> HashMap<String, String> {
    let mut colors: HashMap<String, String> = get_standard_terminal_palette("dark")
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    for k in [
        "background",
        "surface",
        "surface_container_lowest",
        "surface_container_low",
        "surface_container",
        "surface_container_high",
        "surface_container_highest",
        "on_surface",
        "on_surface_variant",
        "primary",
        "on_primary",
        "primary_container",
        "on_primary_container",
        "inverse_primary",
        "secondary",
        "outline",
        "outline_variant",
        "error",
        "on_error",
        "success",
        "warning",
        "scrim",
    ] {
        colors.entry(k.to_string()).or_insert_with(|| "#1e1e2e".to_string());
    }
    colors
}

fn save_solid_webp(path: &Path, rgb: [u8; 3]) {
    image::RgbaImage::from_pixel(128, 128, image::Rgba([rgb[0], rgb[1], rgb[2], 255]))
        .save(path)
        .expect("save solid webp");
}

fn assert_dominant_channel(path: &Path, channel: usize) {
    let img = image::open(path)
        .unwrap_or_else(|e| panic!("open {}: {}", path.display(), e))
        .to_rgba8();
    let p = img.get_pixel(img.width() / 2, img.height() / 2);
    assert!(
        p[channel] > p[(channel + 1) % 3] + 80 && p[channel] > p[(channel + 2) % 3] + 80,
        "{} must be dominated by channel {}, got {:?}",
        path.display(),
        channel,
        p
    );
}

#[test]
fn test_resolve_lock_wallpaper_uses_distinct_outputs_per_source() {
    if !ffmpeg_available() {
        eprintln!("ffmpeg no disponible, omitiendo test de resolve_lock_wallpaper");
        return;
    }
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let cache = tmp.path().join("cache");
    std::env::set_var("XDG_CACHE_HOME", &cache);

    let red_src = tmp.path().join("red.webp");
    let blue_src = tmp.path().join("blue.webp");
    save_solid_webp(&red_src, [230, 30, 30]);
    save_solid_webp(&blue_src, [30, 30, 230]);

    let desktop = twili::theme::resolve_lock_wallpaper(&red_src, "lock_wallpaper.png");
    let sddm = twili::theme::resolve_lock_wallpaper(&blue_src, "sddm_wallpaper.png");

    let desktop_path = std::path::PathBuf::from(&desktop);
    let sddm_path = std::path::PathBuf::from(&sddm);
    assert_ne!(desktop_path, sddm_path);
    assert_eq!(desktop_path, cache.join("twili/lock_wallpaper.png"));
    assert_eq!(sddm_path, cache.join("twili/sddm_wallpaper.png"));
    assert_dominant_channel(&desktop_path, 0);
    assert_dominant_channel(&sddm_path, 2);
}

#[test]
fn test_render_all_templates_keeps_desktop_and_sddm_lock_wallpapers_distinct() {
    if !ffmpeg_available() {
        eprintln!("ffmpeg no disponible, omitiendo test de render_all_templates");
        return;
    }
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (config_home, state_home, cache_home) = setup_isolated_theme_env(tmp.path());

    let red_src = tmp.path().join("red.webp");
    let blue_src = tmp.path().join("blue.webp");
    save_solid_webp(&red_src, [230, 30, 30]);
    save_solid_webp(&blue_src, [30, 30, 230]);
    fs::write(
        state_home.join("twili/sddm_wallpaper_path"),
        blue_src.to_string_lossy().as_bytes(),
    )
    .expect("write sddm wallpaper path");

    let state = twili::theme::ThemeState {
        version: 1,
        mode: "dark".into(),
        mode_override: "dark".into(),
        preset: "auto".into(),
        style: "auto".into(),
        wallpaper_path: Some(red_src.to_string_lossy().to_string()),
        wallpaper_luma: None,
        timestamp: "2026-01-01T00:00:00Z".into(),
        colors: sample_theme_colors(),
    };
    twili::theme::render_all_templates(&state).expect("render_all_templates");

    let desktop_raw = cache_home.join("twili/lock_wallpaper.png");
    let sddm_raw = cache_home.join("twili/sddm_wallpaper.png");
    let desktop_blur = cache_home.join("twili/lock_wallpaper_blurred.png");
    let sddm_blur = cache_home.join("twili/sddm_wallpaper_blurred.png");
    assert_ne!(desktop_raw, sddm_raw);
    assert_dominant_channel(&desktop_raw, 0);
    assert_dominant_channel(&sddm_raw, 2);
    assert_dominant_channel(&desktop_blur, 0);
    assert_dominant_channel(&sddm_blur, 2);

    let sddm_conf = fs::read_to_string(state_home.join("twili/sddm_theme.conf"))
        .expect("read sddm_theme.conf");
    let sddm_values = parse_theme_conf(&sddm_conf);
    assert_eq!(
        sddm_values.get("Background").map(String::as_str),
        Some("background.png")
    );
    assert_eq!(
        sddm_values.get("BlurredBackground").map(String::as_str),
        Some("background_blurred.png")
    );
    assert_sddm_conf_has_no_absolute_paths(&sddm_conf, "fondo sddm distinto");
    let colors_conf = fs::read_to_string(config_home.join("hypr/colors.conf"))
        .expect("read hypr colors.conf");
    assert!(colors_conf.contains("lock_wallpaper_blurred.png"));
    assert!(!colors_conf.contains("sddm_wallpaper"));
}

#[test]
fn test_render_all_templates_copies_desktop_lock_wallpapers_when_sddm_source_matches() {
    if !ffmpeg_available() {
        eprintln!("ffmpeg no disponible, omitiendo test de render_all_templates");
        return;
    }
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, state_home, cache_home) = setup_isolated_theme_env(tmp.path());

    let red_src = tmp.path().join("red.webp");
    save_solid_webp(&red_src, [230, 30, 30]);
    fs::write(
        state_home.join("twili/sddm_wallpaper_path"),
        red_src.to_string_lossy().as_bytes(),
    )
    .expect("write sddm wallpaper path");

    let state = twili::theme::ThemeState {
        version: 1,
        mode: "dark".into(),
        mode_override: "dark".into(),
        preset: "auto".into(),
        style: "auto".into(),
        wallpaper_path: Some(red_src.to_string_lossy().to_string()),
        wallpaper_luma: None,
        timestamp: "2026-01-01T00:00:00Z".into(),
        colors: sample_theme_colors(),
    };
    twili::theme::render_all_templates(&state).expect("render_all_templates");

    let desktop_raw = cache_home.join("twili/lock_wallpaper.png");
    let desktop_blur = cache_home.join("twili/lock_wallpaper_blurred.png");
    let sddm_raw = cache_home.join("twili/sddm_wallpaper.png");
    let sddm_blur = cache_home.join("twili/sddm_wallpaper_blurred.png");
    assert_dominant_channel(&desktop_raw, 0);
    assert!(sddm_raw.is_file(), "sddm_wallpaper.png debe quedar al día");
    assert!(sddm_blur.is_file(), "sddm_wallpaper_blurred.png debe quedar al día");
    assert_dominant_channel(&sddm_raw, 0);
    assert_dominant_channel(&sddm_blur, 0);
    assert_eq!(
        fs::read(&sddm_raw).expect("read sddm raw"),
        fs::read(&desktop_raw).expect("read desktop raw"),
        "el fondo nítido de SDDM debe copiar el del bloqueo"
    );
    assert_eq!(
        fs::read(&sddm_blur).expect("read sddm blur"),
        fs::read(&desktop_blur).expect("read desktop blur"),
        "el fondo desenfocado de SDDM debe copiar el del bloqueo"
    );

    let sddm_conf = fs::read_to_string(state_home.join("twili/sddm_theme.conf"))
        .expect("read sddm_theme.conf");
    let sddm_values = parse_theme_conf(&sddm_conf);
    assert_eq!(
        sddm_values.get("Background").map(String::as_str),
        Some("background.png")
    );
    assert_eq!(
        sddm_values.get("BlurredBackground").map(String::as_str),
        Some("background_blurred.png")
    );
    assert_sddm_conf_has_no_absolute_paths(&sddm_conf, "fondo sddm reutilizado");
    assert!(!sddm_conf.contains("sddm_wallpaper"));
}

#[test]
fn test_render_all_templates_updates_sddm_wallpapers_when_switching_from_own_to_shared_background() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, state_home, cache_home) = setup_isolated_theme_env(tmp.path());

    let red_src = tmp.path().join("red.png");
    let blue_src = tmp.path().join("blue.png");
    save_solid_png(&red_src, [230, 30, 30]);
    save_solid_png(&blue_src, [30, 30, 230]);
    let sddm_path_file = state_home.join("twili/sddm_wallpaper_path");
    fs::write(&sddm_path_file, blue_src.to_string_lossy().as_bytes())
        .expect("write own sddm wallpaper path");

    let state = twili::theme::ThemeState {
        version: 1,
        mode: "dark".into(),
        mode_override: "dark".into(),
        preset: "auto".into(),
        style: "auto".into(),
        wallpaper_path: Some(red_src.to_string_lossy().to_string()),
        wallpaper_luma: None,
        timestamp: "2026-01-01T00:00:00Z".into(),
        colors: sample_theme_colors(),
    };
    twili::theme::render_all_templates(&state).expect("render own sddm background");

    let sddm_raw = cache_home.join("twili/sddm_wallpaper.png");
    let sddm_blur = cache_home.join("twili/sddm_wallpaper_blurred.png");
    assert_dominant_channel(&sddm_raw, 2);
    assert_dominant_channel(&sddm_blur, 2);
    let raw_before = fs::read(&sddm_raw).expect("read own raw");
    let blur_before = fs::read(&sddm_blur).expect("read own blur");

    fs::write(&sddm_path_file, red_src.to_string_lossy().as_bytes())
        .expect("write shared sddm wallpaper path");
    twili::theme::render_all_templates(&state).expect("render shared sddm background");

    assert_dominant_channel(&sddm_raw, 0);
    assert_dominant_channel(&sddm_blur, 0);
    assert_ne!(
        fs::read(&sddm_raw).expect("read shared raw"),
        raw_before,
        "sddm_wallpaper.png debe cambiar al pasar a fondo compartido"
    );
    assert_ne!(
        fs::read(&sddm_blur).expect("read shared blur"),
        blur_before,
        "sddm_wallpaper_blurred.png debe cambiar al pasar a fondo compartido"
    );
    assert_eq!(
        fs::read(&sddm_raw).expect("read shared raw"),
        fs::read(&red_src).expect("read shared desktop source"),
        "el archivo nítido compartido debe copiarse del bloqueo"
    );
    assert_eq!(
        fs::read(&sddm_blur).expect("read shared blur"),
        fs::read(cache_home.join("twili/lock_wallpaper_blurred.png"))
            .expect("read shared lock blur"),
        "el archivo desenfocado compartido debe copiarse del bloqueo"
    );
}

#[test]
fn test_sddm_theme_conf_uses_theme_filenames_for_video_static_and_no_background() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    for case in ["video", "static", "none"] {
        let tmp = tempfile::tempdir().expect("tempdir");
        let (_config_home, state_home, _cache_home) = setup_isolated_theme_env(tmp.path());

        let wallpaper = match case {
            "video" => {
                let path = tmp.path().join("clip.mp4");
                fs::write(&path, b"fake video").expect("write video fixture");
                Some(path)
            }
            "static" => {
                let path = tmp.path().join("still.png");
                save_solid_png(&path, [30, 30, 230]);
                Some(path)
            }
            _ => None,
        };
        let state = twili::theme::ThemeState {
            version: 1,
            mode: "dark".into(),
            mode_override: "dark".into(),
            preset: "auto".into(),
            style: "auto".into(),
            wallpaper_path: wallpaper.map(|p| p.to_string_lossy().into_owned()),
            wallpaper_luma: None,
            timestamp: "2026-01-01T00:00:00Z".into(),
            colors: sample_theme_colors(),
        };

        twili::theme::render_all_templates(&state).expect("render_all_templates");
        let sddm_conf = fs::read_to_string(state_home.join("twili/sddm_theme.conf"))
            .expect("read sddm_theme.conf");
        assert_sddm_conf_has_no_absolute_paths(&sddm_conf, case);

        let values = parse_theme_conf(&sddm_conf);
        assert_eq!(
            values.get("BlurredBackground").map(String::as_str),
            Some("background_blurred.png"),
            "caso {case}: el fondo desenfocado debe ser un archivo del tema"
        );
        let expected_background = if case == "video" {
            "background.mp4"
        } else {
            "background.png"
        };
        assert_eq!(
            values.get("Background").map(String::as_str),
            Some(expected_background),
            "caso {case}: el fondo nítido debe ser un archivo del tema"
        );
    }
}


fn parse_kde_sections(content: &str) -> HashMap<String, HashMap<String, String>> {
    let mut out: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut current: Option<String> = None;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let name = trimmed[1..trimmed.len() - 1].to_string();
            out.entry(name.clone()).or_default();
            current = Some(name);
        } else if let Some(name) = &current {
            if let Some((key, value)) = trimmed.split_once('=') {
                out.get_mut(name)
                    .expect("section inserted")
                    .insert(key.trim().to_string(), value.trim().to_string());
            }
        }
    }
    out
}

fn kde_header_count(content: &str, name: &str) -> usize {
    let header = format!("[{}]", name);
    content.lines().filter(|line| line.trim() == header).count()
}

fn state_from_palette(id: &str, mode: &str) -> twili::theme::ThemeState {
    let palette = twili::palettes::find(id).expect("palette exists");
    let colors = twili::palettes::load_colors(palette, mode).expect("palette colors");
    twili::theme::ThemeState {
        version: 1,
        mode: mode.into(),
        mode_override: mode.into(),
        preset: palette.id.into(),
        style: "auto".into(),
        wallpaper_path: None,
        wallpaper_luma: None,
        timestamp: "2026-01-01T00:00:00Z".into(),
        colors,
    }
}

#[test]
fn test_kdeglobals_created_when_missing() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (config_home, _state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let state = state_from_palette("caelestia-default", "dark");
    let path = config_home.join("kdeglobals");
    assert!(!path.exists());

    twili::theme::render_all_templates(&state).expect("render_all_templates");

    assert!(path.is_file(), "kdeglobals debe crearse si no existe");
    assert!(!config_home.join("kdeglobals.twili-bak").exists());
    let content = fs::read_to_string(&path).expect("read kdeglobals");
    for name in [
        "Colors:Window",
        "Colors:View",
        "Colors:Button",
        "Colors:Selection",
        "Colors:Tooltip",
        "Colors:Header",
        "Colors:Complementary",
    ] {
        assert_eq!(kde_header_count(&content, name), 1, "falta o duplica {name}");
        let sections = parse_kde_sections(&content);
        let body = sections.get(name).unwrap_or_else(|| panic!("sección {name}"));
        assert!(body.contains_key("BackgroundNormal"), "{name} sin BackgroundNormal");
        assert!(body.contains_key("ForegroundNormal"), "{name} sin ForegroundNormal");
    }
    let sections = parse_kde_sections(&content);
    let window = sections.get("Colors:Window").expect("Window");
    assert_eq!(window["BackgroundNormal"], state.colors["background"]);
    assert_eq!(window["ForegroundNormal"], state.colors["on_surface"]);
}

#[test]
fn test_kdeglobals_preserves_other_sections_and_backs_up_once() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (config_home, _state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let path = config_home.join("kdeglobals");
    fs::create_dir_all(&config_home).expect("create config dir");
    let original = "[General]\nColorScheme=Old\n\n[Colors:Window]\nBackgroundNormal=#ff00ff\nForegroundNormal=#000000\n\n[KFileDialog Settings]\nAllow Expansion=false\nSpeedbar Width=174\n\n[Colors:Header][Inactive]\nBackgroundNormal=#123456\n";
    let kept = "[General]\nColorScheme=Old\n\n[KFileDialog Settings]\nAllow Expansion=false\nSpeedbar Width=174\n\n[Colors:Header][Inactive]\nBackgroundNormal=#123456\n";
    fs::write(&path, original).expect("write original kdeglobals");
    let state = state_from_palette("caelestia-default", "dark");

    twili::theme::render_all_templates(&state).expect("render_all_templates");

    let rendered = fs::read_to_string(&path).expect("read kdeglobals");
    assert!(rendered.starts_with(kept), "secciones ajenas alteradas:\n{rendered}");
    assert!(!rendered.contains("#ff00ff"), "la sección vieja debe sustituirse");
    assert!(rendered[kept.len()..].starts_with("[Colors:"), "se esperaban secciones al final");
    assert_eq!(kde_header_count(&rendered, "Colors:Window"), 1);
    assert_eq!(
        fs::read_to_string(config_home.join("kdeglobals.twili-bak")).expect("backup"),
        original
    );
}

#[test]
fn test_kdeglobals_apply_twice_does_not_duplicate_and_changes_with_theme() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (config_home, _state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let path = config_home.join("kdeglobals");
    fs::create_dir_all(&config_home).expect("create config dir");
    let original = "[KFileDialog Settings]\nSort by=Name\n";
    fs::write(&path, original).expect("write original kdeglobals");
    let dark = state_from_palette("caelestia-default", "dark");

    twili::theme::render_all_templates(&dark).expect("render dark");
    let first = fs::read_to_string(&path).expect("read dark");
    twili::theme::render_all_templates(&dark).expect("render dark again");
    let second = fs::read_to_string(&path).expect("read dark again");
    assert_eq!(first, second, "aplicar dos veces debe ser idempotente");
    for name in [
        "Colors:Window",
        "Colors:View",
        "Colors:Button",
        "Colors:Selection",
        "Colors:Tooltip",
        "Colors:Header",
        "Colors:Complementary",
    ] {
        assert_eq!(kde_header_count(&first, name), 1, "duplicado {name}");
    }

    let light = state_from_palette("caelestia-default", "light");
    twili::theme::render_all_templates(&light).expect("render light");
    let after_light = fs::read_to_string(&path).expect("read light");
    for name in [
        "Colors:Window",
        "Colors:View",
        "Colors:Button",
        "Colors:Selection",
        "Colors:Tooltip",
        "Colors:Header",
        "Colors:Complementary",
    ] {
        assert_eq!(kde_header_count(&after_light, name), 1, "duplicado {name}");
    }
    let sections = parse_kde_sections(&after_light);
    assert_eq!(
        sections["Colors:Window"]["BackgroundNormal"],
        light.colors["background"]
    );
    assert_eq!(
        fs::read_to_string(config_home.join("kdeglobals.twili-bak")).expect("backup"),
        original,
        "el respaldo debe conservar el original aunque se apliquen más temas"
    );
}

#[test]
fn test_kdeglobals_text_contrast_at_least_4_5_dark_and_light() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for (id, mode) in [
        ("caelestia-default", "dark"),
        ("caelestia-default", "light"),
        ("catppuccin-mocha", "dark"),
        ("catppuccin-latte", "light"),
    ] {
        let tmp = tempfile::tempdir().expect("tempdir");
        let (config_home, _state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
        let state = state_from_palette(id, mode);
        twili::theme::render_all_templates(&state).expect("render_all_templates");
        let content = fs::read_to_string(config_home.join("kdeglobals")).expect("read kdeglobals");
        let sections = parse_kde_sections(&content);
        for name in [
            "Colors:Window",
            "Colors:View",
            "Colors:Button",
            "Colors:Selection",
            "Colors:Tooltip",
            "Colors:Header",
            "Colors:Complementary",
        ] {
            let body = sections.get(name).unwrap_or_else(|| panic!("falta {name}"));
            let backgrounds = ["BackgroundNormal", "BackgroundAlternate"];
            let foregrounds = [
                "DecorationFocus",
                "DecorationHover",
                "ForegroundActive",
                "ForegroundInactive",
                "ForegroundLink",
                "ForegroundNegative",
                "ForegroundNeutral",
                "ForegroundNormal",
                "ForegroundPositive",
                "ForegroundVisited",
            ];
            for fg_key in foregrounds {
                for bg_key in backgrounds {
                    let cr = contrast_ratio(&body[fg_key], &body[bg_key]);
                    assert!(
                        cr >= 4.5,
                        "{id} {mode} {name} {fg_key} sobre {bg_key}: contraste {cr:.2} < 4.5 ({} sobre {})",
                        body[fg_key],
                        body[bg_key]
                    );
                }
            }
        }
        assert_eq!(
            sections["Colors:Window"]["BackgroundNormal"],
            state.colors["background"]
        );
    }
}

#[test]
fn test_theme_state_without_style_loads_as_auto() {
    let raw = r#"{
        "version": 1,
        "mode": "dark",
        "mode_override": "dark",
        "preset": "auto",
        "wallpaper_path": null,
        "timestamp": "2026-12-24T00:00:00Z",
        "colors": {}
    }"#;
    let state: twili::theme::ThemeState = serde_json::from_str(raw).expect("legacy current.json loads");
    assert_eq!(state.style, "auto");
    assert_eq!(state.wallpaper_luma, None);
}

fn save_solid_png(path: &Path, rgb: [u8; 3]) {
    image::RgbaImage::from_pixel(128, 128, image::Rgba([rgb[0], rgb[1], rgb[2], 255]))
        .save(path)
        .expect("save solid png");
}

fn hex_is_gray(hex: &str) -> bool {
    let (r, g, b) = twili::theme::hex_to_rgb(hex);
    (r - g).abs() < 1e-4 && (g - b).abs() < 1e-4
}

fn write_fake_system_bins(dir: &Path) {
    fs::create_dir_all(dir).expect("create fake bin dir");
    for name in ["hyprctl", "gsettings", "pkill", "kitty", "fish", "notify-send", "mpvpaper", "quickshell"] {
        let p = dir.join(name);
        fs::write(&p, "#!/bin/sh\nexit 0\n").expect("write fake bin");
        fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .expect("chmod fake bin");
    }
}

#[test]
fn test_theme_styles_palettes_constraints_dark_and_light() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let cache = tmp.path().join("cache");
    let state = tmp.path().join("state");
    let home = tmp.path().join("home");
    let runtime = tmp.path().join("runtime");
    for d in [&cache, &state, &home, &runtime] {
        fs::create_dir_all(d).expect("create isolated dir");
    }
    std::env::set_var("XDG_CACHE_HOME", &cache);
    std::env::set_var("XDG_STATE_HOME", &state);
    std::env::set_var("HOME", &home);
    std::env::set_var("XDG_RUNTIME_DIR", &runtime);

    let blue_wall = tmp.path().join("blue.png");
    let yellow_wall = tmp.path().join("yellow.png");
    save_solid_png(&blue_wall, [40, 120, 200]);
    save_solid_png(&yellow_wall, [240, 210, 30]);
    let walls = [&blue_wall, &yellow_wall];

    for mode in ["dark", "light"] {
        for wall in walls {
            let mut trio: Vec<(String, String)> = Vec::new();
            for style_name in ["auto", "pastel", "vivid", "solid", "natural", "expressive", "fruit", "rainbow", "neutral", "mono"] {
                let spec = twili::theme::style_spec(style_name).expect("style exists");
                let (_resolved, colors) = twili::theme::compute_wallpaper_palette(wall, mode, spec, None)
                    .expect("compute palette");
                let cr = contrast_ratio(
                    colors.get("on_primary").expect("on_primary"),
                    colors.get("primary").expect("primary"),
                );
                assert!(
                    cr >= 4.5,
                    "{} in {} mode with {}: on_primary contrast {:.2} < 4.5",
                    style_name,
                    mode,
                    wall.file_name().unwrap().to_string_lossy(),
                    cr
                );
                if style_name == "mono" {
                    for key in ["primary", "secondary", "tertiary", "surface_container"] {
                        let hex = colors.get(key).expect("mono token");
                        assert!(
                            hex_is_gray(hex),
                            "mono {} in {} mode must be pure gray, got {}",
                            key,
                            mode,
                            hex
                        );
                    }
                }
                if matches!(style_name, "pastel" | "vivid" | "solid") {
                    trio.push((style_name.to_string(), colors["primary"].clone()));
                }
            }
            assert_eq!(trio.len(), 3);
            assert_ne!(trio[0].1, trio[1].1, "pastel and vivid accents must differ in {} mode", mode);
            assert_ne!(trio[0].1, trio[2].1, "pastel and solid accents must differ in {} mode", mode);
            assert_ne!(trio[1].1, trio[2].1, "vivid and solid accents must differ in {} mode", mode);
        }
    }
}

#[test]
fn test_theme_style_persists_and_wins_over_scheme_across_mode_and_wallpaper() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, _state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let img1 = tmp.path().join("red.png");
    let img2 = tmp.path().join("blue.png");
    save_solid_png(&img1, [220, 40, 40]);
    save_solid_png(&img2, [40, 70, 220]);

    let initial = twili::theme::apply_theme_from_wallpaper(&img1, "dark", None).expect("apply initial");
    assert_eq!(initial.style, "auto");

    let styled = twili::theme::set_theme_style("vivid").expect("set style vivid");
    assert_eq!(styled.style, "vivid");
    assert_eq!(styled.preset, "auto");
    assert_eq!(styled.mode, "dark");

    let after_wall = twili::theme::apply_theme_from_wallpaper(&img2, "dark", Some("scheme-neutral"))
        .expect("apply new wallpaper ignoring scheme");
    assert_eq!(after_wall.style, "vivid");
    assert_eq!(
        after_wall.wallpaper_path.as_deref(),
        Some(img2.to_string_lossy().as_ref())
    );

    let vivid_spec = twili::theme::style_spec("vivid").expect("vivid spec");
    let auto_spec = twili::theme::style_spec("auto").expect("auto spec");
    let expected_vivid = twili::theme::compute_wallpaper_palette(&img2, "dark", vivid_spec, None)
        .expect("vivid palette")
        .1;
    let expected_auto_neutral =
        twili::theme::compute_wallpaper_palette(&img2, "dark", auto_spec, Some("scheme-neutral"))
            .expect("auto neutral palette")
            .1;
    assert_eq!(after_wall.colors["primary"], expected_vivid["primary"]);
    assert_ne!(after_wall.colors["primary"], expected_auto_neutral["primary"]);

    let after_mode = twili::theme::set_theme_mode("light").expect("switch mode light");
    assert_eq!(after_mode.style, "vivid");
    assert_eq!(after_mode.mode, "light");
    let expected_light = twili::theme::compute_wallpaper_palette(&img2, "light", vivid_spec, None)
        .expect("vivid light palette")
        .1;
    assert_eq!(after_mode.colors["primary"], expected_light["primary"]);

    let reloaded = twili::theme::load_theme_state().expect("load persisted state");
    assert_eq!(reloaded.style, "vivid");
    assert_eq!(reloaded.preset, "auto");

    std::env::set_var("PATH", old_path);
}

#[test]
fn test_cli_theme_styles_json_and_style_command() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let img = tmp.path().join("wall.png");
    save_solid_png(&img, [40, 120, 200]);
    twili::theme::apply_theme_from_wallpaper(&img, "dark", None).expect("seed state");

    let state_file = state_home.join("twili/theme/current.json");
    let before = fs::read_to_string(&state_file).expect("read current.json before styles");

    let out = assert_cmd::Command::cargo_bin("twili")
        .expect("twili bin")
        .args(["theme", "styles", "--json"])
        .output()
        .expect("run theme styles");
    assert!(
        out.status.success(),
        "theme styles --json failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).expect("styles json");
    let arr = parsed.as_array().expect("styles must be a JSON array");
    assert_eq!(arr.len(), 10);
    let names: Vec<&str> = arr.iter().filter_map(|v| v["name"].as_str()).collect();
    for expected in ["auto", "pastel", "vivid", "solid", "natural", "expressive", "fruit", "rainbow", "neutral", "mono"] {
        assert!(names.contains(&expected), "missing style {}", expected);
    }
    for item in arr {
        for key in ["name", "primary", "secondary", "tertiary", "surface_container"] {
            assert!(
                item.get(key).and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty()),
                "style sample missing {}: {}",
                key,
                item
            );
        }
    }
    let after = fs::read_to_string(&state_file).expect("read current.json after styles");
    assert_eq!(before, after, "theme styles --json must not apply or modify current.json");

    twili::theme::apply_preset("mocha").expect("apply preset mocha");
    assert_eq!(
        twili::theme::load_theme_state().expect("state after preset").preset,
        "catppuccin-mocha"
    );

    assert_cmd::Command::cargo_bin("twili")
        .expect("twili bin")
        .args(["theme", "style", "mono"])
        .assert()
        .success();

    let stored = twili::theme::load_theme_state().expect("state after theme style");
    assert_eq!(stored.style, "mono");
    assert_eq!(stored.preset, "auto");
    let mono_primary = stored.colors.get("primary").expect("mono primary");
    assert!(hex_is_gray(mono_primary), "mono primary must be gray, got {}", mono_primary);

    std::env::set_var("PATH", old_path);
}

#[test]
fn test_theme_mode_auto_uses_catalog_suggested_mode() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, _state_home, cache_home) = setup_isolated_theme_env(tmp.path());
    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let light_wall = tmp.path().join("suggested_light.png");
    let unknown_wall = tmp.path().join("no_catalog.png");
    save_solid_png(&light_wall, [230, 220, 190]);
    save_solid_png(&unknown_wall, [40, 120, 200]);
    let canonical = light_wall.canonicalize().expect("canonicalize wallpaper");
    let catalog = serde_json::json!([{
        "id": "suggested-light",
        "path": canonical.to_string_lossy(),
        "thumb": "",
        "name": "Suggested Light",
        "type": "image",
        "suggestedScheme": "scheme-tonal-spot",
        "suggestedMode": "light",
        "dominantColor": "#e6dcc2"
    }]);
    fs::create_dir_all(cache_home.join("twili")).expect("create cache twili");
    fs::write(
        cache_home.join("twili/wallpapers.json"),
        serde_json::to_string(&catalog).expect("serialize catalog"),
    )
    .expect("write catalog");

    let dark = twili::theme::apply_theme_from_wallpaper(&light_wall, "dark", None).expect("apply dark");
    assert_eq!(dark.mode, "dark");
    assert_eq!(dark.mode_override, "dark");

    let auto = twili::theme::set_theme_mode("auto").expect("set auto");
    assert_eq!(auto.mode, "light");
    assert_eq!(auto.mode_override, "auto");
    assert_eq!(twili::theme::load_theme_state().expect("reload state").mode, "light");

    let fixed = twili::theme::set_theme_mode("dark").expect("set fixed dark");
    assert_eq!(fixed.mode, "dark");
    let still_dark =
        twili::theme::apply_theme_from_wallpaper(&light_wall, "smart", None).expect("smart keeps fixed dark");
    assert_eq!(still_dark.mode, "dark");
    assert_eq!(still_dark.mode_override, "dark");

    let auto_again = twili::theme::set_theme_mode("auto").expect("set auto again");
    assert_eq!(auto_again.mode, "light");
    let vivid = twili::theme::set_theme_style("vivid").expect("set vivid while auto");
    assert_eq!(vivid.mode, "light");
    assert_eq!(vivid.mode_override, "auto");

    twili::theme::apply_theme_from_wallpaper(&unknown_wall, "dark", None).expect("apply unknown dark");
    let fallback = twili::theme::set_theme_mode("auto").expect("auto without catalog entry");
    assert_eq!(fallback.mode, "dark");
    assert_eq!(fallback.mode_override, "auto");

    let dark_again = twili::theme::set_theme_mode("dark").expect("restore fixed dark");
    assert_eq!(dark_again.mode_override, "dark");
    twili::wallpaper::set_wallpaper(&light_wall, "auto", None).expect("wallpaper set auto");
    let set_auto = twili::theme::load_theme_state().expect("state after wallpaper set auto");
    assert_eq!(set_auto.mode, "light");
    assert_eq!(set_auto.mode_override, "auto");

    std::env::set_var("PATH", old_path);
}

#[test]
fn test_video_lock_wallpaper_reuses_frame_until_source_changes() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, _state_home, cache_home) = setup_isolated_theme_env(tmp.path());

    let video = tmp.path().join("wall.mp4");
    fs::write(&video, b"video-one").expect("write fake video");
    let frame = tmp.path().join("frame.png");
    save_solid_png(&frame, [40, 120, 200]);

    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let log = tmp.path().join("ffmpeg.log");
    let fail_flag = tmp.path().join("ffmpeg.fail");
    let ffmpeg = bin.join("ffmpeg");
    fs::write(
        &ffmpeg,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nif [ -f '{}' ]; then exit 1; fi\nfor last; do :; done\ncp '{}' \"$last\"\nexit 0\n",
            log.display(),
            fail_flag.display(),
            frame.display()
        ),
    )
    .expect("write fake ffmpeg");
    fs::set_permissions(&ffmpeg, std::os::unix::fs::PermissionsExt::from_mode(0o755))
        .expect("chmod fake ffmpeg");

    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let thumbs = cache_home.join("twili/thumbnails");
    fs::create_dir_all(&thumbs).expect("create thumbs");
    let id = twili::wallpaper::compute_file_id(&video);
    save_solid_webp(&thumbs.join(format!("{id}.webp")), [40, 120, 200]);

    twili::theme::apply_theme_from_wallpaper(&video, "dark", None).expect("seed video theme");
    let cache_dir = cache_home.join("twili");
    for name in [
        "lock_wallpaper.png",
        "lock_wallpaper.src",
        "lock_wallpaper_blurred.png",
        "lock_wallpaper_blurred.src",
    ] {
        let _ = fs::remove_file(cache_dir.join(name));
    }
    fs::write(&log, "").expect("clear ffmpeg log");

    let count_calls = || {
        fs::read_to_string(&log)
            .map(|s| s.lines().count())
            .unwrap_or(0)
    };

    twili::theme::set_theme_style("vivid").expect("first style on video");
    assert_eq!(count_calls(), 1, "first style must extract the video frame once");
    let png_path = cache_dir.join("lock_wallpaper.png");
    let first_mtime = fs::metadata(&png_path)
        .expect("lock png metadata")
        .modified()
        .expect("lock png mtime");

    twili::theme::set_theme_style("pastel").expect("second style on same video");
    assert_eq!(count_calls(), 1, "second style on same video must reuse extracted frame");
    assert_eq!(
        fs::metadata(&png_path).expect("lock png metadata after reuse").modified().expect("mtime"),
        first_mtime,
        "cached frame must not be rewritten"
    );

    fs::write(&video, b"video-two-longer").expect("change video source");
    twili::theme::set_theme_style("solid").expect("style after changing video");
    assert_eq!(count_calls(), 2, "changed video source must call ffmpeg again");

    let stamp_path = cache_dir.join("lock_wallpaper.src");
    let stamp_before = fs::read_to_string(&stamp_path).expect("read lock stamp");
    fs::write(&video, b"video-three-even-longer").expect("change video source again");
    fs::write(&fail_flag, "1").expect("enable ffmpeg failure");
    let failed = twili::theme::resolve_lock_wallpaper(&video, "lock_wallpaper.png");
    assert_eq!(failed, "screenshot", "failed ffmpeg must not return stale frame");
    assert_eq!(count_calls(), 3, "changed source must retry ffmpeg");
    assert_eq!(
        fs::read_to_string(&stamp_path).expect("read lock stamp after failure"),
        stamp_before,
        "failed ffmpeg must not overwrite the source stamp"
    );

    std::env::set_var("PATH", old_path);
}

fn valid_hex_color(hex: &str) -> bool {
    hex.len() == 7
        && hex.starts_with('#')
        && hex[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[test]
fn test_fixed_palettes_load_all_files_keys_and_contrast() {
    let variants = twili::palettes::PALETTES;
    assert_eq!(variants.len(), 24, "deben existir 24 variantes fijas");
    let mut file_count = 0usize;
    for palette in variants {
        let modes = palette.modes();
        assert!(!modes.is_empty(), "{} debe tener modos", palette.id);
        for file in palette.files {
            file_count += 1;
            let colors = twili::palettes::load_colors(palette, file.mode)
                .unwrap_or_else(|e| panic!("cargar {} [{}]: {}", palette.id, file.mode, e));
            for key in twili::palettes::REQUIRED_KEYS {
                assert!(
                    colors.contains_key(*key),
                    "{} [{}] no tiene la clave {}",
                    palette.id,
                    file.mode,
                    key
                );
            }
            for (key, value) in &colors {
                assert!(
                    valid_hex_color(value),
                    "{} [{}] {} tiene color inválido: {}",
                    palette.id,
                    file.mode,
                    key,
                    value
                );
            }
            assert_eq!(colors["warning"], colors["yellow"], "{} [{}]: warning = yellow", palette.id, file.mode);
            assert_eq!(colors["term_bg"], colors["surface"], "{} [{}]: term_bg = surface", palette.id, file.mode);
            assert_eq!(colors["term_fg"], colors["on_surface"], "{} [{}]: term_fg = on_surface", palette.id, file.mode);
            let on_primary = contrast_ratio(&colors["on_primary"], &colors["primary"]);
            assert!(
                on_primary >= 4.5,
                "{} [{}]: on_primary/primary {:.2} < 4.5",
                palette.id,
                file.mode,
                on_primary
            );
            let primary_surface = contrast_ratio(&colors["primary"], &colors["surface"]);
            assert!(
                primary_surface >= 3.0,
                "{} [{}]: primary/surface {:.2} < 3.0",
                palette.id,
                file.mode,
                primary_surface
            );
        }
    }
    assert_eq!(file_count, 29, "deben cargarse los 29 archivos de Caelestia");
}

#[test]
fn test_fixed_palette_survives_wallpaper_change_and_updates_lock_images() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, state_home, cache_home) = setup_isolated_theme_env(tmp.path());
    let config_home = _config_home;
    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let img1 = tmp.path().join("red.png");
    let img2 = tmp.path().join("blue.png");
    save_solid_png(&img1, [220, 40, 40]);
    save_solid_png(&img2, [40, 70, 220]);

    twili::theme::apply_theme_from_wallpaper(&img1, "dark", None).expect("apply first wallpaper");
    let fixed = twili::theme::apply_preset("catppuccin-mocha").expect("apply fixed palette");
    assert_eq!(fixed.preset, "catppuccin-mocha");
    assert_eq!(fixed.mode, "dark");
    let colors_before = fixed.colors.clone();

    assert_dominant_channel(&cache_home.join("twili/lock_wallpaper_blurred.png"), 0);
    let colors_conf_before = fs::read_to_string(config_home.join("hypr/colors.conf")).expect("read colors.conf");
    assert!(colors_conf_before.contains("lock_wallpaper_blurred.png"));

    let after = twili::theme::apply_theme_from_wallpaper(&img2, "dark", None)
        .expect("change wallpaper keeping fixed palette");
    assert_eq!(after.preset, "catppuccin-mocha");
    assert_eq!(after.mode, "dark");
    assert_eq!(after.style, fixed.style);
    assert_eq!(after.colors, colors_before, "la paleta fija debe conservar los colores");
    assert_eq!(
        after.wallpaper_path.as_deref(),
        Some(img2.to_string_lossy().as_ref()),
        "el fondo debe actualizarse"
    );
    assert_dominant_channel(&cache_home.join("twili/lock_wallpaper_blurred.png"), 2);
    let colors_conf_after = fs::read_to_string(config_home.join("hypr/colors.conf")).expect("read colors.conf");
    assert!(colors_conf_after.contains("lock_wallpaper_blurred.png"));

    let persisted = twili::theme::load_theme_state().expect("persisted state");
    assert_eq!(persisted.preset, "catppuccin-mocha");
    assert_eq!(
        persisted.wallpaper_path.as_deref(),
        Some(img2.to_string_lossy().as_ref())
    );
    assert_eq!(persisted.colors, colors_before);
    assert!(state_home.join("twili/theme/current.json").is_file());

    let background = twili::theme::apply_preset("auto").expect("preset auto returns to background");
    assert_eq!(background.preset, "auto");
    assert_ne!(background.colors, colors_before);

    std::env::set_var("PATH", old_path);
}

#[test]
fn test_single_light_palette_keeps_override_and_style_recovers_mode() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, _state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let img = tmp.path().join("wall.png");
    save_solid_png(&img, [40, 120, 200]);
    twili::theme::apply_theme_from_wallpaper(&img, "dark", None).expect("apply dark wallpaper");

    let latte = twili::theme::apply_preset("catppuccin-latte").expect("apply light-only palette");
    assert_eq!(latte.preset, "catppuccin-latte");
    assert_eq!(latte.mode, "light");
    assert_eq!(latte.mode_override, "dark", "no debe cambiar mode_override");

    let back = twili::theme::set_theme_style("auto").expect("return to background style");
    assert_eq!(back.preset, "auto");
    assert_eq!(back.style, "auto");
    assert_eq!(back.mode, "dark", "el modo de Joel debe recuperarse");
    assert_eq!(back.mode_override, "dark");

    twili::theme::set_theme_mode("light").expect("set light with background");
    let caelestia = twili::theme::apply_preset("caelestia-default").expect("apply dual-mode palette");
    assert_eq!(caelestia.preset, "caelestia-default");
    assert_eq!(caelestia.mode, "light", "paleta de dos modos usa el modo vigente");
    assert_eq!(caelestia.mode_override, "light");

    std::env::set_var("PATH", old_path);
}

#[test]
fn test_missing_palette_mode_fails_without_touching_current_json() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let img = tmp.path().join("wall.png");
    save_solid_png(&img, [40, 120, 200]);
    twili::theme::apply_theme_from_wallpaper(&img, "dark", None).expect("apply wallpaper");
    twili::theme::apply_preset("catppuccin-mocha").expect("apply dark-only palette");

    let state_file = state_home.join("twili/theme/current.json");
    let before = fs::read_to_string(&state_file).expect("read current.json");

    let err = twili::theme::set_theme_mode("light").expect_err("modo inexistente debe fallar");
    assert!(
        err.contains("catppuccin-mocha") && err.to_lowercase().contains("light"),
        "error claro requerido, fue: {}",
        err
    );
    assert_eq!(
        fs::read_to_string(&state_file).expect("read current.json after error"),
        before,
        "el error de modo no debe alterar current.json"
    );

    let out = assert_cmd::Command::cargo_bin("twili")
        .expect("twili bin")
        .args(["scheme", "set", "catppuccin-mocha", "--mode", "light"])
        .output()
        .expect("run scheme set");
    assert!(!out.status.success(), "scheme set con modo ausente debe fallar");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("catppuccin-mocha") && stderr.to_lowercase().contains("light"),
        "stderr sin error claro: {}",
        stderr
    );
    assert_eq!(
        fs::read_to_string(&state_file).expect("read current.json after CLI error"),
        before,
        "el CLI no debe alterar current.json al fallar"
    );

    std::env::set_var("PATH", old_path);
}

#[test]
fn test_theme_palettes_json_lists_24_variants_without_applying() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let img = tmp.path().join("wall.png");
    save_solid_png(&img, [230, 220, 190]);
    twili::theme::apply_theme_from_wallpaper(&img, "light", None).expect("apply light wallpaper");

    let state_file = state_home.join("twili/theme/current.json");
    let before = fs::read_to_string(&state_file).expect("read current.json before palettes");

    let out = assert_cmd::Command::cargo_bin("twili")
        .expect("twili bin")
        .args(["theme", "palettes", "--json"])
        .output()
        .expect("run theme palettes");
    assert!(
        out.status.success(),
        "theme palettes --json failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).expect("palettes json");
    let arr = parsed.as_array().expect("palettes must be a JSON array");
    assert_eq!(arr.len(), 24);
    let ids: Vec<&str> = arr.iter().filter_map(|v| v["id"].as_str()).collect();
    for expected in ["caelestia-default", "catppuccin-latte", "catppuccin-mocha", "gruvbox-medium", "nord-medium"] {
        assert!(ids.contains(&expected), "falta la variante {}", expected);
    }
    for item in arr {
        assert!(item["name"].as_str().is_some_and(|s| !s.is_empty()), "name legible requerido: {}", item);
        let modes = item["modes"].as_array().expect("modes array");
        assert!(!modes.is_empty());
        for mode in modes {
            assert!(matches!(mode.as_str(), Some("dark" | "light")));
        }
        for key in ["primary", "secondary", "tertiary", "surface_container"] {
            let value = item[key].as_str().unwrap_or_else(|| panic!("falta {} en {}", key, item));
            assert!(valid_hex_color(value), "{} inválido en {}: {}", key, item, value);
        }
    }

    let by_id = |id: &str| arr.iter().find(|v| v["id"] == id).expect("palette sample");
    let latte = twili::palettes::find("catppuccin-latte").expect("latte");
    let latte_colors = twili::palettes::load_colors(latte, "light").expect("latte colors");
    assert_eq!(by_id("catppuccin-latte")["primary"], latte_colors["primary"]);

    let caelestia = twili::palettes::find("caelestia-default").expect("caelestia");
    let caelestia_light = twili::palettes::load_colors(caelestia, "light").expect("caelestia light");
    assert_eq!(by_id("caelestia-default")["primary"], caelestia_light["primary"]);

    let mocha = twili::palettes::find("catppuccin-mocha").expect("mocha");
    let mocha_colors = twili::palettes::load_colors(mocha, "dark").expect("mocha colors");
    assert_eq!(by_id("catppuccin-mocha")["primary"], mocha_colors["primary"]);

    let after = fs::read_to_string(&state_file).expect("read current.json after palettes");
    assert_eq!(before, after, "theme palettes --json no debe aplicar nada");

    std::env::set_var("PATH", old_path);
}

fn render_lock_preset_with_avatar(
    tmp: &Path,
    avatar_path: Option<&str>,
    face_in_home: bool,
) -> (String, std::path::PathBuf) {
    let (_config_home, state_home, _cache_home) = setup_isolated_theme_env(tmp);
    let home = tmp.join("home");
    if let Some(avatar) = avatar_path {
        fs::create_dir_all(state_home.join("twili")).expect("create twili state");
        fs::write(
            state_home.join("twili/config.json"),
            serde_json::json!({ "avatarPath": avatar }).to_string(),
        )
        .expect("write config.json");
    }
    if face_in_home {
        fs::write(home.join(".face"), b"face").expect("write .face");
    }
    let state = twili::theme::ThemeState {
        version: 1,
        mode: "dark".into(),
        mode_override: "dark".into(),
        preset: "auto".into(),
        style: "auto".into(),
        wallpaper_path: None,
        wallpaper_luma: None,
        timestamp: "2026-01-01T00:00:00Z".into(),
        colors: sample_theme_colors(),
    };
    twili::theme::render_all_templates(&state).expect("render_all_templates");
    let rendered = fs::read_to_string(state_home.join("twili/hyprlock_preset.conf"))
        .expect("read hyprlock_preset.conf");
    (rendered, home)
}

#[test]
fn test_hyprlock_preset_uses_configured_avatar_and_fallback_cases() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    // 1. avatarPath válido (sin file://), existente y con extensión admitida.
    let tmp = tempfile::tempdir().expect("tempdir");
    let custom = tmp.path().join("retrato.webp");
    fs::write(&custom, b"img").expect("write custom avatar");
    let configured = format!("file://{}", custom.display());
    let (rendered, _) = render_lock_preset_with_avatar(tmp.path(), Some(&configured), true);
    assert!(
        rendered.contains(&format!("path = {}", custom.display())),
        "debe usar avatarPath sin file://:\n{}",
        rendered
    );
    assert!(!rendered.contains("path = ~/.face"));

    // 2. Sin avatarPath configurado: usa ~/.face si existe.
    let tmp = tempfile::tempdir().expect("tempdir");
    let (rendered, _) = render_lock_preset_with_avatar(tmp.path(), None, true);
    assert!(rendered.contains("path = ~/.face"), "debe usar ~/.face:\n{}", rendered);

    // 3. Sin avatarPath y sin ~/.face: no se genera bloque image.
    let tmp = tempfile::tempdir().expect("tempdir");
    let (rendered, _) = render_lock_preset_with_avatar(tmp.path(), None, false);
    assert!(!rendered.contains("image {"), "no debe haber bloque image:\n{}", rendered);
    assert!(!rendered.contains("path = "), "no debe haber ruta de imagen:\n{}", rendered);

    // 4. Ruta inexistente: cae a ~/.face si existe.
    let tmp = tempfile::tempdir().expect("tempdir");
    let missing = tmp.path().join("no-existe.png");
    let (rendered, _) = render_lock_preset_with_avatar(
        tmp.path(),
        Some(&missing.to_string_lossy()),
        true,
    );
    assert!(
        rendered.contains("path = ~/.face"),
        "una ruta inexistente debe caer a ~/.face:\n{}",
        rendered
    );

    // 5. Extensión no admitida: cae a ~/.face.
    let tmp = tempfile::tempdir().expect("tempdir");
    let gif = tmp.path().join("animado.gif");
    fs::write(&gif, b"gif").expect("write unsupported avatar");
    let (rendered, _) = render_lock_preset_with_avatar(
        tmp.path(),
        Some(&gif.to_string_lossy()),
        true,
    );
    assert!(
        rendered.contains("path = ~/.face"),
        "una extensión no admitida debe caer a ~/.face:\n{}",
        rendered
    );
}

#[test]
fn test_apply_theme_saves_colors_before_rendering_and_wallpaper_path_last() {
    if !ffmpeg_available() {
        eprintln!("ffmpeg no disponible, omitiendo test del orden de guardados");
        return;
    }
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let old_img = tmp.path().join("old.png");
    save_solid_png(&old_img, [220, 40, 40]);
    let video = tmp.path().join("new.mp4");
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-y", "-f", "lavfi", "-i", "color=c=blue:s=320x180:d=2",
            "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
        ])
        .arg(&video)
        .output()
        .expect("run ffmpeg");
    assert!(status.status.success(), "no se pudo crear el vídeo de prueba");

    let first = twili::theme::apply_theme_from_wallpaper(&old_img, "dark", None)
        .expect("apply old wallpaper");
    let state_file = state_home.join("twili/theme/current.json");
    let before = fs::read_to_string(&state_file).expect("read state before");
    let old_primary = first.colors["primary"].clone();

    let video_for_thread = video.clone();
    let handle = std::thread::spawn(move || {
        twili::theme::apply_theme_from_wallpaper(&video_for_thread, "dark", None)
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut early_state: Option<twili::theme::ThemeState> = None;
    while !handle.is_finished() && std::time::Instant::now() < deadline {
        if let Ok(content) = fs::read_to_string(&state_file) {
            if content != before {
                early_state = Some(serde_json::from_str(&content).expect("parse early state"));
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let result = handle.join().expect("join apply thread");
    std::env::set_var("PATH", old_path);
    result.expect("apply video wallpaper");

    let early = early_state.expect("debe guardarse la paleta antes de terminar el render");
    assert_eq!(
        early.wallpaper_path.as_deref(),
        Some(old_img.to_string_lossy().as_ref()),
        "el primer guardado debe conservar el wallpaper_path anterior"
    );
    assert_ne!(
        early.colors.get("primary"),
        Some(&old_primary),
        "el primer guardado ya debe traer la paleta nueva"
    );
    assert_eq!(
        early.wallpaper_luma, first.wallpaper_luma,
        "el primer guardado debe conservar la luma anterior igual que el wallpaper_path"
    );

    let final_state = twili::theme::load_theme_state().expect("load final state");
    assert_eq!(
        final_state.wallpaper_path.as_deref(),
        Some(video.to_string_lossy().as_ref()),
        "el wallpaper_path nuevo debe escribirse al final"
    );
    assert_eq!(final_state.colors["primary"], early.colors["primary"]);
    let luma = final_state
        .wallpaper_luma
        .expect("el vídeo debe guardar wallpaper_luma en el segundo guardado");
    assert!(
        (luma - 0.07).abs() <= 0.03,
        "la luma del vídeo azul debe rondar 0.07, es {}",
        luma
    );
}

#[test]
fn test_wallpaper_luma_black_white_half_fixed_and_without_background() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (_config_home, state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let black = tmp.path().join("black.png");
    let white = tmp.path().join("white.png");
    let half = tmp.path().join("half.png");
    save_solid_png(&black, [0, 0, 0]);
    save_solid_png(&white, [255, 255, 255]);
    let mut half_img = image::RgbaImage::new(128, 128);
    for (x, _, px) in half_img.enumerate_pixels_mut() {
        let v = if x < 64 { 0 } else { 255 };
        *px = image::Rgba([v, v, v, 255]);
    }
    half_img.save(&half).expect("save half image");

    let state_file = state_home.join("twili/theme/current.json");
    for (wall, expected) in [(&black, 0.0), (&white, 1.0), (&half, 0.5)] {
        twili::theme::apply_theme_from_wallpaper(wall, "dark", None)
            .unwrap_or_else(|e| panic!("apply {}: {}", wall.display(), e));
        let state = twili::theme::load_theme_state().expect("load state");
        assert_eq!(
            state.wallpaper_luma,
            Some(expected),
            "luma inesperada para {}",
            wall.display()
        );
        let raw: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&state_file).expect("read current.json"))
                .expect("parse current.json");
        assert_eq!(
            raw.get("wallpaper_luma").and_then(|v| v.as_f64()),
            Some(expected),
            "wallpaper_luma debe ser un número en current.json"
        );
    }

    let palette = twili::palettes::find("catppuccin-mocha").expect("fixed palette exists");
    let fixed = twili::theme::apply_fixed_palette(palette, Some("dark"))
        .expect("apply fixed palette with wallpaper");
    assert_eq!(fixed.preset, "catppuccin-mocha");
    assert_eq!(fixed.wallpaper_luma, Some(0.5));

    let kept = twili::theme::apply_theme_from_wallpaper(&black, "dark", None)
        .expect("change wallpaper with fixed palette");
    assert_eq!(kept.preset, "catppuccin-mocha");
    assert_eq!(kept.wallpaper_luma, Some(0.0));

    fs::remove_file(&state_file).expect("remove current.json");
    let no_bg = twili::theme::apply_fixed_palette(palette, Some("dark"))
        .expect("apply fixed palette without wallpaper");
    assert_eq!(no_bg.wallpaper_path, None);
    assert_eq!(no_bg.wallpaper_luma, None);
    let raw = fs::read_to_string(&state_file).expect("read current.json without background");
    assert!(
        !raw.contains("wallpaper_luma"),
        "sin fondo no debe escribirse wallpaper_luma: {}",
        raw
    );

    std::env::set_var("PATH", old_path);
}

#[test]
fn test_apply_theme_restores_previous_state_when_render_fails_midway() {
    let _env_lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().expect("tempdir");
    let (config_home, state_home, _cache_home) = setup_isolated_theme_env(tmp.path());
    let bin = tmp.path().join("bin");
    write_fake_system_bins(&bin);
    let old_path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));

    let img1 = tmp.path().join("red.png");
    let img2 = tmp.path().join("blue.png");
    save_solid_png(&img1, [220, 40, 40]);
    save_solid_png(&img2, [40, 70, 220]);

    let first = twili::theme::apply_theme_from_wallpaper(&img1, "dark", None)
        .expect("apply first wallpaper");
    let before = fs::read_to_string(state_home.join("twili/theme/current.json"))
        .expect("read state before failure");

    let blocker = config_home.join("hypr/colors.conf");
    if blocker.exists() {
        fs::remove_file(&blocker).expect("remove colors.conf");
    }
    fs::create_dir_all(&blocker).expect("create blocker directory");

    let err = twili::theme::apply_theme_from_wallpaper(&img2, "dark", None)
        .expect_err("el render debe fallar a medias");
    std::env::set_var("PATH", old_path);
    assert!(!err.is_empty());

    let restored = twili::theme::load_theme_state().expect("load restored state");
    assert_eq!(restored.mode, first.mode);
    assert_eq!(restored.mode_override, first.mode_override);
    assert_eq!(restored.preset, first.preset);
    assert_eq!(restored.style, first.style);
    assert_eq!(restored.wallpaper_path, first.wallpaper_path);
    assert_eq!(restored.timestamp, first.timestamp);
    assert_eq!(restored.colors, first.colors);
    assert!(before.contains("red.png"), "el estado previo debe ser el del primer fondo");
}
