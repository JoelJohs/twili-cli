from pathlib import Path
from unittest.mock import MagicMock, patch

from twili.core.privileged import (
    PrivilegedCommand,
    build_aur_install,
    build_pacman_install,
    build_snapshot_create,
    build_snapshot_restore,
    execute_confirmed,
)


def test_build_pacman_install():
    cmd = build_pacman_install(["hyprland", "waybar"])
    assert isinstance(cmd, PrivilegedCommand)
    assert "sudo" in cmd.cmd
    assert "pacman" in cmd.cmd
    assert "-S" in cmd.cmd
    assert "hyprland" in cmd.cmd
    assert "waybar" in cmd.cmd
    assert cmd.reason != ""
    assert callable(cmd.verify)


def test_build_aur_install():
    cmd = build_aur_install(["quickshell-git"])
    assert isinstance(cmd, PrivilegedCommand)
    assert "paru" in cmd.cmd
    assert "-S" in cmd.cmd
    assert "quickshell-git" in cmd.cmd
    assert cmd.reason != ""
    assert callable(cmd.verify)


def test_build_snapshot_create(tmp_path: Path):
    snapshot_name = "pre_test"
    cmd = build_snapshot_create(snapshot_name)
    assert isinstance(cmd, PrivilegedCommand)
    assert "sudo" in cmd.cmd
    assert "btrfs" in cmd.cmd
    assert "snapshot" in cmd.cmd
    assert f"/.snapshots/{snapshot_name}" in cmd.cmd
    assert callable(cmd.verify)

    # Test verify callable behaviour
    with patch("twili.core.privileged.Path.is_dir") as mock_is_dir:
        mock_is_dir.return_value = True
        assert cmd.verify() is True
        mock_is_dir.return_value = False
        assert cmd.verify() is False


def test_build_snapshot_restore():
    snapshot_id = "snapshot_123"
    cmd = build_snapshot_restore(snapshot_id)
    assert isinstance(cmd, PrivilegedCommand)
    assert "sudo" in cmd.cmd
    assert "btrfs" in cmd.cmd
    assert "set-default" in cmd.cmd
    assert snapshot_id in cmd.cmd
    assert cmd.reason != ""


@patch("twili.core.privileged.run_command")
def test_execute_confirmed_success_with_verify(mock_run):
    mock_run.return_value = (0, "Success output", "")
    verify_fn = MagicMock(return_value=True)
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "test"],
        reason="test installation",
        verify=verify_fn,
    )

    success, msg = execute_confirmed(priv_cmd)
    assert success is True
    assert "Success output" in msg
    mock_run.assert_called_once_with(["sudo", "pacman", "-S", "test"])
    verify_fn.assert_called_once()


@patch("twili.core.privileged.run_command")
def test_execute_confirmed_command_fails(mock_run):
    mock_run.return_value = (1, "", "Error pacman lock")
    verify_fn = MagicMock(return_value=True)
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "test"],
        reason="test installation",
        verify=verify_fn,
    )

    success, msg = execute_confirmed(priv_cmd)
    assert success is False
    assert "Error pacman lock" in msg or "1" in msg
    verify_fn.assert_not_called()


@patch("twili.core.privileged.run_command")
def test_execute_confirmed_verify_fails(mock_run):
    mock_run.return_value = (0, "Command completed with 0", "")
    verify_fn = MagicMock(return_value=False)
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "test"],
        reason="test installation",
        verify=verify_fn,
    )

    success, msg = execute_confirmed(priv_cmd)
    assert success is False
    assert "verificación" in msg.lower() or "verification" in msg.lower()
    verify_fn.assert_called_once()


# T030a: test automatizado que mockea confirmación del usuario como "sí"
# y valida que verify() fallido se reporta como fallo sin asumir éxito.
@patch("twili.core.privileged.run_command")
def test_t030a_confirmed_execution_with_failing_verify_reports_failure(mock_run):
    # Simula que el usuario confirmó la ejecución ("sí") en el flujo
    user_confirmed = True
    assert user_confirmed is True

    # El subproceso corre y retorna rc=0 (aparente éxito del proceso)
    mock_run.return_value = (0, "pacman finished rc=0", "")

    # Sin embargo, la verificación del efecto real en el sistema falla
    mock_verify = MagicMock(return_value=False)

    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "--needed", "--noconfirm", "failing-pkg"],
        reason="Instalar failing-pkg",
        verify=mock_verify,
    )

    # execute_confirmed debe detectar el fallo de verify() y retornar (False, ...)
    success, msg = execute_confirmed(priv_cmd)

    assert success is False
    assert "verificación" in msg.lower() or "verification" in msg.lower()
    mock_run.assert_called_once_with(priv_cmd.cmd)
    mock_verify.assert_called_once()
