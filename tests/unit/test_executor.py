from unittest.mock import MagicMock, patch

import pytest

from twili.core.executor import run_command


def test_run_command_success():
    with patch("twili.core.executor.subprocess.run") as mock_run:
        mock_result = MagicMock()
        mock_result.returncode = 0
        mock_result.stdout = "output"
        mock_run.return_value = mock_result

        code, out, _err = run_command(["echo", "hello"])
        
        assert code == 0
        assert out == "output"
        mock_run.assert_called_once_with(["echo", "hello"], capture_output=True, text=True, check=False)

def test_run_command_failure():
    with patch("twili.core.executor.subprocess.run") as mock_run:
        mock_result = MagicMock()
        mock_result.returncode = 1
        mock_result.stderr = "error"
        mock_run.return_value = mock_result

        code, _out, err = run_command(["ls", "/nonexistent"])
        
        assert code == 1
        assert err == "error"

def test_run_command_string_forbidden():
    with pytest.raises(TypeError, match="El comando debe ser una lista"):
        run_command("ls -la")


def test_run_interactive_command_success():
    from twili.core.executor import run_interactive_command

    with patch("twili.core.executor.subprocess.run") as mock_run:
        mock_result = MagicMock()
        mock_result.returncode = 0
        mock_run.return_value = mock_result

        code = run_interactive_command(["sudo", "pacman", "-S", "test"])
        assert code == 0
        mock_run.assert_called_once_with(["sudo", "pacman", "-S", "test"], check=False)


def test_run_interactive_command_keyboard_interrupt():
    from twili.core.executor import run_interactive_command

    with patch("twili.core.executor.subprocess.run", side_effect=KeyboardInterrupt):
        code = run_interactive_command(["sudo", "pacman", "-S", "test"])
        assert code == 130


def test_run_interactive_command_string_forbidden():
    from twili.core.executor import run_interactive_command

    with pytest.raises(TypeError, match="El comando debe ser una lista"):
        run_interactive_command("sudo pacman -S test")

