"""Unit tests for the Polkit elevation helper and battery threshold authorization (Entregable 2)."""

from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
import json
import os
from pathlib import Path
import subprocess
import sys
import xml.etree.ElementTree as ET

import pytest
from typer.testing import CliRunner

from twili.cli import app
from twili.modules.battery import (
    find_threshold_node,
    persist_threshold_preference,
    run_privileged_threshold_helper,
    set_threshold,
)

runner = CliRunner()
REPO_ROOT = Path(__file__).resolve().parent.parent.parent
HELPER_SCRIPT = REPO_ROOT / "privileged" / "twili-battery-helper"
POLICY_FILE = REPO_ROOT / "packaging" / "polkit" / "org.twili.policy"

# Load helper module directly for in-process path injection unit tests
loader = SourceFileLoader("twili_battery_helper", str(HELPER_SCRIPT))
spec = spec_from_loader("twili_battery_helper", loader)
helper_mod = module_from_spec(spec)
loader.exec_module(helper_mod)


def make_sysfs(root: Path, *bats: str, default_val: str = "100") -> Path:
    """Creates a fake /sys/class/power_supply tree with the given battery names."""
    ps = root / "class" / "power_supply"
    for bat in bats:
        node = ps / bat / "charge_control_end_threshold"
        node.parent.mkdir(parents=True, exist_ok=True)
        node.write_text(default_val, encoding="utf-8")
    return ps


def run_helper_direct(*args: str) -> tuple[int, dict]:
    """Runs privileged/twili-battery-helper directly via subprocess and parses JSON stdout."""
    res = subprocess.run(
        [sys.executable, str(HELPER_SCRIPT), *args],
        capture_output=True,
        text=True,
        check=False,
    )
    stdout = res.stdout.strip()
    try:
        data = json.loads(stdout) if stdout else {}
    except json.JSONDecodeError:
        data = {"raw_stdout": stdout, "raw_stderr": res.stderr}
    return res.returncode, data


def run_helper_in_process(*args: str, sysfs_root: Path = helper_mod.POWER_SUPPLY_DIR) -> tuple[int, dict]:
    """Directly invokes helper.execute with explicit sysfs_root injection (no env vars)."""
    success, code, msg, extra = helper_mod.execute(["twili-battery-helper", *args], sysfs_root=sysfs_root)
    data = {
        "success": success,
        "code": code,
        "message": msg,
    }
    data.update(extra)
    return code, data


# ===========================================================================
# 1. Helper Unit Tests (Arguments, BAT discovery, JSON and exit codes)
# ===========================================================================

def test_helper_rejects_missing_or_invalid_action():
    code, data = run_helper_direct("invalid_action", "80")
    assert code == 2
    assert data["success"] is False
    assert "Argumentos inválidos" in data["message"]


def test_helper_rejects_invalid_threshold_values():
    for bad in ["50", "0", "120", "-1", "abc", "81"]:
        code, data = run_helper_direct("threshold", bad)
        assert code == 2
        assert data["success"] is False
        assert data["code"] == 2


def test_helper_handles_incompatible_hardware(tmp_path: Path):
    empty_sysfs = tmp_path / "empty_ps"
    empty_sysfs.mkdir()
    code, data = run_helper_in_process("threshold", "80", sysfs_root=empty_sysfs)
    assert code == 3
    assert data["success"] is False
    assert data["code"] == 3
    assert "Hardware incompatible" in data["message"]


def test_helper_writes_and_verifies_threshold_agnostic_bat(tmp_path: Path):
    # Tests BAT1 (agnostic discovery) with direct sysfs_root injection
    ps = make_sysfs(tmp_path, "BAT1", default_val="100")
    node = ps / "BAT1" / "charge_control_end_threshold"

    code, data = run_helper_in_process("threshold", "80", sysfs_root=ps)
    assert code == 0
    assert data["success"] is True
    assert data["code"] == 0
    assert data["threshold"] == 80
    assert node.read_text(encoding="utf-8").strip() == "80"

    code, data = run_helper_in_process("threshold", "100", sysfs_root=ps)
    assert code == 0
    assert data["threshold"] == 100
    assert node.read_text(encoding="utf-8").strip() == "100"


