from unittest.mock import MagicMock, patch
from typer.testing import CliRunner
import pytest

from twili.cli import app

runner = CliRunner()


@patch("shutil.which", return_value="/usr/bin/quickshell")
@patch("subprocess.run")
def test_settings_cmd_toggle_success(mock_subproc, mock_which):
    mock_subproc.return_value = MagicMock(returncode=0, stdout="", stderr="")

    result = runner.invoke(app, ["settings"])
    assert result.exit_code == 0
    assert "Ventana de configuración de Twili (toggle)" in result.output
    mock_subproc.assert_called_once_with(
        ["quickshell", "ipc", "call", "settings", "toggle"],
        capture_output=True,
        text=True,
    )


@patch("shutil.which", return_value="/usr/bin/quickshell")
@patch("subprocess.run")
def test_settings_cmd_action_open(mock_subproc, mock_which):
    mock_subproc.return_value = MagicMock(returncode=0, stdout="", stderr="")

    result = runner.invoke(app, ["settings", "open"])
    assert result.exit_code == 0
    assert "Ventana de configuración de Twili (open)" in result.output
    mock_subproc.assert_called_once_with(
        ["quickshell", "ipc", "call", "settings", "open"],
        capture_output=True,
        text=True,
    )


@patch("shutil.which", return_value=None)
def test_settings_cmd_missing_quickshell(mock_which):
    result = runner.invoke(app, ["settings"])
    assert result.exit_code == 1
    assert "quickshell no se encuentra instalado" in result.output


@patch("shutil.which", return_value="/usr/bin/quickshell")
@patch("subprocess.run")
def test_settings_cmd_quickshell_error(mock_subproc, mock_which):
    mock_subproc.return_value = MagicMock(returncode=2, stdout="", stderr="IPC connection failed")

    result = runner.invoke(app, ["settings"])
    assert result.exit_code == 2
    assert "Error al invocar ventana de configuración: IPC connection failed" in result.output
