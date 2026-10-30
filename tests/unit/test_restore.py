from pathlib import Path
from unittest.mock import MagicMock, patch

from twili.core.privileged import PrivilegedCommand, build_snapshot_restore
from twili.core.state import (
    SudoAuthenticationRequiredError,
    get_default_subvolume,
    is_default_subvolume,
)
from twili.modules.snapshots import restore_snapshot
import pytest


# ---------------------------------------------------------------------------
# Phase 1: Tests explícitos para primitivas preexistentes de Feature 001 (T002)
# ---------------------------------------------------------------------------

@patch("twili.core.state.run_command")
def test_get_default_subvolume_success(mock_run):
    mock_run.return_value = (0, "ID 256 gen 10 top level 5 path @\n", "")
    assert get_default_subvolume("/") == "ID 256 gen 10 top level 5 path @"
    mock_run.assert_called_once_with(["sudo", "-n", "btrfs", "subvolume", "get-default", "/"])


@patch("twili.core.state.run_command")
def test_get_default_subvolume_missing_sudo_credentials_raises(mock_run):
    mock_run.return_value = (1, "", "sudo: a password is required\n")
    with pytest.raises(SudoAuthenticationRequiredError) as exc_info:
        get_default_subvolume("/")
    assert "Faltan credenciales de sudo" in str(exc_info.value)
    assert "sudo -v" in str(exc_info.value)
    mock_run.assert_called_once_with(["sudo", "-n", "btrfs", "subvolume", "get-default", "/"])


@patch("twili.core.state.run_command")
def test_get_default_subvolume_failure(mock_run):
    mock_run.return_value = (1, "", "ERROR: not a btrfs filesystem\n")
    assert get_default_subvolume("/") is None
    mock_run.assert_called_once_with(["sudo", "-n", "btrfs", "subvolume", "get-default", "/"])


@patch("twili.core.state.get_default_subvolume")
def test_is_default_subvolume_missing_sudo_credentials_propagates(mock_get_default):
    mock_get_default.side_effect = SudoAuthenticationRequiredError(
        "Faltan credenciales de sudo en esta terminal. Ejecuta 'sudo -v' aquí y confirma de nuevo."
    )
    with pytest.raises(SudoAuthenticationRequiredError):
        is_default_subvolume("pre_update_20260925", "/")


@patch("twili.core.state.get_default_subvolume")
def test_is_default_subvolume_match(mock_get_default):
    mock_get_default.return_value = "ID 300 gen 123 top level 5 path .snapshots/pre_update_20260925"
    assert is_default_subvolume("pre_update_20260925", "/") is True
    mock_get_default.assert_called_once_with("/")


@patch("twili.core.state.get_default_subvolume")
def test_is_default_subvolume_mismatch(mock_get_default):
    mock_get_default.return_value = "ID 256 gen 10 top level 5 path @"
    assert is_default_subvolume("pre_update_20260925", "/") is False


@patch("twili.core.state.get_default_subvolume")
def test_is_default_subvolume_when_none(mock_get_default):
    mock_get_default.return_value = None
    assert is_default_subvolume("pre_update_20260925", "/") is False


@patch("twili.core.state.is_default_subvolume")
def test_build_snapshot_restore_verify_callable_exercised(mock_is_default):
    snapshot_id = "pre_update_test_123"
    cmd = build_snapshot_restore(snapshot_id)
    assert isinstance(cmd, PrivilegedCommand)
    assert cmd.cmd == ["sudo", "btrfs", "subvolume", "set-default", f"/.snapshots/{snapshot_id}"]
    assert callable(cmd.verify)

    # Ejercitar verificación exitosa
    mock_is_default.return_value = True
    assert cmd.verify() is True
    mock_is_default.assert_called_with(snapshot_id, "/")

    # Ejercitar verificación fallida
    mock_is_default.return_value = False
    assert cmd.verify() is False


@patch("twili.core.state.is_default_subvolume")
def test_restore_snapshot_module_wrapper_exercised(mock_is_default):
    snapshot_id = "pre_update_test_456"
    cmd = restore_snapshot(snapshot_id)
    assert isinstance(cmd, PrivilegedCommand)
    assert cmd.cmd == ["sudo", "btrfs", "subvolume", "set-default", f"/.snapshots/{snapshot_id}"]

    mock_is_default.return_value = True
    assert cmd.verify() is True
    mock_is_default.assert_called_with(snapshot_id, "/")


