import json
import pytest
from pathlib import Path
from twili.modules.theme import (
    ThemeState,
    load_theme_state,
    save_theme_state,
    render_template,
)


def test_theme_state_serialization(tmp_path, monkeypatch):
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path))

    state = ThemeState(
        version=1,
        mode="dark",
        mode_override="auto",
        preset="auto",
        wallpaper_path="/home/test/wallpaper.jpg",
        timestamp="2026-09-29T10:00:00Z",
        colors={
            "primary": "#c8a8e0",
            "on_primary": "#1a1520",
            "surface": "#221c2e",
            "on_surface": "#e8dff0",
            "background": "#1a1520",
            "outline": "#3a2f50",
            "error": "#f08080",
        },
    )

    path = save_theme_state(state)
    assert path.is_file()

    loaded = load_theme_state()
    assert loaded is not None
    assert loaded.mode == "dark"
    assert loaded.mode_override == "auto"
    assert loaded.preset == "auto"
    assert loaded.wallpaper_path == "/home/test/wallpaper.jpg"
    assert loaded.colors["primary"] == "#c8a8e0"


def test_render_template_basic():
    template = "color = {{colors.primary}}; bg = {{colors.background}}; strip = {{colors.primary_strip}}; mode = {{mode}}"
    context = {
        "mode": "dark",
        "colors": {
            "primary": "#c8a8e0",
            "background": "#1a1520",
            "primary_strip": "c8a8e0",
        },
    }
    rendered = render_template(template, context)
    assert rendered == "color = #c8a8e0; bg = #1a1520; strip = c8a8e0; mode = dark"


def test_parse_matugen_palette():
    from twili.modules.theme import parse_matugen_palette

    sample_json = {
        "is_dark_mode": True,
        "colors": {
            "primary": {"dark": {"color": "#c8a8e0"}},
            "surface": {"dark": {"color": "#221c2e"}},
            "background": {"dark": {"color": "#1a1520"}},
            "on_surface": {"dark": {"color": "#e8dff0"}},
        },
    }
    mode, colors = parse_matugen_palette(sample_json)
    assert mode == "dark"
    assert colors["primary"] == "#c8a8e0"
    assert colors["background"] == "#1a1520"
    assert "term0" in colors
    assert "term15" in colors

    # Verificar que los 6 colores ANSI base sean genuinamente distintos
    ansi_base = [colors[f"term{i}"] for i in range(1, 7)]
    assert len(set(ansi_base)) == 6, f"Colores ANSI colisionan: {ansi_base}"

    # Verificar modo claro y contraste WCAG AA (>= 4.5:1)
    from twili.modules.theme import contrast_ratio
    sample_light_json = {
        "is_dark_mode": False,
        "colors": {
            "primary": {"light": {"color": "#705289"}},
            "surface": {"light": {"color": "#fff7fd"}},
            "background": {"light": {"color": "#fff7fd"}},
            "on_surface": {"light": {"color": "#1e1a20"}},
        },
    }
    mode_l, colors_l = parse_matugen_palette(sample_light_json)
    assert mode_l == "light"
    ansi_light = [colors_l[f"term{i}"] for i in range(1, 7)]
    assert len(set(ansi_light)) == 6, f"Colores ANSI light colisionan: {ansi_light}"
    assert colors_l["term0"] == colors_l["on_surface"]
    assert contrast_ratio(colors_l["term8"], colors_l["background"]) >= 6.0
    for i in range(1, 7):
        cr = contrast_ratio(colors_l[f"term{i}"], colors_l["background"])
        assert cr >= 7.0, f"Contraste insuficiente en term{i} ({colors_l[f'term{i}']} vs {colors_l['background']}): {cr:.2f}"


def test_execute_matugen_image_mock(monkeypatch, tmp_path):
    from twili.modules.theme import execute_matugen_image

    dummy_wall = tmp_path / "wall.png"
    dummy_wall.write_bytes(b"dummy")

    def mock_run_command(cmd):
        assert cmd[0] == "matugen"
        assert cmd[1] == "image"
        return 0, json.dumps({"is_dark_mode": False, "colors": {"primary": "#112233"}}), ""

    monkeypatch.setattr("twili.modules.theme.run_command", mock_run_command)
    ok, data, err = execute_matugen_image(dummy_wall, mode="smart")
    assert ok is True
    assert data["is_dark_mode"] is False
    assert err == ""


