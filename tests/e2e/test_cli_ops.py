from pathlib import Path
from unittest.mock import patch

import pytest
from typer.testing import CliRunner

from twili.cli import app
from twili.modules.doctor import DiagnosticCheck, DoctorReport

runner = CliRunner()


def test_cli_doctor_success(tmp_path):
    manifest_file = tmp_path / "packages.toml"
    manifest_file.write_text('[packages]\npacman = ["hyprland"]\n')

    healthy_report = DoctorReport(
        checks=[
            DiagnosticCheck(
                category="packages",
                item="hyprland",
                expected="installed",
                actual="installed",
                is_ok=True,
                detail="OK",
            )
        ]
    )

    with patch("twili.cli.DoctorAuditor.audit", return_value=healthy_report):
        result = runner.invoke(app, ["doctor", str(manifest_file)])
        assert result.exit_code == 0
        assert "saludables" in result.output or "OK" in result.output


def test_cli_doctor_failure(tmp_path):
    manifest_file = tmp_path / "packages.toml"
    manifest_file.write_text('[packages]\npacman = ["missing-pkg"]\n')

    failing_report = DoctorReport(
        checks=[
            DiagnosticCheck(
                category="packages",
                item="missing-pkg",
                expected="installed",
                actual="not installed",
                is_ok=False,
                detail="Paquete no encontrado",
            )
        ]
    )

    with patch("twili.cli.DoctorAuditor.audit", return_value=failing_report):
        result = runner.invoke(app, ["doctor", str(manifest_file)])
        assert result.exit_code == 1
        assert "Discrepancias" in result.output or "FAIL" in result.output


def test_cli_update_noop(tmp_path, monkeypatch):
    from twili.modules.delta import PackagesState, StateRecord, save_state_record

    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path))

    manifest_file = tmp_path / "packages.toml"
    manifest_file.write_text("""
[packages.pacman]
hyprland = "latest"
""")

    # Record state already matching manifest
    state = StateRecord(
        schema_version=1,
        packages=PackagesState(pacman=["hyprland"]),
    )
    save_state_record(state, tmp_path / "twili" / "state.json")

    with patch("twili.cli.handle_privileged_command") as mock_priv:
        result = runner.invoke(app, ["update", str(manifest_file)])
        assert result.exit_code == 0
        assert "al día" in result.output or "Sin cambios" in result.output
        mock_priv.assert_not_called()


def test_cli_update_with_delta(tmp_path, monkeypatch):
    from twili.modules.delta import PackagesState, StateRecord, save_state_record

    state_dir = tmp_path / "twili"
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path))

    manifest_file = tmp_path / "packages.toml"
    manifest_file.write_text("""
[packages.pacman]
hyprland = "latest"
ripgrep = "latest"
""")

    # Existing state only has hyprland
    state = StateRecord(
        schema_version=1,
        packages=PackagesState(pacman=["hyprland"]),
    )
    save_state_record(state, state_dir / "state.json")

    with patch("twili.cli.handle_privileged_command", return_value=True) as mock_priv, \
         patch("twili.cli.apply_services", return_value=True):
        result = runner.invoke(app, ["update", str(manifest_file)])
        assert result.exit_code == 0
        assert mock_priv.call_count >= 1  # Called for snapshot and/or packages


def test_cli_logging_on_install_and_update(tmp_path, monkeypatch):
    import json
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path))

    manifest_file = tmp_path / "packages.toml"
    manifest_file.write_text("""
[packages.pacman]
hyprland = "latest"
""")

    log_file = tmp_path / "twili" / "logs" / "twili.log"

    # 1. Test install logging
    with patch("twili.cli.handle_privileged_command", return_value=True), \
         patch("twili.cli.apply_services", return_value=True):
        res_install = runner.invoke(app, ["install", str(manifest_file)])
        assert res_install.exit_code == 0

    assert log_file.is_file()
    lines = log_file.read_text(encoding="utf-8").strip().splitlines()
    assert len(lines) == 1
    log_install = json.loads(lines[0])
    assert log_install["command"] == "install"
    assert log_install["status"] == "SUCCESS"
    assert "timestamp" in log_install
    assert log_install["duration_sec"] >= 0

    # 2. Test update logging
    manifest_file.write_text("""
[packages.pacman]
hyprland = "latest"
ripgrep = "latest"
""")
    with patch("twili.cli.handle_privileged_command", return_value=True), \
         patch("twili.cli.apply_services", return_value=True):
        res_update = runner.invoke(app, ["update", str(manifest_file)])
        assert res_update.exit_code == 0

    lines = log_file.read_text(encoding="utf-8").strip().splitlines()
    assert len(lines) == 2
    log_update = json.loads(lines[1])
    assert log_update["command"] == "update"
    assert log_update["status"] == "SUCCESS"
    assert "ripgrep" in str(log_update["details"])


def test_cli_wallpaper_set_nonexistent():
    res = runner.invoke(app, ["wallpaper", "set", "/non/existent/image.png"])
    assert res.exit_code == 1
    assert "no existe o no es válida" in res.output


def test_cli_wallpaper_set_success(tmp_path):
    img = tmp_path / "valid.png"
    img.write_text("dummy")

    with patch("twili.cli.set_wallpaper", return_value=(True, f"Wallpaper aplicado: {img}")):
        res = runner.invoke(app, ["wallpaper", "set", str(img)])
        assert res.exit_code == 0
        assert "Wallpaper aplicado" in res.output


def test_cli_wallpaper_random_invalid_dir(tmp_path):
    fake_dir = tmp_path / "fake"
    with patch("twili.cli.random_wallpaper", return_value=(False, f"El directorio de fondos no existe: {fake_dir}")):
        res = runner.invoke(app, ["wallpaper", "random", str(fake_dir)])
        assert res.exit_code == 1
        assert "El directorio de fondos no existe" in res.output


def test_cli_wallpaper_random_success(tmp_path):
    with patch("twili.cli.random_wallpaper", return_value=(True, "Wallpaper aleatorio aplicado con éxito.")):
        res = runner.invoke(app, ["wallpaper", "random"])
        assert res.exit_code == 0
        assert "Wallpaper aleatorio aplicado" in res.output

