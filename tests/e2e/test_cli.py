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
@patch("twili.core.privileged.verify_confirmed")
@patch("twili.core.privileged.run_interactive_command", return_value=0)
@patch("twili.cli.apply_dotfiles")
@patch("twili.cli.apply_services", return_value=True)
@patch("twili.cli.Path.exists", return_value=True)
def test_install_command_privileged_confirmed_success(
    mock_exists,
    mock_services,
    mock_dotfiles,
    mock_interactive,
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
    mock_interactive.assert_any_call(["sudo", "-v"])
    mock_interactive.assert_any_call(priv_cmd.cmd)
    mock_verify.assert_called_once_with(priv_cmd)
    mock_dotfiles.assert_called_once()
    mock_services.assert_called_once()


@patch("twili.cli.parse_manifest")
@patch("twili.cli.install_packages")
@patch("twili.core.privileged.verify_confirmed")
@patch("twili.core.privileged.run_interactive_command", return_value=1)
@patch("twili.cli.Path.exists", return_value=True)
def test_install_command_privileged_declined(
    mock_exists, mock_interactive, mock_verify, mock_install, mock_parse
):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "test"],
        reason="test install",
        verify=lambda: True,
    )
    mock_install.return_value = [priv_cmd]

    result = runner.invoke(app, ["install"])
    assert result.exit_code != 0
    mock_interactive.assert_called_once_with(["sudo", "-v"])
    mock_verify.assert_not_called()


@patch("twili.cli.parse_manifest")
@patch("twili.cli.install_packages")
@patch("twili.core.privileged.verify_confirmed")
@patch("twili.core.privileged.run_interactive_command")
@patch("twili.cli.Path.exists", return_value=True)
def test_install_command_privileged_execution_failed(
    mock_exists, mock_interactive, mock_verify, mock_install, mock_parse
):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "test"],
        reason="test install",
        verify=lambda: True,
    )
    mock_install.return_value = [priv_cmd]
    mock_interactive.side_effect = [0, 1]  # sudo -v succeeds, pacman fails

    result = runner.invoke(app, ["install"])
    assert result.exit_code != 0
    mock_interactive.assert_any_call(["sudo", "-v"])
    mock_interactive.assert_any_call(priv_cmd.cmd)
    mock_verify.assert_not_called()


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
@patch("twili.core.privileged.verify_confirmed")
@patch("twili.core.privileged.run_interactive_command", return_value=0)
def test_update_command_flow(mock_interactive, mock_verify, mock_create, mock_delta):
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
        cmd=["sudo", "btrfs", "subvolume", "snapshot", "/", "/.snapshots/pre_update_test"],
        reason="Crear snapshot",
        verify=lambda: True,
    )
    mock_create.return_value = priv_cmd
    mock_verify.return_value = (True, "Snapshot created")

    result = runner.invoke(app, ["update"])
    assert result.exit_code == 0
    mock_create.assert_called_once_with()
    mock_interactive.assert_any_call(["sudo", "-v"])
    mock_interactive.assert_any_call(priv_cmd.cmd)
    mock_verify.assert_called_once_with(priv_cmd)


@patch("twili.cli.create_snapshot")
@patch("twili.core.privileged.verify_confirmed")
@patch("twili.core.privileged.run_interactive_command", return_value=0)
def test_backup_command_flow(mock_interactive, mock_verify, mock_create):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "btrfs", "subvolume", "snapshot", "/", "/.snapshots/manual_backup"],
        reason="Crear snapshot",
        verify=lambda: True,
    )
    mock_create.return_value = priv_cmd
    mock_verify.return_value = (True, "Snapshot created")

    result = runner.invoke(app, ["backup"])
    assert result.exit_code == 0
    mock_create.assert_called_once()
    mock_interactive.assert_called_once_with(priv_cmd.cmd)
    mock_verify.assert_called_once_with(priv_cmd)


def test_update_resolves_repo_root_manifest(tmp_path):
    from twili.core.paths import get_xdg_state_home
    from twili.modules.delta import save_state_record, StateRecord, PackagesState, ServicesState

    # Ensure clean state so delta finds no changes once manifest is loaded
    state_path = get_xdg_state_home() / "twili" / "state.json"
    state = StateRecord(
        schema_version=1,
        last_applied="2026-10-28T00:00:00",
        manifest_hash="",
        packages=PackagesState(pacman=["hyprland", "hyprlock", "kitty", "matugen", "kvantum", "quickshell", "fish", "sysstat"], aur=["skwd-daemon-bin", "skwd-wall"]),
        services=ServicesState(user=["skwd-daemon.service", "twili-wallpaper-guard.service", "twili-shell.service"]),
        dotfiles={},
    )
    save_state_record(state, state_path)

    # In a directory where packages.toml doesn't exist, running update packages.toml resolves repo root
    non_existent = str(tmp_path / "packages.toml")
    result = runner.invoke(app, ["update", "packages.toml"])
    # It must not fail with "Manifiesto no encontrado"
    assert "Manifiesto no encontrado" not in result.output



@patch("twili.modules.restore.execute_restore", return_value=0)
def test_restore_command_flow(mock_execute):
    result = runner.invoke(app, ["restore", "snap1"])
    assert result.exit_code == 0
    mock_execute.assert_called_once_with("snap1")