def test_terminal_font_colors_light_mode_hierarchy_and_contrast():
    from twili.modules.theme import synthesize_ansi_palette, contrast_ratio, hex_to_hsl
    bg_light = "#fff7fd"
    pal = synthesize_ansi_palette(
        primary_hex="#705289",
        is_dark=False,
        bg_hex=bg_light,
        on_surface_hex="#1e1a20",
        outline_hex="#7c757e",
    )
    # 1. En modo claro, todas las fuentes normales deben tener contraste >= 7.0 (WCAG AAA)
    for i in range(1, 7):
        cr = contrast_ratio(pal[f"term{i}"], bg_light)
        assert cr >= 7.0, f"term{i} tiene contraste insuficiente en modo claro: {cr:.2f}"

    # 2. Las variantes resaltadas/brillantes (term9..14) deben ser MÁS OSCURAS que las normales, no más claras
    for i in range(1, 7):
        _, _, norm_l = hex_to_hsl(pal[f"term{i}"])
        _, _, bright_l = hex_to_hsl(pal[f"term{i+8}"])
        assert bright_l < norm_l, f"term{i+8} (L={bright_l:.2f}) debe ser más oscuro que term{i} (L={norm_l:.2f})"
        cr_b = contrast_ratio(pal[f"term{i+8}"], bg_light)
        assert cr_b >= 9.0, f"term{i+8} debe tener alto contraste en modo claro: {cr_b:.2f}"

    # 3. term7 y term15 NO deben ser tonos claros que se pierdan con el fondo blanco
    assert contrast_ratio(pal["term7"], bg_light) >= 7.0, f"term7 es invisible contra fondo claro: {pal['term7']}"
    assert contrast_ratio(pal["term15"], bg_light) >= 12.0, f"term15 es invisible contra fondo claro: {pal['term15']}"

    # 4. term_command para fish debe ser un tono oscuro y contrastado
    assert "term_command" in pal
    assert contrast_ratio(pal["term_command"], bg_light) >= 8.0


def test_terminal_font_colors_dark_mode_hierarchy_and_contrast():
    from twili.modules.theme import synthesize_ansi_palette, contrast_ratio, hex_to_hsl
    bg_dark = "#151218"
    pal = synthesize_ansi_palette(
        primary_hex="#dfb7ff",
        is_dark=True,
        bg_hex=bg_dark,
        on_surface_hex="#e7e0e8",
        outline_hex="#3a2f50",  # Outline típicamente oscuro en M3
    )
    # 1. Normales deben tener contraste >= 6.0
    for i in range(1, 7):
        cr = contrast_ratio(pal[f"term{i}"], bg_dark)
        assert cr >= 6.0, f"term{i} tiene contraste insuficiente en modo oscuro: {cr:.2f}"

    # 2. Resaltados (term9..14) deben ser MÁS CLAROS y luminosos que los normales
    for i in range(1, 7):
        _, _, norm_l = hex_to_hsl(pal[f"term{i}"])
        _, _, bright_l = hex_to_hsl(pal[f"term{i+8}"])
        assert bright_l > norm_l, f"term{i+8} (L={bright_l:.2f}) debe ser más claro que term{i} (L={norm_l:.2f})"
        cr_b = contrast_ratio(pal[f"term{i+8}"], bg_dark)
        assert cr_b >= 8.5, f"term{i+8} debe tener alto contraste en modo oscuro: {cr_b:.2f}"

    # 3. term0 no debe ser idéntico al fondo
    assert pal["term0"] != bg_dark
    assert contrast_ratio(pal["term0"], bg_dark) >= 1.5

    # 4. term8 (comments y autosuggestions en fish) DEBE tener contraste garantizado >= 4.5
    assert contrast_ratio(pal["term8"], bg_dark) >= 4.5

    # 5. term_command para fish debe ser claro y luminoso
    assert "term_command" in pal
    assert contrast_ratio(pal["term_command"], bg_dark) >= 7.0


