import json
from pathlib import Path
import pytest

from twili.modules.theme import apply_theme_from_wallpaper, ThemeState, load_theme_state


def test_apply_theme_from_wallpaper_smart(tmp_path, monkeypatch):
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path / "state"))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "config"))

    fake_wall = tmp_path / "test_wall.png"
    fake_wall.write_bytes(b"image_bytes")

    def mock_run_command(cmd):
        if cmd[0] == "matugen" and cmd[1] == "image":
            # simula respuesta de matugen para fondo claro
            return 0, json.dumps({
                "is_dark_mode": False,
                "mode": "light",
                "colors": {
                    "primary": {"light": {"color": "#6750a4"}},
                    "surface": {"light": {"color": "#fffbfe"}},
                    "background": {"light": {"color": "#fffbfe"}},
                    "on_surface": {"light": {"color": "#1c1b1f"}},
                }
            }), ""
        return 0, "", ""

    monkeypatch.setattr("twili.modules.theme.run_command", mock_run_command)

    state, err = apply_theme_from_wallpaper(fake_wall, mode="smart")
    assert state is not None
    assert err == ""
    assert state.mode == "light"
    assert state.wallpaper_path == str(fake_wall.resolve())
    assert state.colors["primary"] == "#6750a4"

    # Verificar que se persistió
    loaded = load_theme_state()
    assert loaded is not None
    assert loaded.mode == "light"


def test_apply_theme_respects_mode_override(tmp_path, monkeypatch):
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path / "state"))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "config"))

    fake_wall = tmp_path / "test_wall.png"
    fake_wall.write_bytes(b"image_bytes")

    # Guardar estado previo con override="dark"
    from twili.modules.theme import save_theme_state
    save_theme_state(ThemeState(
        version=1,
        mode="dark",
        mode_override="dark",
        preset="auto",
        wallpaper_path=None,
        timestamp="",
        colors={"primary": "#123456"}
    ))

    def mock_run_command(cmd):
        if cmd[0] == "matugen" and cmd[1] == "image":
            # Forzar verificación de que se le pasó -m dark por el override
            assert "-m" in cmd
            idx = cmd.index("-m")
            assert cmd[idx + 1] == "dark"
            return 0, json.dumps({
                "is_dark_mode": True,
                "mode": "dark",
                "colors": {
                    "primary": {"dark": {"color": "#d0bcff"}},
                    "surface": {"dark": {"color": "#141218"}},
                    "background": {"dark": {"color": "#141218"}},
                    "on_surface": {"dark": {"color": "#e6e1e5"}},
                }
            }), ""
        return 0, "", ""

    monkeypatch.setattr("twili.modules.theme.run_command", mock_run_command)

    state, err = apply_theme_from_wallpaper(fake_wall, mode="smart")
    assert state is not None
    assert state.mode == "dark"
    assert state.mode_override == "dark"
