import json
from pathlib import Path
import pytest
from typer.testing import CliRunner

from twili.cli import app
from twili.modules.theme import load_theme_state

runner = CliRunner()


def test_theme_full_pipeline_cli(tmp_path, monkeypatch):
    config_dir = tmp_path / "config"
    state_dir = tmp_path / "state"
    monkeypatch.setenv("XDG_CONFIG_HOME", str(config_dir))
    monkeypatch.setenv("XDG_STATE_HOME", str(state_dir))

    fake_wall = tmp_path / "my_wallpaper.jpg"
    fake_wall.write_bytes(b"wallpaper_bytes")

    def mock_run_command(cmd):
        if cmd[0] == "matugen":
            mode = "dark"
            if "-m" in cmd:
                idx = cmd.index("-m")
                mode = cmd[idx + 1]
            return 0, json.dumps({
                "is_dark_mode": mode == "dark",
                "mode": mode,
                "colors": {
                    "primary": {"dark": {"color": "#c8a8e0"}, "light": {"color": "#6750a4"}},
                    "surface": {"dark": {"color": "#221c2e"}, "light": {"color": "#fffbfe"}},
                    "background": {"dark": {"color": "#1a1520"}, "light": {"color": "#fffbfe"}},
                    "on_surface": {"dark": {"color": "#e8dff0"}, "light": {"color": "#1c1b1f"}},
                }
            }), ""
        return 0, "", ""

    monkeypatch.setattr("twili.modules.theme.run_command", mock_run_command)
    monkeypatch.setattr("twili.modules.theme_reloader.run_command", mock_run_command)

    # 1. Ejecutar twili theme apply --wallpaper
    result = runner.invoke(app, ["theme", "apply", "--wallpaper", str(fake_wall)])
    assert result.exit_code == 0
    assert "Tema aplicado con éxito" in result.stdout

    # Verificar que se crearon los 5 destinos de componentes
    assert (config_dir / "hypr" / "scheme" / "generated.lua").is_file()
    assert (config_dir / "hypr" / "colors.conf").is_file()
    assert (config_dir / "quickshell" / "theme" / "colors.json").is_file()
    assert (config_dir / "kitty" / "colors.conf").is_file()
    assert (config_dir / "fish" / "conf.d" / "colors.fish").is_file()
    assert (config_dir / "gtk-3.0" / "colors.css").is_file()
    assert (config_dir / "Kvantum" / "Twili" / "Twili.kvconfig").is_file()

    # 2. Aplicar preset nord
    res_preset = runner.invoke(app, ["theme", "preset", "nord"])
    assert res_preset.exit_code == 0
    assert "Preset aplicado: nord" in res_preset.stdout
    state_nord = load_theme_state()
    assert state_nord is not None
    assert state_nord.preset == "nord"

    # 3. Aplicar mode override light
    res_mode = runner.invoke(app, ["theme", "mode", "light"])
    assert res_mode.exit_code == 0
    assert "Override de modo fijado: light" in res_mode.stdout
    state_mode = load_theme_state()
    assert state_mode is not None
    assert state_mode.mode_override == "light"
    assert state_mode.mode == "light"

    # 4. Revertir a auto
    res_auto = runner.invoke(app, ["theme", "mode", "auto"])
    assert res_auto.exit_code == 0
    assert "Modo automático restaurado" in res_auto.stdout
