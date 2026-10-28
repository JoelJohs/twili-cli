from pathlib import Path
from unittest.mock import MagicMock, patch

from twili.core import privileged
from twili.core.privileged import (
    PrivilegedCommand,
    build_aur_install,
    build_pacman_install,
    build_snapshot_create,
    build_snapshot_restore,
    verify_confirmed,
)


def test_privileged_module_has_no_run_command():
    """Test estructural: privileged.py NUNCA debe ejecutar subprocesos."""
    assert not hasattr(privileged, "run_command"), (
        "El módulo privileged no debe importar ni definir run_command (Opción 2: verify-only)"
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
    assert "paru solicitará sudo internamente" in cmd.reason.lower()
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
    assert f"/.snapshots/{snapshot_id}" in cmd.cmd
    assert cmd.reason != ""
    assert callable(cmd.verify)


def test_verify_confirmed_success():
    verify_fn = MagicMock(return_value=True)
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "test"],
        reason="test installation",
        verify=verify_fn,
    )

    success, msg = verify_confirmed(priv_cmd)
    assert success is True
    assert "exitosa" in msg.lower() or "detectado" in msg.lower() or "success" in msg.lower()
    verify_fn.assert_called_once()


def test_verify_confirmed_verify_fails():
    verify_fn = MagicMock(return_value=False)
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "test"],
        reason="test installation",
        verify=verify_fn,
    )

    success, msg = verify_confirmed(priv_cmd)
    assert success is False
    assert "verificación" in msg.lower() or "verification" in msg.lower()
    verify_fn.assert_called_once()


# T030a: usuario confirma que ya lo corrió en otra terminal, verify() falla
# y verify_confirmed reporta el fallo sin asumir éxito.
def test_t030a_confirmed_execution_with_failing_verify_reports_failure():
    # Simula que el usuario confirmó que ya ejecutó el comando en otra terminal
    user_confirmed = True
    assert user_confirmed is True

    # La verificación del efecto real en el sistema falla
    mock_verify = MagicMock(return_value=False)

    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "--needed", "--noconfirm", "failing-pkg"],
        reason="Instalar failing-pkg",
        verify=mock_verify,
    )

    success, msg = verify_confirmed(priv_cmd)

    assert success is False
    assert "verificación" in msg.lower() or "verification" in msg.lower()
    mock_verify.assert_called_once()


def test_handle_privileged_command_interactive_execution_success():
    from twili.core.privileged import handle_privileged_command

    mock_verify = MagicMock(return_value=True)
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "demo"],
        reason="Instalar demo",
        verify=mock_verify,
    )

    with patch("twili.core.privileged.run_interactive_command", return_value=0) as mock_interactive:
        result = handle_privileged_command(priv_cmd)
        assert result is True
        mock_interactive.assert_called_once_with(["sudo", "pacman", "-S", "demo"])
        mock_verify.assert_called_once()


def test_handle_privileged_command_interactive_execution_failure_aborts():
    from twili.core.privileged import handle_privileged_command

    mock_verify = MagicMock(return_value=True)
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "demo"],
        reason="Instalar demo",
        verify=mock_verify,
    )

    with patch("twili.core.privileged.run_interactive_command", return_value=1) as mock_interactive:
        result = handle_privileged_command(priv_cmd)
        assert result is False
        mock_interactive.assert_called_once_with(["sudo", "pacman", "-S", "demo"])
        mock_verify.assert_not_called()


def test_ensure_sudo_session_success():
    from twili.core.privileged import ensure_sudo_session

    with patch("twili.core.privileged.run_interactive_command", return_value=0) as mock_run:
        assert ensure_sudo_session() is True
        mock_run.assert_called_once_with(["sudo", "-v"])


def test_ensure_sudo_session_failure():
    from twili.core.privileged import ensure_sudo_session

    with patch("twili.core.privileged.run_interactive_command", return_value=1) as mock_run:
        assert ensure_sudo_session() is False
        mock_run.assert_called_once_with(["sudo", "-v"])


def test_execute_privileged_step_success():
    from twili.core.privileged import execute_privileged_step

    mock_verify = MagicMock(return_value=True)
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "pkg"],
        reason="Instalando pkg",
        verify=mock_verify,
    )

    with patch("twili.core.privileged.run_interactive_command", return_value=0) as mock_run:
        ok = execute_privileged_step("Sincronizando paquetes", priv_cmd)
        assert ok is True
        mock_run.assert_called_once_with(priv_cmd.cmd)
        mock_verify.assert_called_once()


def test_execute_privileged_step_failure():
    from twili.core.privileged import execute_privileged_step

    mock_verify = MagicMock(return_value=True)
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "pacman", "-S", "pkg"],
        reason="Instalando pkg",
        verify=mock_verify,
    )

    with patch("twili.core.privileged.run_interactive_command", return_value=1) as mock_run:
        ok = execute_privileged_step("Sincronizando paquetes", priv_cmd)
        assert ok is False
        mock_run.assert_called_once_with(priv_cmd.cmd)
        mock_verify.assert_not_called()



