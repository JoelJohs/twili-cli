use minijinja::{context, Environment};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use twili::theme::{contrast_ratio, get_standard_terminal_palette, relative_luminance};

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

#[test]
fn test_sddm_layout_preset_and_blurred_lock_wallpaper() {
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
