from pathlib import Path
from unittest.mock import patch

import pytest

from twili.core.config import Manifest
from twili.modules.doctor import (
    DiagnosticCheck,
    DoctorAuditor,
    DoctorReport,
    check_dotfile_symlink,
    check_snapshots_dir,
    is_service_active,
    is_service_enabled,
)


def test_is_service_active():
    with patch("twili.modules.doctor.run_command") as mock_run:
        mock_run.return_value = (0, "active\n", "")
        assert is_service_active("skwd-daemon.service") is True
        mock_run.assert_called_once_with(["systemctl", "--user", "is-active", "skwd-daemon.service"])

    with patch("twili.modules.doctor.run_command") as mock_run:
        mock_run.return_value = (3, "inactive\n", "")
        assert is_service_active("skwd-daemon.service") is False


def test_is_service_enabled():
    with patch("twili.modules.doctor.run_command") as mock_run:
        mock_run.return_value = (0, "enabled\n", "")
        assert is_service_enabled("skwd-daemon.service") is True
        mock_run.assert_called_once_with(["systemctl", "--user", "is-enabled", "skwd-daemon.service"])

    with patch("twili.modules.doctor.run_command") as mock_run:
        mock_run.return_value = (1, "disabled\n", "")
        assert is_service_enabled("skwd-daemon.service") is False


def test_check_dotfile_symlink(tmp_path):
    source = tmp_path / "repo" / "kitty.conf"
    source.parent.mkdir(parents=True)
    source.write_text("font_size 12")

    target = tmp_path / "config" / "kitty.conf"
    target.parent.mkdir(parents=True)
    target.symlink_to(source)

    ok, msg = check_dotfile_symlink(target, source)
    assert ok is True
    assert "OK" in msg

    # Broken symlink
    broken_target = tmp_path / "config" / "broken.conf"
    broken_target.symlink_to(tmp_path / "repo" / "nonexistent.conf")
    ok, msg = check_dotfile_symlink(broken_target, source)
    assert ok is False

    # Not a symlink (regular file)
    reg_file = tmp_path / "config" / "regular.conf"
    reg_file.write_text("regular file")
    ok, msg = check_dotfile_symlink(reg_file, source)
    assert ok is False
    assert "no es un enlace simbólico" in msg


def test_check_snapshots_dir(tmp_path):
    snap_dir = tmp_path / ".snapshots"
    ok, _ = check_snapshots_dir(snap_dir)
    assert ok is False

    snap_dir.mkdir()
    ok, _ = check_snapshots_dir(snap_dir)
    assert ok is True


def test_doctor_auditor_all_healthy(tmp_path):
    manifest = Manifest(
        packages_pacman={"hyprland": "latest"},
        packages_aur={"skwd-wall": "latest"},
        services_user={"skwd-daemon.service": {"enabled": True, "active": True}},
    )

    with patch("twili.modules.doctor.is_package_installed", return_value=True), \
         patch("twili.modules.doctor.is_service_active", return_value=True), \
         patch("twili.modules.doctor.is_service_enabled", return_value=True), \
         patch("twili.modules.doctor.check_snapshots_dir", return_value=(True, "Directorio accesible")):

        auditor = DoctorAuditor()
        report = auditor.audit(manifest)

        assert report.all_ok is True
        assert report.failed_count == 0
        assert report.total_count == 5  # 1 pacman + 1 aur + 2 service (active+enabled) + 1 snapshots


def test_doctor_auditor_with_failures(tmp_path):
    manifest = Manifest(
        packages_pacman={"hyprland": "latest", "missing-pkg": "latest"},
        packages_aur={},
        services_user={"broken.service": {"enabled": True, "active": True}},
    )

    def fake_pkg_installed(pkg):
        return pkg == "hyprland"

    with patch("twili.modules.doctor.is_package_installed", side_effect=fake_pkg_installed), \
         patch("twili.modules.doctor.is_service_active", return_value=False), \
         patch("twili.modules.doctor.is_service_enabled", return_value=True), \
         patch("twili.modules.doctor.check_snapshots_dir", return_value=(False, "No existe /.snapshots")):

        auditor = DoctorAuditor()
        report = auditor.audit(manifest)

        assert report.all_ok is False
        assert report.failed_count == 3  # missing-pkg, broken.service (active), snapshots


def test_doctor_auditor_dotfiles_agnostic_to_cwd(tmp_path, monkeypatch):
    # Simulate a fake repo in fake_repo
    fake_repo = tmp_path / "my_repo"
    fake_repo.mkdir()
    source_file = fake_repo / "src" / "kitty" / "kitty.conf"
    source_file.parent.mkdir(parents=True)
    source_file.write_text("font_size 12")

    # Target symlink
    config_dir = tmp_path / "config" / "kitty"
    config_dir.mkdir(parents=True)
    target_link = config_dir / "kitty.conf"
    target_link.symlink_to(source_file)

    manifest = Manifest()
    manifest.dotfiles = {
        "kitty": {
            "source": "src/kitty/kitty.conf",
            "target": str(target_link),
        }
    }

    # Change CWD to an unrelated directory (like /home/jojo without the repo)
    unrelated_dir = tmp_path / "unrelated"
    unrelated_dir.mkdir()
    monkeypatch.chdir(unrelated_dir)

    with patch("twili.modules.doctor.check_snapshots_dir", return_value=(True, "OK")):
        auditor = DoctorAuditor(repo_root=fake_repo)
        report = auditor.audit(manifest)

        dotfile_check = [c for c in report.checks if c.category == "dotfiles"][0]
        assert dotfile_check.is_ok is True, f"Failed with detail: {dotfile_check.detail}"