# ---------------------------------------------------------------------------
# Phase 2: Tests para descubrimiento y selección de snapshots (T005)
# ---------------------------------------------------------------------------

from twili.modules.restore import (
    SnapshotInfo,
    find_latest_pre_update_snapshot,
    list_available_snapshots,
)


def test_list_available_snapshots_nonexistent_dir(tmp_path: Path):
    non_existent = tmp_path / "does_not_exist"
    assert list_available_snapshots(non_existent) == []


def test_list_available_snapshots_empty_dir(tmp_path: Path):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    assert list_available_snapshots(snapshots_dir) == []


def test_list_available_snapshots_sorting_and_typing(tmp_path: Path):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()

    s1 = snapshots_dir / "pre_update_20260920"
    s1.mkdir()
    import os, time
    os.utime(s1, (time.time() - 100, time.time() - 100))

    s2 = snapshots_dir / "pre_restore_20260922"
    s2.mkdir()
    os.utime(s2, (time.time() - 50, time.time() - 50))

    s3 = snapshots_dir / "pre_update_20260925"
    s3.mkdir()
    os.utime(s3, (time.time(), time.time()))

    s4 = snapshots_dir / "custom_snap"
    s4.mkdir()
    os.utime(s4, (time.time() - 10, time.time() - 10))

    snapshots = list_available_snapshots(snapshots_dir)
    assert len(snapshots) == 4
    # Most recent first
    assert snapshots[0].snapshot_id == "pre_update_20260925"
    assert snapshots[0].snapshot_type == "pre_update"
    assert snapshots[1].snapshot_id == "custom_snap"
    assert snapshots[1].snapshot_type == "unknown"
    assert snapshots[2].snapshot_id == "pre_restore_20260922"
    assert snapshots[2].snapshot_type == "pre_restore"


def test_find_latest_pre_update_snapshot(tmp_path: Path):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()

    # Case: empty
    assert find_latest_pre_update_snapshot(snapshots_dir) is None

    # Case: only non-pre_update
    s_other = snapshots_dir / "manual_backup"
    s_other.mkdir()
    candidate = find_latest_pre_update_snapshot(snapshots_dir)
    assert candidate is not None
    assert candidate.snapshot_id == "manual_backup"
    assert candidate.snapshot_type == "manual"

    # Case: pre_update exists
    import os, time
    s_pre = snapshots_dir / "pre_update_newest"
    s_pre.mkdir()
    os.utime(s_pre, (time.time() + 10, time.time() + 10))

    candidate2 = find_latest_pre_update_snapshot(snapshots_dir)
    assert candidate2 is not None
    assert candidate2.snapshot_id == "pre_update_newest"
    assert candidate2.snapshot_type == "pre_update"


# ---------------------------------------------------------------------------
# Phase 3: Tests para User Story 1 - Restauración Guiada (T006)
# ---------------------------------------------------------------------------

from twili.modules.restore import execute_restore


def test_execute_restore_no_snapshots(tmp_path: Path, capsys):
    empty_dir = tmp_path / ".snapshots"
    empty_dir.mkdir()

    code = execute_restore(snapshot_id=None, base_path=empty_dir)
    assert code == 1
    captured = capsys.readouterr()
    assert "No se encontraron snapshots" in captured.out or "No se encontraron snapshots" in captured.err


def test_execute_restore_suggested_user_declines(tmp_path: Path, capsys):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    s = snapshots_dir / "pre_update_20260925"
    s.mkdir()

    # Usuario responde 'n'
    code = execute_restore(
        snapshot_id=None,
        base_path=snapshots_dir,
        confirm_fn=lambda prompt: False,
    )
    assert code == 0
    captured = capsys.readouterr()
    assert "pre_update_20260925" in captured.out
    assert "cancelada" in captured.out.lower()


@patch("twili.modules.restore.handle_privileged_command")
def test_execute_restore_suggested_user_accepts(mock_handle, tmp_path: Path, capsys):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    s = snapshots_dir / "pre_update_20260925"
    s.mkdir()

    mock_handle.return_value = True

    # Usuario responde 'y' a la confirmación de restore
    code = execute_restore(
        snapshot_id=None,
        base_path=snapshots_dir,
        confirm_fn=lambda prompt: True,
    )
    assert code == 0
    captured = capsys.readouterr()
    assert "pre_update_20260925" in captured.out
    # Doble red de seguridad: snapshot de seguridad previo + restauracion
    assert mock_handle.call_count == 2


