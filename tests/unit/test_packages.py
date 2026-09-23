from unittest.mock import patch

from twili.core.config import Manifest
from twili.core.privileged import PrivilegedCommand, verify_confirmed
from twili.modules.packages import install_packages


@patch("twili.modules.packages.is_package_installed")
def test_install_packages_returns_privileged_commands_all_new(mock_is_installed):
    mock_is_installed.return_value = False

    manifest = Manifest(
        packages_pacman={"hyprland": "latest", "waybar": "latest"},
        packages_aur={"quickshell-git": "latest"},
    )

    cmds = install_packages(manifest)

    assert len(cmds) == 2
    assert all(isinstance(cmd, PrivilegedCommand) for cmd in cmds)

    pacman_cmd = cmds[0]
    assert pacman_cmd.cmd == [
        "sudo",
        "pacman",
        "-S",
        "--needed",
        "--noconfirm",
        "hyprland",
        "waybar",
    ]
    assert "hyprland" in pacman_cmd.reason

    aur_cmd = cmds[1]
    assert aur_cmd.cmd == [
        "paru",
        "-S",
        "--needed",
        "--noconfirm",
        "quickshell-git",
    ]
    assert "quickshell-git" in aur_cmd.reason


@patch("twili.modules.packages.is_package_installed")
def test_install_packages_returns_only_missing_packages(mock_is_installed):
    def is_installed_side_effect(pkg):
        return pkg == "waybar"

    mock_is_installed.side_effect = is_installed_side_effect

    manifest = Manifest(
        packages_pacman={"hyprland": "latest", "waybar": "latest"},
        packages_aur={"quickshell-git": "latest"},
    )

    cmds = install_packages(manifest)

    assert len(cmds) == 2
    pacman_cmd = cmds[0]
    assert pacman_cmd.cmd == [
        "sudo",
        "pacman",
        "-S",
        "--needed",
        "--noconfirm",
        "hyprland",
    ]
    assert "waybar" not in pacman_cmd.cmd


@patch("twili.modules.packages.is_package_installed")
def test_install_packages_all_installed_returns_empty(mock_is_installed):
    mock_is_installed.return_value = True

    manifest = Manifest(
        packages_pacman={"hyprland": "latest"},
        packages_aur={"quickshell-git": "latest"},
    )

    cmds = install_packages(manifest)
    assert cmds == []


# T011: Confirma que install_packages NUNCA ejecuta run_command ni verify_confirmed.
# Solo construye PrivilegedCommand.
@patch("twili.core.state.run_command")
@patch("twili.modules.packages.is_package_installed")
def test_install_packages_never_executes_commands_and_verify_works(
    mock_module_installed, mock_state_run
):
    mock_module_installed.return_value = False

    manifest = Manifest(packages_pacman={"hyprland": "latest"})

    # Aseguramos que install_packages no llama a run_command
    with patch("twili.core.executor.run_command") as mock_executor_run:
        cmds = install_packages(manifest)
        mock_executor_run.assert_not_called()

    assert len(cmds) == 1
    priv_cmd = cmds[0]

    # Al verificar con verify_confirmed, solo se comprueba el estado (pacman -Qq)
    mock_state_run.return_value = (0, "hyprland 0.40.0", "")
    success, _msg = verify_confirmed(priv_cmd)
    assert success is True
    mock_state_run.assert_called_with(["pacman", "-Qq", "hyprland"])
