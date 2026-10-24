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
        assert l >= 0.20, f"term{i} ({color}) tiene luminosidad {l:.2f} < 0.20 (colapsado en negro)"
