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
        "snapshot_123",
        "/",
    ]
    assert "snapshot_123" in cmd.reason
    assert callable(cmd.verify)