# ---------------------------------------------------------------------------
# Phase 4: Tests para User Story 2 - Snapshot Específico (T010)
# ---------------------------------------------------------------------------

def test_execute_restore_explicit_nonexistent(tmp_path: Path, capsys):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()

    code = execute_restore(snapshot_id="inexistent_123", base_path=snapshots_dir)
    assert code == 1
    captured = capsys.readouterr()
    assert "no existe o no es accesible" in captured.out or "no existe o no es accesible" in captured.err


def test_execute_restore_explicit_user_declines(tmp_path: Path, capsys):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    s = snapshots_dir / "target_snapshot"
    s.mkdir()

    code = execute_restore(
        snapshot_id="target_snapshot",
        base_path=snapshots_dir,
        confirm_fn=lambda prompt: False,
    )
    assert code == 0
    captured = capsys.readouterr()
    assert "cancelada" in captured.out.lower()


@patch("twili.modules.restore.handle_privileged_command")
def test_execute_restore_explicit_user_accepts(mock_handle, tmp_path: Path, capsys):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    s = snapshots_dir / "target_snapshot"
    s.mkdir()

    mock_handle.return_value = True

    code = execute_restore(
        snapshot_id="target_snapshot",
        base_path=snapshots_dir,
        confirm_fn=lambda prompt: True,
    )
    assert code == 0
    captured = capsys.readouterr()
    assert "target_snapshot" in captured.out
    assert mock_handle.call_count == 2


# ---------------------------------------------------------------------------
# Phase 5: Tests para User Story 3 - Doble Red de Seguridad (T013)
# ---------------------------------------------------------------------------

@patch("twili.modules.restore.restore_snapshot")
@patch("twili.modules.restore.create_snapshot")
def test_safety_snapshot_failure_aborts_immediately(mock_create, mock_restore, tmp_path: Path):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    s = snapshots_dir / "target_snapshot"
    s.mkdir()

    safety_cmd = MagicMock()
    mock_create.return_value = safety_cmd

    # Handler falla en el safety snapshot (retorna False)
    handler = MagicMock(return_value=False)

    code = execute_restore(
        snapshot_id="target_snapshot",
        base_path=snapshots_dir,
        confirm_fn=lambda prompt: True,
        privileged_handler=handler,
    )

    assert code == 1
    mock_create.assert_called_once()
    safety_name_arg = mock_create.call_args[0][0]
    assert safety_name_arg.startswith("pre_restore_")

    # CRÍTICO: restore_snapshot NUNCA debe ejecutarse si falló el safety snapshot
    mock_restore.assert_not_called()


@patch("twili.modules.restore.restore_snapshot")
@patch("twili.modules.restore.create_snapshot")
def test_safety_snapshot_success_proceeds_to_restore(mock_create, mock_restore, tmp_path: Path):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    s = snapshots_dir / "target_snapshot"
    s.mkdir()

    safety_cmd = MagicMock()
    restore_cmd = MagicMock()
    mock_create.return_value = safety_cmd
    mock_restore.return_value = restore_cmd

    # Handler tiene éxito en ambos
    handler = MagicMock(return_value=True)

    code = execute_restore(
        snapshot_id="target_snapshot",
        base_path=snapshots_dir,
        confirm_fn=lambda prompt: True,
        privileged_handler=handler,
    )

    assert code == 0
    mock_create.assert_called_once()
    mock_restore.assert_called_once_with("target_snapshot", base_path=str(snapshots_dir))
    assert handler.call_count == 2


# ---------------------------------------------------------------------------
# Phase 6: Tests para User Story 4 - Logging Estructurado (T015)
# ---------------------------------------------------------------------------

@patch("twili.modules.restore.log_operation")
def test_restore_logging_on_success(mock_log, tmp_path: Path):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    s = snapshots_dir / "target_snapshot"
    s.mkdir()

    handler = MagicMock(return_value=True)

    code = execute_restore(
        snapshot_id="target_snapshot",
        base_path=snapshots_dir,
        confirm_fn=lambda prompt: True,
        privileged_handler=handler,
    )

    assert code == 0
    mock_log.assert_called_once()
    log_entry = mock_log.call_args[0][0]
    assert log_entry.command == "restore"
    assert log_entry.status == "SUCCESS"
    assert log_entry.duration_sec >= 0.0
    assert log_entry.details["target_snapshot"] == "target_snapshot"
    assert log_entry.details["safety_snapshot"].startswith("pre_restore_")
    assert log_entry.details["mode"] == "explicit"


