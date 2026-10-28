import json
from pathlib import Path
from unittest.mock import MagicMock, patch

import pytest
from typer.testing import CliRunner

from twili.cli import app
from twili.core.config import Manifest
from twili.modules.delta import DeltaSet, StateRecord


runner = CliRunner()


def test_install_verify_only_no_side_effects(tmp_path):
    # Mocking manifest parsing and state
    manifest = Manifest(
        packages_pacman={"hyprland": "latest", "uninstalled-pkg": "latest"},
        packages_aur={"skwd-wall": "latest"},
        services_user={"twili-shell.service": {"enabled": True, "active": True}},
    )
    manifest.dotfiles = {"hyprland": {"source": "src/hyprland/files", "target": "$XDG_CONFIG_HOME/hypr"}}

    with patch("twili.cli.parse_manifest", return_value=manifest), \
         patch("twili.cli.get_repo_root", return_value=tmp_path), \
         patch("pathlib.Path.exists", return_value=True), \
         patch("twili.core.state.is_package_installed", side_effect=lambda p: p != "uninstalled-pkg"), \
         patch("twili.modules.packages.is_package_installed", side_effect=lambda p: p != "uninstalled-pkg"), \
         patch("twili.cli.ensure_sudo_session") as mock_sudo, \
         patch("twili.cli.handle_privileged_command") as mock_priv, \
         patch("twili.cli.apply_dotfiles") as mock_dotfiles, \
         patch("twili.cli.apply_services") as mock_services, \
         patch("twili.cli.save_state_record") as mock_save:

        result = runner.invoke(app, ["install", "--verify-only"])

        assert result.exit_code == 0
        mock_sudo.assert_not_called()
        mock_priv.assert_not_called()
        mock_dotfiles.assert_not_called()
        mock_services.assert_not_called()
        mock_save.assert_not_called()

        assert "uninstalled-pkg" in result.stdout
        assert "Plan de verificación" in result.stdout or "VERIFICACIÓN" in result.stdout or "verify-only" in result.stdout


def test_install_verify_only_json(tmp_path):
    manifest = Manifest(
        packages_pacman={"hyprland": "latest", "test-pkg": "latest"},
        packages_aur={},
        services_user={"test.service": {"enabled": True}},
    )
    manifest.dotfiles = {"test": {"source": "src/test", "target": "$XDG_CONFIG_HOME/test"}}

    with patch("twili.cli.parse_manifest", return_value=manifest), \
         patch("twili.cli.get_repo_root", return_value=tmp_path), \
         patch("pathlib.Path.exists", return_value=True), \
         patch("twili.core.state.is_package_installed", return_value=False), \
         patch("twili.modules.packages.is_package_installed", return_value=False), \
         patch("twili.cli.ensure_sudo_session") as mock_sudo:

        result = runner.invoke(app, ["install", "--verify-only", "--json"])

        assert result.exit_code == 0
        mock_sudo.assert_not_called()

        data = json.loads(result.stdout)
        assert data["action"] == "install"
        assert "test-pkg" in data["packages"]["pacman_to_install"]
        assert "test.service" in data["services"]["to_apply"]
        assert len(data["privileged_commands"]) > 0


def test_update_verify_only_no_side_effects(tmp_path):
    manifest = Manifest(
        packages_pacman={"hyprland": "latest", "new-pkg": "latest"},
        packages_aur={},
        services_user={},
    )
    fake_delta = DeltaSet(
        new_pacman=["new-pkg"],
        removed_pacman=[],
        new_aur=[],
        removed_aur=[],
        new_services=[],
        removed_services=[],
        modified_dotfiles={"$XDG_CONFIG_HOME/test": "src/test"},
        removed_dotfiles=[],
    )

    with patch("twili.cli.parse_manifest", return_value=manifest), \
         patch("twili.cli.get_repo_root", return_value=tmp_path), \
         patch("pathlib.Path.exists", return_value=True), \
         patch("twili.cli.compute_delta", return_value=fake_delta), \
         patch("twili.cli.ensure_sudo_session") as mock_sudo, \
         patch("twili.cli.handle_privileged_command") as mock_priv, \
         patch("twili.cli.apply_dotfiles") as mock_dotfiles, \
         patch("twili.cli.save_state_record") as mock_save:

        result = runner.invoke(app, ["update", "--verify-only"])

        assert result.exit_code == 0
        mock_sudo.assert_not_called()
        mock_priv.assert_not_called()
        mock_dotfiles.assert_not_called()
        mock_save.assert_not_called()

        assert "new-pkg" in result.stdout


def test_update_verify_only_json(tmp_path):
    manifest = Manifest(
        packages_pacman={"hyprland": "latest"},
        packages_aur={},
        services_user={},
    )
    fake_delta = DeltaSet(
        new_pacman=["pkg-x"],
        removed_pacman=[],
        new_aur=[],
        removed_aur=[],
        new_services=[],
        removed_services=[],
        modified_dotfiles={},
        removed_dotfiles=[],
    )

    with patch("twili.cli.parse_manifest", return_value=manifest), \
         patch("twili.cli.get_repo_root", return_value=tmp_path), \
         patch("pathlib.Path.exists", return_value=True), \
         patch("twili.cli.compute_delta", return_value=fake_delta), \
         patch("twili.cli.ensure_sudo_session") as mock_sudo:

        result = runner.invoke(app, ["update", "--verify-only", "--json"])

        assert result.exit_code == 0
        mock_sudo.assert_not_called()

        data = json.loads(result.stdout)
        assert data["action"] == "update"
        assert data["has_changes"] is True
        assert "pkg-x" in data["packages"]["new_pacman"]
        assert len(data["privileged_commands"]) > 0


def test_verify_only_missing_manifest(tmp_path):
    with patch("twili.cli.get_repo_root", return_value=tmp_path):
        result = runner.invoke(app, ["install", "nonexistent.toml", "--verify-only"])
        assert result.exit_code == 1

        result_up = runner.invoke(app, ["update", "nonexistent.toml", "--verify-only"])
        assert result_up.exit_code == 1