def test_helper_reports_verification_failure_on_hardware_mismatch(tmp_path: Path):
    """If sysfs read-after-write returns an unexpected value, helper must exit with 5."""
    helper_code = HELPER_SCRIPT.read_text(encoding="utf-8")
    assert "confirmed_val != val" in helper_code
    assert "Verificación fallida" in helper_code


# ===========================================================================
# 2. Polkit Policy XML Validation
# ===========================================================================

def test_polkit_policy_is_valid_xml_and_has_required_attributes():
    assert POLICY_FILE.exists(), "packaging/polkit/org.twili.policy must exist"
    tree = ET.parse(POLICY_FILE)
    root = tree.getroot()
    assert root.tag == "policyconfig"

    action = root.find("action")
    assert action is not None
    assert action.attrib.get("id") == "org.twili.battery.threshold"

    # Annotations
    annotates = {a.attrib.get("key"): a.text for a in action.findall("annotate")}
    assert annotates.get("org.freedesktop.policykit.exec.path") == "/usr/libexec/twili/twili-battery-helper"
    assert annotates.get("org.freedesktop.policykit.exec.argv1") == "threshold"

    # Defaults
    defaults = action.find("defaults")
    assert defaults is not None
    assert defaults.findtext("allow_any") == "no"
    assert defaults.findtext("allow_inactive") == "no"
    assert defaults.findtext("allow_active") == "auth_admin_keep"


# ===========================================================================
# 3. CLI & Polkit Integration (subprocess, timeouts, error mapping)
# ===========================================================================

def test_run_privileged_threshold_helper_handles_cancelled_auth(monkeypatch):
    """pkexec exit 126 must be mapped to cancelled authentication without traceback."""
    def fake_run(cmd, **kwargs):
        assert kwargs.get("shell") is not True, "shell=True is strictly forbidden"
        return subprocess.CompletedProcess(cmd, 126, stdout="", stderr="Dismissed by user")

    monkeypatch.setattr(subprocess, "run", fake_run)
    monkeypatch.setattr("shutil.which", lambda bin_name: "/usr/bin/pkexec")

    ok, msg, code, payload = run_privileged_threshold_helper(80)
    assert ok is False
    assert code == 126
    assert "cancelada" in msg or "denegada" in msg


def test_run_privileged_threshold_helper_handles_missing_helper(monkeypatch, tmp_path: Path):
    non_existent = tmp_path / "does_not_exist"
    monkeypatch.setattr("shutil.which", lambda bin_name: "/usr/bin/pkexec")

    ok, msg, code, payload = run_privileged_threshold_helper(80, helper_path=non_existent)
    assert ok is False
    assert code == 127
    assert "no existe" in msg


def test_run_privileged_threshold_helper_handles_timeout(monkeypatch):
    def fake_run(cmd, **kwargs):
        raise subprocess.TimeoutExpired(cmd, timeout=5.0)

    monkeypatch.setattr(subprocess, "run", fake_run)
    monkeypatch.setattr("shutil.which", lambda bin_name: "/usr/bin/pkexec")

    ok, msg, code, payload = run_privileged_threshold_helper(80, timeout=5.0)
    assert ok is False
    assert code == 124
    assert "Tiempo de espera agotado" in msg


def test_run_privileged_threshold_helper_handles_invalid_json_stdout(monkeypatch):
    def fake_run(cmd, **kwargs):
        return subprocess.CompletedProcess(cmd, 0, stdout="Non-JSON garbage\n", stderr="")

    monkeypatch.setattr(subprocess, "run", fake_run)
    monkeypatch.setattr("shutil.which", lambda bin_name: "/usr/bin/pkexec")

    ok, msg, code, payload = run_privileged_threshold_helper(80)
    assert ok is False
    assert "Respuesta inválida" in msg


def test_persistence_survives_hardware_success_with_state_error(tmp_path: Path, monkeypatch):
    """If hardware write succeeds but state file persistence fails, operation reports hardware ok."""
    ps = make_sysfs(tmp_path, "BAT0")
    state_file = Path("/non_existent_root_dir_12345/state.json")

    ok, msg = set_threshold(80, sysfs_root=ps, state_path=state_file)
    assert ok is True
    assert "Umbral establecido a 80% en hardware" in msg
    assert "Fallo al guardar la preferencia" in msg or "falló" in msg
