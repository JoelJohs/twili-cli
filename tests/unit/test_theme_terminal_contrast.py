from pathlib import Path
import pytest
from twili.modules.theme import (
    contrast_ratio,
    execute_matugen_image,
    parse_matugen_palette,
    synthesize_ansi_palette,
    get_standard_terminal_palette,
)


def test_terminal_ansi_colors_contrast_wcag_aa_light_mode():
    bg_hex = "#fbf8ff"
    on_surface_hex = "#1b1b21"
    outline_hex = "#7c757e"
    primary_hex = "#bcc3ff"

    palette = synthesize_ansi_palette(
        primary_hex=primary_hex,
        is_dark=False,
        bg_hex=bg_hex,
        on_surface_hex=on_surface_hex,
        outline_hex=outline_hex,
    )

    # ANSI text colors (1-6, 8-14) must all have CR >= 4.5:1 against light background
    required_keys = [f"term{i}" for i in [1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14]]
    for key in required_keys:
        color = palette[key]
        cr = contrast_ratio(color, bg_hex)
        assert cr >= 4.5, f"{key} ({color}) tiene contraste {cr:.2f}:1 inferior a 4.5:1"


from twili.modules.theme import hex_to_hsl


def test_terminal_ansi_colors_vibrant_saturation_light_mode():
    bg_hex = "#fbf8ff"
    on_surface_hex = "#1b1b21"
    outline_hex = "#7c757e"
    primary_hex = "#bcc3ff"

    palette = synthesize_ansi_palette(
        primary_hex=primary_hex,
        is_dark=False,
        bg_hex=bg_hex,
        on_surface_hex=on_surface_hex,
        outline_hex=outline_hex,
    )

    # In light mode, terminal ANSI colors must be vibrant (saturation >= 0.60) and not collapsed into mud (lightness >= 0.20)
    for i in [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14]:
        color = palette[f"term{i}"]
        _, s, l = hex_to_hsl(color)
        assert s >= 0.60, f"term{i} ({color}) tiene saturacion {s:.2f} < 0.60 (demasiado lavado/apagado)"
        assert l >= 0.18, f"term{i} ({color}) tiene luminosidad {l:.2f} < 0.18 (colapsado en negro)"


def test_terminal_ansi_colors_contrast_wcag_aa_dark_mode():
    bg_hex = "#131318"
    on_surface_hex = "#e4e1e9"
    outline_hex = "#90909a"
    primary_hex = "#bcc3ff"

    palette = synthesize_ansi_palette(
        primary_hex=primary_hex,
        is_dark=True,
        bg_hex=bg_hex,
        on_surface_hex=on_surface_hex,
        outline_hex=outline_hex,
    )

    # In dark mode, all common text colors (1-7, 8-15) must have CR >= 4.5:1
    required_keys = [f"term{i}" for i in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]]
    for key in required_keys:
        color = palette[key]
        cr = contrast_ratio(color, bg_hex)
        assert cr >= 4.5, f"{key} ({color}) tiene contraste {cr:.2f}:1 inferior a 4.5:1"


import re
from twili.modules.theme import render_template, parse_matugen_palette


def test_kitty_template_renders_valid_palette_both_modes():
    tpl_path = Path("src/twili/theme/templates/kitty/colors.conf.j2")
    assert tpl_path.is_file()
    tpl_text = tpl_path.read_text(encoding="utf-8")

    # Mock raw data typical of matugen for both modes
    for is_dark in [True, False]:
        mock_raw = {
            "is_dark_mode": is_dark,
            "colors": {
                "background": {"color": "#131318" if is_dark else "#fbf8ff"},
                "on_surface": {"color": "#e4e1e9" if is_dark else "#1b1b21"},
                "primary": {"color": "#bcc3ff" if is_dark else "#465992"},
                "outline": {"color": "#90909a" if is_dark else "#7c757e"},
            },
        }
        _, colors = parse_matugen_palette(mock_raw)
        rendered = render_template(tpl_text, {"colors": colors})

        # No unrendered {{ ... }} tokens
        assert "{{" not in rendered and "}}" not in rendered

        # Check foreground and background format
        match_fg = re.search(r"foreground\s+(#[0-9a-fA-F]{6})", rendered)
        match_bg = re.search(r"background\s+(#[0-9a-fA-F]{6})", rendered)
        assert match_fg is not None, "foreground debe ser un color hex válido"
        assert match_bg is not None, "background debe ser un color hex válido"

        # Check all 16 ANSI colors color0 to color15
        for i in range(16):
            match_col = re.search(rf"color{i}\s+(#[0-9a-fA-F]{{6}})", rendered)
            assert match_col is not None, f"color{i} no está presente o no es hex válido en modo {'dark' if is_dark else 'light'}"


