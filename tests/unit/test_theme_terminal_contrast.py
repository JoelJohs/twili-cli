from pathlib import Path
import pytest
from twili.modules.theme import (
    contrast_ratio,
    execute_matugen_image,
    parse_matugen_palette,
    synthesize_ansi_palette,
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
