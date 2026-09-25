import json
from pathlib import Path
from twili.core.logger import OperationLog, log_operation


def test_operation_log_dataclass():
    log = OperationLog(
        timestamp="2026-09-24T12:00:00Z",
        command="update",
        args=["packages.toml"],
        duration_sec=0.123,
        status="SUCCESS",
        details={"changes": ["package1"]},
    )
    assert log.command == "update"
    assert log.duration_sec == 0.123
    assert log.status == "SUCCESS"
    assert log.details == {"changes": ["package1"]}


def test_log_operation_append(tmp_path, monkeypatch):
    log_file = tmp_path / "twili" / "logs" / "twili.log"
    
    log1 = OperationLog(
        timestamp="2026-09-24T12:00:00Z",
        command="install",
        args=["packages.toml"],
        duration_sec=1.5,
        status="SUCCESS",
        details={"installed": ["ripgrep"]},
    )
    log2 = OperationLog(
        timestamp="2026-09-24T12:01:00Z",
        command="update",
        args=["packages.toml"],
        duration_sec=0.2,
        status="FAILED",
        details={"error": "Cancelled by user"},
    )

    log_operation(log1, log_path=log_file)
    log_operation(log2, log_path=log_file)

    assert log_file.is_file()
    lines = log_file.read_text(encoding="utf-8").strip().splitlines()
    assert len(lines) == 2

    entry1 = json.loads(lines[0])
    assert entry1["command"] == "install"
    assert entry1["status"] == "SUCCESS"
    assert entry1["duration_sec"] == 1.5

    entry2 = json.loads(lines[1])
    assert entry2["command"] == "update"
    assert entry2["status"] == "FAILED"
    assert entry2["details"]["error"] == "Cancelled by user"


def test_log_operation_default_path(tmp_path, monkeypatch):
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path / "custom_state"))
    log = OperationLog(
        timestamp="2026-09-24T12:00:00Z",
        command="doctor",
        args=[],
        duration_sec=0.05,
        status="SUCCESS",
        details={},
    )
    log_operation(log)

    expected_path = tmp_path / "custom_state" / "twili" / "logs" / "twili.log"
    assert expected_path.is_file()
    data = json.loads(expected_path.read_text(encoding="utf-8").strip())
    assert data["command"] == "doctor"