def test_standard_terminal_palettes_wcag_and_semantics():
    for mode in ["dark", "light"]:
        pal = get_standard_terminal_palette(mode)
        bg = pal["background"]
        fg = pal["foreground"]

        # 1. Kitty: fondo sólido y texto contrastado
        if mode == "dark":
            assert bg == "#000000", "En modo oscuro, el fondo debe ser negro sólido"
            assert fg == "#ffffff", "En modo oscuro, el texto debe ser blanco"
        else:
            assert bg == "#ffffff", "En modo claro, el fondo debe ser blanco"

        # Cursor igual a foreground
        assert pal["cursor"] == fg, "cursor debe ser igual a foreground"

        # foreground sobre background >= 7:1
        cr_fg = contrast_ratio(fg, bg)
        assert cr_fg >= 7.0, f"Foreground CR {cr_fg:.2f} < 7:1 en modo {mode}"

        # colores 1 a 6 y 9 a 14 >= 4.5:1 sobre el fondo
        for i in [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14]:
            c = pal[f"color{i}"]
            cr = contrast_ratio(c, bg)
            assert cr >= 4.5, f"color{i} ({c}) CR {cr:.2f} < 4.5:1 sobre fondo {bg} en modo {mode}"

        # color8 >= 4.5:1 sobre el fondo
        c8 = pal["color8"]
        cr8 = contrast_ratio(c8, bg)
        assert cr8 >= 4.5, f"color8 ({c8}) CR {cr8:.2f} < 4.5:1 sobre fondo {bg} en modo {mode}"

        # color0 sobre color7 >= 4.5:1 (diálogos de nmtui)
        c0 = pal["color0"]
        c7 = pal["color7"]
        cr_nmtui = contrast_ratio(c0, c7)
        assert cr_nmtui >= 4.5, f"color0 ({c0}) sobre color7 ({c7}) CR {cr_nmtui:.2f} < 4.5:1 en modo {mode}"

        # Exclusiones contra el fondo
        if mode == "dark":
            # color0 es negro sobre fondo negro, se excluye de exigencia contra fondo
            pass
        else:
            # en claro, color7 y color15 son blancos/claros, se excluyen contra el fondo blanco
            # pero color0 (negro) debe contrastar contra fondo blanco
            cr0 = contrast_ratio(c0, bg)
            assert cr0 >= 4.5, f"color0 ({c0}) debe contrastar contra fondo blanco en modo {mode}"

        # Selección con buen contraste
        cr_sel = contrast_ratio(pal["selection_foreground"], pal["selection_background"])
        assert cr_sel >= 4.5, f"Par de selección ({pal['selection_foreground']} / {pal['selection_background']}) CR {cr_sel:.2f} < 4.5:1 en modo {mode}"


