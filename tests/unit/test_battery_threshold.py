"""Unit tests for the battery charge threshold (Historia 9).

These are written RED first. They assert behavior against an injected fake
sysfs tree and state path, never against the real machine, so they can fail
before the implementation exists and cannot pass vacuously.

Contract expected from twili.modules.battery:
    find_threshold_node(sysfs_root: Path) -> Path | None
    set_threshold(value: int, *, sysfs_root: Path, state_path: Path) -> tuple[bool, str]

CLI contract: `twili battery threshold <80|100>` resolves sysfs_root from
$TWILI_SYSFS_POWER_SUPPLY (default /sys/class/power_supply) and persists to
$XDG_STATE_HOME/twili/battery_threshold.json.
"""

import json
from pathlib import Path

from typer.testing import CliRunner

from twili.cli import app
from twili.modules.battery import find_threshold_node, set_threshold

runner = CliRunner()


def make_sysfs(root: Path, *bats: str) -> Path:
    """Creates a fake /sys/class/power_supply tree with the given battery names."""
    ps = root / "class" / "power_supply"
    for bat in bats:
        node = ps / bat / "charge_control_end_threshold"
        node.parent.mkdir(parents=True, exist_ok=True)
        node.write_text("100", encoding="utf-8")
    return ps


# ---------------------------------------------------------------------------
# 1. Discovery of the threshold node must be battery-name agnostic
# ---------------------------------------------------------------------------

def test_find_threshold_node_discovers_any_bat(tmp_path: Path):
    # BAT1 (not BAT0) — hardcoding BAT0 would make this fail
    ps = make_sysfs(tmp_path, "BAT1")
    node = find_threshold_node(ps)
    assert node == ps / "BAT1" / "charge_control_end_threshold"


def test_find_threshold_node_returns_none_without_battery(tmp_path: Path):
    ps = make_sysfs(tmp_path)  # empty power_supply
    assert find_threshold_node(ps) is None


def test_find_threshold_node_ignores_batteries_without_the_node(tmp_path: Path):
    # A battery present but without charge_control_end_threshold is skipped
    ps_root = tmp_path / "class" / "power_supply"
    only = ps_root / "BAT0"
    only.mkdir(parents=True)
    (only / "capacity").write_text("55", encoding="utf-8")
    assert find_threshold_node(ps_root) is None


# ---------------------------------------------------------------------------
# 2. set_threshold validation + write + persistence
# ---------------------------------------------------------------------------

def test_set_threshold_rejects_invalid_values(tmp_path: Path):
    ps = make_sysfs(tmp_path, "BAT0")
    state = tmp_path / "battery_threshold.json"

    for bad in (50, 0, 120, -1, 81):
        ok, msg = set_threshold(bad, sysfs_root=ps, state_path=state)
        assert ok is False, f"set_threshold({bad}) debio rechazarse"
        assert "80" in msg and "100" in msg, "el error debe indicar los valores validos"

    # Nothing written, nothing persisted
    node = ps / "BAT0" / "charge_control_end_threshold"
    assert node.read_text(encoding="utf-8") == "100"
    assert not state.exists()


def test_set_threshold_writes_node_and_persists_state(tmp_path: Path):
    ps = make_sysfs(tmp_path, "BAT0")
    state = tmp_path / "battery_threshold.json"
    node = ps / "BAT0" / "charge_control_end_threshold"

    ok, _msg = set_threshold(80, sysfs_root=ps, state_path=state)
    assert ok is True
    assert node.read_text(encoding="utf-8") == "80"
    assert json.loads(state.read_text(encoding="utf-8"))["threshold"] == 80

    ok, _msg = set_threshold(100, sysfs_root=ps, state_path=state)
    assert ok is True
    assert node.read_text(encoding="utf-8") == "100"
    assert json.loads(state.read_text(encoding="utf-8"))["threshold"] == 100


# ---------------------------------------------------------------------------
# 3. CLI end-to-end (this is what the QuickSettings toggle invokes)
# ---------------------------------------------------------------------------

def test_cli_battery_threshold_writes_valid_and_rejects_invalid(tmp_path, monkeypatch):
    ps = make_sysfs(tmp_path, "BAT0")
    state_home = tmp_path / "state"
    monkeypatch.setenv("TWILI_SYSFS_POWER_SUPPLY", str(ps))
    monkeypatch.setenv("XDG_STATE_HOME", str(state_home))

    # invalid value must be rejected with a descriptive message
    result = runner.invoke(app, ["battery", "threshold", "50"])
    assert result.exit_code != 0
    assert "80" in result.output and "100" in result.output

    # valid value must write the node and persist state
    result = runner.invoke(app, ["battery", "threshold", "80"])
    assert result.exit_code == 0, result.output
    node = ps / "BAT0" / "charge_control_end_threshold"
    assert node.read_text(encoding="utf-8") == "80"
    persisted = json.loads((state_home / "twili" / "battery_threshold.json").read_text(encoding="utf-8"))
    assert persisted["threshold"] == 80


# ---------------------------------------------------------------------------
# 4. Sudo isolation and ownership handling
# ---------------------------------------------------------------------------

def test_set_threshold_adjusts_ownership_when_under_sudo(tmp_path: Path, monkeypatch):
    """When executed under sudo, the state file and new directory must belong to SUDO_USER."""
    import os

    ps = make_sysfs(tmp_path, "BAT0")
    state_dir = tmp_path / "user_state" / "twili"
    state_file = state_dir / "battery_threshold.json"

    chown_calls = []

    def fake_chown(path, uid, gid):
        chown_calls.append((str(path), uid, gid))

    class FakeUserInfo:
        pw_uid = 1000
        pw_gid = 1000
        pw_dir = str(tmp_path / "home" / "testuser")

    monkeypatch.setattr(os, "chown", fake_chown)
    monkeypatch.setattr("twili.modules.battery.get_sudo_user_uid_gid", lambda: (1000, 1000))

    ok, msg = set_threshold(80, sysfs_root=ps, state_path=state_file)
    assert ok is True
    assert state_file.exists()
    assert json.loads(state_file.read_text(encoding="utf-8"))["threshold"] == 80

    # Ensure chown was invoked for parent directory (since it didn't exist) and file
    assert len(chown_calls) >= 1
    paths_chowned = [call[0] for call in chown_calls]
    assert any("battery_threshold_" in p for p in paths_chowned)
    assert any(str(state_dir) in p for p in paths_chowned)


def test_cli_battery_status_reports_current_and_persisted(tmp_path: Path, monkeypatch):
    """CLI battery status must report hardware threshold and persisted value without root permissions."""
    ps = make_sysfs(tmp_path, "BAT0")
    state_home = tmp_path / "state"
    monkeypatch.setenv("TWILI_SYSFS_POWER_SUPPLY", str(ps))
    monkeypatch.setenv("XDG_STATE_HOME", str(state_home))

    # Initial status without persistence
    res = runner.invoke(app, ["battery", "status"])
    assert res.exit_code == 0
    assert "100%" in res.output

    # Change threshold via CLI
    runner.invoke(app, ["battery", "threshold", "80"])

    # Status reflects both hardware and state
    res = runner.invoke(app, ["battery", "status"])
    assert res.exit_code == 0
    assert "80%" in res.output
    assert "BAT0" in res.output

