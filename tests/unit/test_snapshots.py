from twili.core.privileged import PrivilegedCommand
from twili.modules.snapshots import create_snapshot, restore_snapshot


def test_create_snapshot_returns_privileged_command():
    cmd = create_snapshot("pre_update")
    assert isinstance(cmd, PrivilegedCommand)
    assert cmd.cmd == [
        "sudo",
        "btrfs",
        "subvolume",
        "snapshot",
        "/",
        "/.snapshots/pre_update",
    ]
    assert "pre_update" in cmd.reason
    assert callable(cmd.verify)


def test_restore_snapshot_returns_privileged_command():
    cmd = restore_snapshot("snapshot_123")
    assert isinstance(cmd, PrivilegedCommand)
    assert cmd.cmd == [
        "sudo",
        "btrfs",
        "subvolume",
        "set-default",
        "/.snapshots/snapshot_123",
    ]
    assert "snapshot_123" in cmd.reason
    assert callable(cmd.verify)


def test_generate_snapshot_name_with_timestamp():
    from datetime import datetime, timezone
    from twili.modules.snapshots import generate_snapshot_name

    fixed_time = datetime(2026, 10, 28, 10, 30, 45, tzinfo=timezone.utc)
    name = generate_snapshot_name("pre_update", now=fixed_time)
    assert name == "pre_update_20261028_103045"


def test_create_snapshot_default_name_has_timestamp():
    cmd = create_snapshot()
    assert isinstance(cmd, PrivilegedCommand)
    assert len(cmd.cmd) == 6
    assert cmd.cmd[0:5] == ["sudo", "btrfs", "subvolume", "snapshot", "/"]
    dest = cmd.cmd[5]
    assert dest.startswith("/.snapshots/pre_update_")
    # Formato: /.snapshots/pre_update_YYYYMMDD_HHMMSS
    suffix = dest.replace("/.snapshots/pre_update_", "")
    assert len(suffix) == 15  # YYYYMMDD_HHMMSS (8 + 1 + 6)


def test_get_snapshots_to_prune(tmp_path):
    from twili.modules.snapshots import get_snapshots_to_prune

    snaps_dir = tmp_path / ".snapshots"
    snaps_dir.mkdir()

    # Create 7 snapshots
    for i in range(1, 8):
        s = snaps_dir / f"pre_update_2026102{i}_120000"
        s.mkdir()

    # Also a manual snapshot that shouldn't be touched by pre_update prune
    (snaps_dir / "manual_backup").mkdir()

    to_prune = get_snapshots_to_prune(snaps_dir, prefix="pre_update", keep=5)
    # The 2 oldest should be returned: 20261021 and 20261022
    assert len(to_prune) == 2
    assert "pre_update_20261021_120000" in to_prune
    assert "pre_update_20261022_120000" in to_prune
    assert "manual_backup" not in to_prune