@patch("twili.modules.restore.log_operation")
def test_restore_logging_on_safety_failure(mock_log, tmp_path: Path):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    s = snapshots_dir / "target_snapshot"
    s.mkdir()

    handler = MagicMock(return_value=False)

    code = execute_restore(
        snapshot_id="target_snapshot",
        base_path=snapshots_dir,
        confirm_fn=lambda prompt: True,
        privileged_handler=handler,
    )

    assert code == 1
    mock_log.assert_called_once()
    log_entry = mock_log.call_args[0][0]
    assert log_entry.command == "restore"
    assert log_entry.status == "FAILED"
    assert "Fallo en creación" in log_entry.details["error"]


@patch("twili.modules.restore.log_operation")
def test_restore_logging_on_target_failure(mock_log, tmp_path: Path):
    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    s = snapshots_dir / "target_snapshot"
    s.mkdir()

    # Safety succeeds, target fails
    handler = MagicMock(side_effect=[True, False])

    code = execute_restore(
        snapshot_id="target_snapshot",
        base_path=snapshots_dir,
        confirm_fn=lambda prompt: True,
        privileged_handler=handler,
    )

    assert code == 1
    mock_log.assert_called_once()
    log_entry = mock_log.call_args[0][0]
    assert log_entry.command == "restore"
    assert log_entry.status == "FAILED"
    assert "restore_snapshot" in log_entry.details["error"]


# ---------------------------------------------------------------------------
# Phase 7: Tests para manejo de credenciales sudo en verificación (FR-010 / Principio IV)
# ---------------------------------------------------------------------------

from twili.modules.restore import handle_privileged_command


@patch("twili.core.privileged.run_interactive_command", return_value=0)
@patch("twili.core.privileged.verify_confirmed")
def test_handle_privileged_command_success(mock_verify, mock_interactive, capsys):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "btrfs", "subvolume", "set-default", "/.snapshots/snap1"],
        reason="Restaurar snapshot",
        verify=lambda: True,
    )
    mock_verify.return_value = (True, "Verificación exitosa: efecto real detectado")

    success = handle_privileged_command(priv_cmd)
    assert success is True
    mock_interactive.assert_called_once_with(priv_cmd.cmd)
    assert mock_verify.call_count == 1
    captured = capsys.readouterr()
    assert "✓" in captured.out


@patch("twili.core.privileged.run_interactive_command", return_value=1)
@patch("twili.core.privileged.verify_confirmed")
def test_handle_privileged_command_interactive_declined(mock_verify, mock_interactive, capsys):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "btrfs", "subvolume", "set-default", "/.snapshots/snap1"],
        reason="Restaurar snapshot",
        verify=lambda: True,
    )

    success = handle_privileged_command(priv_cmd)
    assert success is False
    mock_interactive.assert_called_once_with(priv_cmd.cmd)
    assert mock_verify.call_count == 0
    captured = capsys.readouterr()
    assert "falló" in captured.out.lower()


@patch("twili.core.privileged.run_interactive_command", return_value=0)
@patch("twili.core.privileged.verify_confirmed")
def test_handle_privileged_command_effect_not_detected_fails(mock_verify, mock_interactive, capsys):
    priv_cmd = PrivilegedCommand(
        cmd=["sudo", "btrfs", "subvolume", "set-default", "/.snapshots/snap1"],
        reason="Restaurar snapshot",
        verify=lambda: True,
    )
    mock_verify.return_value = (False, "La verificación falló: el efecto esperado no se detectó tras la ejecución")

    success = handle_privileged_command(priv_cmd)
    assert success is False
    mock_interactive.assert_called_once_with(priv_cmd.cmd)
    assert mock_verify.call_count == 1
    captured = capsys.readouterr()
    assert "fallo en verificación" in captured.out.lower()


def test_restore_uses_interactive_privileged_execution(tmp_path: Path):
    from twili.modules.restore import execute_restore

    snapshots_dir = tmp_path / ".snapshots"
    snapshots_dir.mkdir()
    s = snapshots_dir / "target_snapshot"
    s.mkdir()

    with patch("twili.core.privileged.run_interactive_command", return_value=0) as mock_interactive, \
         patch("twili.core.privileged.verify_confirmed", return_value=(True, "Success")):
        code = execute_restore(
            snapshot_id="target_snapshot",
            base_path=snapshots_dir,
            confirm_fn=lambda prompt: True,
        )
        assert code == 0
        # safety snapshot + restore = 2 comandos interactivos exactos
        assert mock_interactive.call_count == 2







