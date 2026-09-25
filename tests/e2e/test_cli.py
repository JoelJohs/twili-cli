from unittest.mock import MagicMock, patch

from typer.testing import CliRunner

from twili.cli import app
from twili.core.privileged import PrivilegedCommand

runner = CliRunner()


@patch("twili.cli.parse_manifest")
@patch("twili.cli.install_packages")
@patch("twili.cli.apply_dotfiles")
@patch("twili.cli.apply_services", return_value=True)
@patch("twili.cli.Path.exists", return_value=True)
def test_install_command_no_privileged_needed(
    mock_exists, mock_services, mock_dotfiles, mock_install, mock_parse
):
    mock_install.return_value = []
    result = runner.invoke(app, ["install"])
    assert result.exit_code == 0
    mock_parse.assert_called_once()
    mock_install.assert_called_once()
    mock_dotfiles.assert_called_once()
    mock_services.assert_called_once()


@patch("twili.cli.parse_manifest")
@patch("twili.cli.install_packages")
@patch("twili.cli.verify_confirmed")
@patch("twili.cli.Confirm.ask", return_value=True)
@patch("twili.cli.apply_dotfiles")
@patch("twili.cli.apply_services", return_value=True)
@patch("twili.cli.Path.exists", return_value=True)
def test_install_command_privileged_confirmed_success(
    mock_exists,
    mock_services,
    mock_dotfiles,
    mock_confirm,
    mock_verify,
    mock_install,
    mock_parse,
):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "test"],
        reason="test install",
        verify=lambda: True,
    )
    mock_install.return_value = [priv_cmd]
    mock_verify.return_value = (True, "Installed successfully")

    result = runner.invoke(app, ["install"])
    assert result.exit_code == 0
    mock_confirm.assert_called_once()
    mock_verify.assert_called_once_with(priv_cmd)
    mock_dotfiles.assert_called_once()
    mock_services.assert_called_once()


@patch("twili.cli.parse_manifest")
@patch("twili.cli.install_packages")
@patch("twili.cli.verify_confirmed")
@patch("twili.cli.Confirm.ask", return_value=False)
@patch("twili.cli.Path.exists", return_value=True)
def test_install_command_privileged_declined(
    mock_exists, mock_confirm, mock_verify, mock_install, mock_parse
):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "test"],
        reason="test install",
        verify=lambda: True,
    )
    mock_install.return_value = [priv_cmd]

    result = runner.invoke(app, ["install"])
    assert result.exit_code != 0
    mock_confirm.assert_called_once()
    mock_verify.assert_not_called()


@patch("twili.cli.parse_manifest")
@patch("twili.cli.install_packages")
@patch("twili.cli.verify_confirmed")
@patch("twili.cli.Confirm.ask", return_value=True)
@patch("twili.cli.Path.exists", return_value=True)
def test_install_command_privileged_execution_failed(
    mock_exists, mock_confirm, mock_verify, mock_install, mock_parse
):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "test"],
        reason="test install",
        verify=lambda: True,
    )
    mock_install.return_value = [priv_cmd]
    mock_verify.return_value = (False, "Verification failed")

    result = runner.invoke(app, ["install"])
    assert result.exit_code != 0
    mock_confirm.assert_called_once()
    mock_verify.assert_called_once_with(priv_cmd)


@patch("twili.cli.parse_manifest")
@patch("twili.cli.install_packages")
@patch("twili.cli.apply_dotfiles")
@patch("twili.cli.apply_services", return_value=False)
@patch("twili.cli.Path.exists", return_value=True)
def test_install_command_services_failed(
    mock_exists, mock_services, mock_dotfiles, mock_install, mock_parse
):
    mock_install.return_value = []
    result = runner.invoke(app, ["install"])
    assert result.exit_code != 0
    mock_services.assert_called_once()


from twili.core.config import Manifest


@patch("twili.cli.compute_delta")
@patch("twili.cli.create_snapshot")
@patch("twili.cli.verify_confirmed")
@patch("twili.cli.Confirm.ask", return_value=True)
def test_update_command_flow(mock_confirm, mock_verify, mock_create, mock_delta):
    delta_mock = MagicMock()
    delta_mock.has_changes.return_value = True
    delta_mock.requires_privileged.return_value = True
    delta_mock.new_pacman = []
    delta_mock.new_aur = []
    delta_mock.modified_dotfiles = {}
    delta_mock.new_services = []
    delta_mock.summary.return_value = {}
    mock_delta.return_value = delta_mock

    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "btrfs", "subvolume", "snapshot", "/", "/.snapshots/pre_update"],
        reason="Crear snapshot",
    )
    mock_create.return_value = priv_cmd
    mock_verify.return_value = (True, "Snapshot created")

    result = runner.invoke(app, ["update"])
    assert result.exit_code == 0
    mock_create.assert_called_once_with("pre_update")
    mock_confirm.assert_called_once()
    mock_verify.assert_called_once_with(priv_cmd)


@patch("twili.cli.create_snapshot")
@patch("twili.cli.verify_confirmed")
@patch("twili.cli.Confirm.ask", return_value=True)
def test_backup_command_flow(mock_confirm, mock_verify, mock_create):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "btrfs", "subvolume", "snapshot", "/", "/.snapshots/manual_backup"],
        reason="Crear snapshot",
    )
    mock_create.return_value = priv_cmd
    mock_verify.return_value = (True, "Snapshot created")

    result = runner.invoke(app, ["backup"])
    assert result.exit_code == 0
    mock_create.assert_called_once()
    mock_confirm.assert_called_once()
    mock_verify.assert_called_once_with(priv_cmd)


@patch("twili.cli.restore_snapshot")
@patch("twili.cli.verify_confirmed")
@patch("twili.cli.Confirm.ask", return_value=True)
def test_restore_command_flow(mock_confirm, mock_verify, mock_restore):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "btrfs", "subvolume", "set-default", "snap1", "/"],
        reason="Restaurar snapshot",
    )
    mock_restore.return_value = priv_cmd
    mock_verify.return_value = (True, "Snapshot restored")

    result = runner.invoke(app, ["restore", "snap1"])
    assert result.exit_code == 0
    mock_restore.assert_called_once_with("snap1")
    mock_confirm.assert_called_once()
    mock_verify.assert_called_once_with(priv_cmd)
