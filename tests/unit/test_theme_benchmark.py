import pytest
from pathlib import Path
from twili.modules.theme import run_theme_benchmark, BenchmarkReport


def test_theme_benchmark_mocked(tmp_path, monkeypatch):
    monkeypatch.setenv("XDG_STATE_HOME", str(tmp_path / "state"))
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "config"))

    fake_wall = tmp_path / "bench_wall.png"
    fake_wall.write_bytes(b"bench")

    def mock_run_command(cmd):
        return 0, '{"is_dark_mode": true, "colors": {"primary": {"dark": {"color": "#123456"}}}}', ""

    monkeypatch.setattr("twili.modules.theme.run_command", mock_run_command)
    monkeypatch.setattr("twili.modules.theme_reloader.run_command", mock_run_command)

    report = run_theme_benchmark(fake_wall, runs=5)
    assert isinstance(report, BenchmarkReport)
    assert len(report.runs) == 5
    assert report.average_total_sec > 0
    assert report.min_total_sec <= report.average_total_sec <= report.max_total_sec

    for run in report.runs:
        assert run.total_sec > 0
        assert run.duration_matugen_sec >= 0
        assert run.duration_render_sec >= 0
