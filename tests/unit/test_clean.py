import json
from pathlib import Path
from unittest.mock import MagicMock, patch

import pytest
from typer.testing import CliRunner

from twili.cli import app
from twili.core.privileged import PrivilegedCommand
from twili.modules.clean import (
    clean_cache_dir,
    clean_tmp_files,
    find_tmp_files,
    plan_clean,
)


runner = CliRunner()


def test_find_and_clean_tmp_files(tmp_path):
    f1 = tmp_path / "twili_test_1.png"
    f1.write_text("dummy")
    f2 = tmp_path / "twili_lock"
    f2.write_text("lock")
    wall = tmp_path / "twili_current_wall.png"
    wall.write_text("wall image")
    other = tmp_path / "other_app.tmp"
    other.write_text("keep me")

    found = find_tmp_files(pattern="twili*", tmp_dir=tmp_path)
    assert len(found) == 2
    assert f1 in found
    assert f2 in found
    assert wall not in found
    assert other not in found

    # Dry-run does not delete
    dry_cleaned = clean_tmp_files(pattern="twili*", tmp_dir=tmp_path, dry_run=True)
    assert len(dry_cleaned) == 2
    assert f1.exists()
    assert f2.exists()

    # Real execution deletes
    cleaned = clean_tmp_files(pattern="twili*", tmp_dir=tmp_path, dry_run=False)
    assert len(cleaned) == 2
    assert not f1.exists()
    assert not f2.exists()
    assert other.exists()


def test_clean_cache_dir(tmp_path):
    cache_twili = tmp_path / "twili"
    cache_twili.mkdir(parents=True)
    c1 = cache_twili / "palette_cache.json"
    c1.write_text("{}")
    subdir = cache_twili / "thumbs"
    subdir.mkdir()
    c2 = subdir / "thumb.png"
    c2.write_text("thumb")

    # Dry run
    dry_cleaned = clean_cache_dir(cache_dir=cache_twili, dry_run=True)
    assert len(dry_cleaned) == 2
    assert c1.exists()
    assert c2.exists()

    # Real clean
    cleaned = clean_cache_dir(cache_dir=cache_twili, dry_run=False)
    assert len(cleaned) == 2
    assert not c1.exists()
    assert not c2.exists()


def test_plan_clean(tmp_path):
    snap_dir = tmp_path / ".snapshots"
    snap_dir.mkdir()
    for i in range(7):
        (snap_dir / f"pre_update_20261028_10000{i}").mkdir()

    tmp_dir = tmp_path / "tmp"
    tmp_dir.mkdir()
    (tmp_dir / "twili_wall.png").write_text("wall")

    cache_dir = tmp_path / "cache" / "twili"
    cache_dir.mkdir(parents=True)
    (cache_dir / "item.json").write_text("item")

    plan = plan_clean(
        keep_snapshots=5,
        clean_cache=True,
        snapshots_base=snap_dir,
        tmp_dir=tmp_dir,
        cache_dir=cache_dir,
    )

    assert len(plan.snapshots_to_prune) == 2
    assert len(plan.tmp_files) == 1
    assert len(plan.cache_files) == 1
    assert len(plan.privileged_commands) == 2
    assert plan.has_items is True


def test_cli_clean_verify_only(tmp_path):
    tmp_dir = tmp_path / "tmp"
    tmp_dir.mkdir()
    f1 = tmp_dir / "twili_wall.png"
    f1.write_text("wall")

    with patch("twili.modules.clean.find_tmp_files", return_value=[f1]), \
         patch("twili.modules.snapshots.get_snapshots_to_prune", return_value=["pre_update_old1"]), \
         patch("twili.cli.ensure_sudo_session") as mock_sudo, \
         patch("twili.cli.handle_privileged_command") as mock_priv:

        result = runner.invoke(app, ["clean", "--verify-only"])
        assert result.exit_code == 0
        mock_sudo.assert_not_called()
        mock_priv.assert_not_called()
        assert f1.exists()
        assert "pre_update_old1" in result.stdout


def test_cli_clean_json(tmp_path):
    with patch("twili.modules.clean.find_tmp_files", return_value=[Path("/tmp/twili_1.tmp")]), \
         patch("twili.modules.snapshots.get_snapshots_to_prune", return_value=["pre_update_old"]):

        result = runner.invoke(app, ["clean", "--verify-only", "--json"])
        assert result.exit_code == 0
        data = json.loads(result.stdout)
        assert data["action"] == "clean"
        assert "pre_update_old" in data["snapshots_to_prune"]
        assert "/tmp/twili_1.tmp" in data["tmp_files"]


def test_cli_clean_execution(tmp_path):
    tmp_dir = tmp_path / "tmp"
    tmp_dir.mkdir()
    f1 = tmp_dir / "twili_wall.png"
    f1.write_text("wall")

    with patch("twili.modules.clean.find_tmp_files", return_value=[f1]), \
         patch("twili.modules.clean.clean_tmp_files", return_value=[f1]) as mock_clean_tmp, \
         patch("twili.modules.snapshots.get_snapshots_to_prune", return_value=["pre_update_old"]), \
         patch("twili.cli.ensure_sudo_session", return_value=True) as mock_sudo, \
         patch("twili.cli.handle_privileged_command", return_value=True) as mock_priv:

        result = runner.invoke(app, ["clean", "--keep", "3"])
        assert result.exit_code == 0
        mock_sudo.assert_called_once()
        mock_priv.assert_called_once()
        mock_clean_tmp.assert_called_once()
