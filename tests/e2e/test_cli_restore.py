from pathlib import Path
from unittest.mock import patch

from typer.testing import CliRunner

from twili.cli import app

runner = CliRunner()


def test_cli_restore_help():
    result = runner.invoke(app, ["restore", "--help"])
    assert result.exit_code == 0
    assert "restaur" in result.output.lower() or "snapshot" in result.output.lower()


@patch("twili.modules.restore.list_available_snapshots")
def test_cli_restore_no_snapshots(mock_list):
    mock_list.return_value = []
    result = runner.invoke(app, ["restore"])
    assert result.exit_code == 1
    assert "no se encontraron snapshots" in result.output.lower()


@patch("twili.modules.restore.list_available_snapshots")
def test_cli_restore_user_cancels(mock_list, tmp_path: Path):
    from datetime import datetime
    from twili.modules.restore import SnapshotInfo

    mock_list.return_value = [
        SnapshotInfo(
            snapshot_id="pre_update_20260925",
            path=tmp_path / "pre_update_20260925",
            snapshot_type="pre_update",
            created_at=datetime(2026, 9, 25, 14, 30, 0),
        )
    ]

    # Input 'n' to the confirmation prompt
    result = runner.invoke(app, ["restore"], input="n\n")
    assert result.exit_code == 0
    assert "pre_update_20260925" in result.output
    assert "cancelada" in result.output.lower()


def test_cli_restore_explicit_nonexistent(tmp_path: Path):
    with patch("twili.modules.restore.Path", return_value=tmp_path):
        result = runner.invoke(app, ["restore", "ghost_snap_123"])
        assert result.exit_code == 1
        assert "no existe o no es accesible" in result.output.lower()


@patch("twili.modules.restore.handle_privileged_command", return_value=True)
def test_cli_restore_explicit_success(mock_handle, tmp_path: Path):
    snap_dir = tmp_path / "valid_snap"
    snap_dir.mkdir()

    # Patchear Path("/.snapshots") para que resuelva a tmp_path
    with patch("twili.modules.restore.execute_restore") as mock_exec:
        mock_exec.return_value = 0
        result = runner.invoke(app, ["restore", "valid_snap"])
        assert result.exit_code == 0
        mock_exec.assert_called_once_with("valid_snap")


def test_cli_restore_with_custom_options(tmp_path: Path):
    custom_snap_dir = tmp_path / "custom_snapshots"
    custom_snap_dir.mkdir()
    custom_subvol = tmp_path / "custom_subvol"
    custom_subvol.mkdir()

    with patch("twili.modules.restore.execute_restore", return_value=0) as mock_exec:
        result = runner.invoke(
            app,
            [
                "restore",
                "--snapshots-dir",
                str(custom_snap_dir),
                "--subvol-path",
                str(custom_subvol),
            ],
        )
        assert result.exit_code == 0
        mock_exec.assert_called_once_with(
            None,
            base_path=custom_snap_dir,
            subvol_path=custom_subvol,
        )

