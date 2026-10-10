from pathlib import Path
import pytest

from twili.modules.theme import ThemeState, render_all_component_templates


def test_render_all_component_templates(tmp_path, monkeypatch):
    config_dir = tmp_path / "config"
    monkeypatch.setenv("XDG_CONFIG_HOME", str(config_dir))

    state = ThemeState(
        version=1,
        mode="dark",
        mode_override="auto",
        preset="auto",
        wallpaper_path=None,
        timestamp="2026-09-29T12:00:00Z",
        colors={
            "primary": "#c8a8e0",
            "on_primary": "#1a1520",
            "secondary": "#d4b0e8",
            "surface": "#221c2e",
            "surface_container": "#2e2540",
            "surface_container_high": "#373339",
            "on_surface": "#e8dff0",
            "on_surface_variant": "#9d8fb0",
            "background": "#1a1520",
            "outline": "#3a2f50",
            "outline_variant": "#3a2f50",
            "error": "#f08080",
            "success": "#8fc8a0",
            "warning": "#e8c88c",
            "scrim": "#140d1a",
            "term0": "#1a1520",
            "term1": "#f08080",
            "term2": "#8fc8a0",
            "term3": "#e8c88c",
            "term4": "#c8a8e0",
            "term5": "#d4b0e8",
            "term6": "#9a7ab5",
            "term7": "#e8dff0",
            "term8": "#3a2f50",
            "term9": "#f08080",
            "term10": "#8fc8a0",
            "term11": "#e8c88c",
            "term12": "#c8a8e0",
            "term13": "#d4b0e8",
            "term14": "#3a2f50",
            "term15": "#ffffff",
        },
    )

    results = render_all_component_templates(state)
    assert len(results) > 0
    for name, out_path, success in results:
        assert success is True, f"Failed rendering {name} to {out_path}"
        assert out_path.is_file(), f"Output file does not exist: {out_path}"
        assert out_path.stat().st_size > 0

    # 1. Hyprland
    hypr_lua = config_dir / "hypr" / "scheme" / "generated.lua"
    assert hypr_lua.is_file()
    assert "#c8a8e0" in hypr_lua.read_text(encoding="utf-8")

    hypr_conf = config_dir / "hypr" / "colors.conf"
    assert hypr_conf.is_file()
    assert "c8a8e0" in hypr_conf.read_text(encoding="utf-8")

    # 2. Quickshell
    qs_json = config_dir / "quickshell" / "theme" / "colors.json"
    assert qs_json.is_file()
    assert '"primary": "#c8a8e0"' in qs_json.read_text(encoding="utf-8")

    # 3. Kitty
    kitty_conf = config_dir / "kitty" / "colors.conf"
    assert kitty_conf.is_file()
    assert "background #1a1520" in kitty_conf.read_text(encoding="utf-8")

    # 4. Fish
    fish_colors = config_dir / "fish" / "colors.fish"
    assert "set -U fish_color_command '#c8a8e0' --bold" in fish_colors.read_text(encoding="utf-8")
    assert "set -U fish_color_error '#f08080' --bold" in fish_colors.read_text(encoding="utf-8")

    # 5. GTK / Qt Kvantum
    gtk3_css = config_dir / "gtk-3.0" / "colors.css"
    assert gtk3_css.is_file()
    assert "@define-color accent_color #c8a8e0;" in gtk3_css.read_text(encoding="utf-8")

    kvantum_conf = config_dir / "Kvantum" / "Twili" / "Twili.kvconfig"
    assert kvantum_conf.is_file()
    assert "highlight.color=#c8a8e0" in kvantum_conf.read_text(encoding="utf-8")

    kvantum_svg = config_dir / "Kvantum" / "Twili" / "Twili.svg"
    assert kvantum_svg.is_file()
    assert "#c8a8e0" in kvantum_svg.read_text(encoding="utf-8")

    kvantum_active = config_dir / "Kvantum" / "kvantum.kvconfig"
    assert kvantum_active.is_file()
    assert "theme=Twili" in kvantum_active.read_text(encoding="utf-8")