def test_e2e_template_contrast_kitty_and_fish_multiple_seeds():
    kitty_path = Path("src/twili/theme/templates/kitty/colors.conf.j2")
    fish_path = Path("src/twili/theme/templates/fish/colors.fish.j2")
    assert kitty_path.is_file()
    assert fish_path.is_file()
    kitty_raw = kitty_path.read_text(encoding="utf-8")
    fish_raw = fish_path.read_text(encoding="utf-8")

    fixed_seeds = [
        {"name": "cyberpunk", "prim_dark": "#d7bafb", "prim_light": "#535a92", "bg_dark": "#151218", "bg_light": "#fbf8ff", "on_s_dark": "#e7e0e8", "on_s_light": "#1b1b21", "out_dark": "#90909a", "out_light": "#7c757e"},
        {"name": "ocean", "prim_dark": "#a3c9fe", "prim_light": "#215fa6", "bg_dark": "#0e141b", "bg_light": "#f7f9ff", "on_s_dark": "#dee3eb", "on_s_light": "#131c24", "out_dark": "#8c9199", "out_light": "#72777f"},
        {"name": "autumn", "prim_dark": "#ffb77b", "prim_light": "#8b5000", "bg_dark": "#19120c", "bg_light": "#fff8f4", "on_s_dark": "#ede0d4", "on_s_light": "#211a14", "out_dark": "#998e83", "out_light": "#7e756b"},
    ]

    for seed in fixed_seeds:
        for is_dark in [True, False]:
            mode = "dark" if is_dark else "light"
            prim_target = seed["prim_dark"] if is_dark else seed["prim_light"]
            bg_target = seed["bg_dark"] if is_dark else seed["bg_light"]
            on_s_target = seed["on_s_dark"] if is_dark else seed["on_s_light"]
            out_target = seed["out_dark"] if is_dark else seed["out_light"]
            mock_data = {
                "is_dark_mode": is_dark,
                "colors": {
                    "primary": {"color": prim_target},
                    "background": {"color": bg_target},
                    "on_surface": {"color": on_s_target},
                    "outline": {"color": out_target},
                    "surface": {"color": bg_target},
                    "surface_container_high": {"color": "#2c292f" if is_dark else "#e9e7ef"},
                    "on_primary": {"color": "#3c255a" if is_dark else "#ffffff"},
                },
            }
            _, pal = parse_matugen_palette(mock_data)
            terminal_pal = get_standard_terminal_palette(mode)
            ctx = {"mode": mode, "colors": pal, "terminal": terminal_pal}

            rendered_kitty = render_template(kitty_raw, ctx)
            rendered_fish = render_template(fish_raw, ctx)

            # Assert no unrendered tokens
            assert "{{" not in rendered_kitty and "}}" not in rendered_kitty
            assert "{{" not in rendered_fish and "}}" not in rendered_fish

            # Parse kitty colors
            k_colors = {}
            for line in rendered_kitty.splitlines():
                line = line.strip()
                if line and not line.startswith("#"):
                    parts = line.split()
                    if len(parts) >= 2:
                        k_colors[parts[0]] = parts[1]

            k_bg = k_colors["background"]
            k_fg = k_colors["foreground"]
            if is_dark:
                assert k_bg == "#000000"
                assert k_fg == "#ffffff"
            else:
                assert k_bg == "#ffffff"
                assert k_fg == "#18181b"

            assert k_colors["cursor"] == k_fg
            assert contrast_ratio(k_fg, k_bg) >= 7.0

            # Kitty ANSI criteria
            for i in [1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14]:
                cr = contrast_ratio(k_colors[f"color{i}"], k_bg)
                assert cr >= 4.5

            cr_nmtui = contrast_ratio(k_colors["color0"], k_colors["color7"])
            assert cr_nmtui >= 4.5, f"nmtui dialog CR {cr_nmtui:.2f} < 4.5 in {mode}"

            # Fish must use named ANSI colors, NO hex codes derived from wallpaper
            hex_matches = re.findall(r"#[0-9a-fA-F]{6}", rendered_fish)
            assert len(hex_matches) == 0, f"Fish no debe usar códigos hex en {mode}, encontró: {hex_matches}"

            # Check that fish defines essential named variables
            for svar in ["fish_color_normal", "fish_color_command", "fish_color_autosuggestion", "fish_color_cwd", "fish_color_selection"]:
                assert svar in rendered_fish

            if is_dark:
                assert "fish_color_selection --background=blue black" in rendered_fish
            else:
                assert "fish_color_selection --background=blue white" in rendered_fish
                assert k_colors["color3"] == "#a16207"
                assert k_colors["color3"] != k_colors["color1"]



