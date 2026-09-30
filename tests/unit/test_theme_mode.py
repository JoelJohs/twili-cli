import pytest
from pathlib import Path
from twili.modules.theme import (
    ThemeState,
    load_theme_state,
    save_theme_state,
    set_theme_mode_override,
)


def test_set_theme_mode_override_invalid():
    with pytest.raises(ValueError, match="Modo inválido"):
        set_theme_mode_override("invalid_mode")


def test_set_theme_mode_override_flow(tmp_path, monkeypatch):
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path / "state"))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "config"))

    fake_wall = tmp_path / "wall.png"
    fake_wall.write_bytes(b"wall")

    initial_state = ThemeState(
        version=1,
        mode="light",
        mode_override="auto",
        preset="auto",
        wallpaper_path=str(fake_wall.resolve()),
        timestamp="",
        colors={"primary": "#ffffff"},
    )
    save_theme_state(initial_state)

    def mock_run_command(cmd):
        if cmd[0] == "matugen":
            mode = "dark"
            if "-m" in cmd:
                idx = cmd.index("-m")
                mode = cmd[idx + 1]
            return 0, f'{{"is_dark_mode": {str(mode == "dark").lower()}, "colors": {{"primary": {{"color": "#123456"}}}}}}', ""
        return 0, "", ""

    monkeypatch.setattr("twili.modules.theme.run_command", mock_run_command)

    # 1. Fijar override dark
    state, err = set_theme_mode_override("dark", reload_components=False)
    assert state is not None
    assert err == ""
    assert state.mode == "dark"
    assert state.mode_override == "dark"

    loaded = load_theme_state()
    assert loaded.mode_override == "dark"

    # 2. Revertir a auto
    state, err = set_theme_mode_override("auto", reload_components=False)
    assert state is not None
    assert err == ""
    assert state.mode_override == "auto"

    loaded = load_theme_state()
    assert loaded.mode_override == "auto"
