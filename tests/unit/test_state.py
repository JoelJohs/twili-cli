from unittest.mock import patch

from twili.core.state import is_package_installed


@patch("twili.core.state.run_command")
def test_is_package_installed_true(mock_run):
    mock_run.return_value = (0, "hyprland\n", "")
    assert is_package_installed("hyprland") is True
    mock_run.assert_called_once_with(["pacman", "-Qq", "hyprland"])

@patch("twili.core.state.run_command")
def test_is_package_installed_false(mock_run):
    mock_run.return_value = (1, "", "error: package 'nonexistent' was not found\n")
    assert is_package_installed("nonexistent") is False
    mock_run.assert_called_once_with(["pacman", "-Qq", "nonexistent"])
