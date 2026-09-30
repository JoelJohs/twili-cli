from pathlib import Path
from unittest.mock import patch

from twili.modules.wallpaper import random_wallpaper, set_wallpaper


def test_set_wallpaper_nonexistent_file(tmp_path):
    non_existent = tmp_path / "does_not_exist.png"
    success, msg = set_wallpaper(non_existent)
    assert success is False
    assert "no existe o no es válida" in msg


def test_set_wallpaper_missing_binary(tmp_path):
    img = tmp_path / "valid.png"
    img.write_text("fake image")

    with patch("shutil.which", return_value=None):
        success, msg = set_wallpaper(img)
        assert success is False
        assert "Binario 'skwd-wall' no encontrado" in msg


def test_set_wallpaper_success(tmp_path):
    img = tmp_path / "valid.png"
    img.write_text("fake image")

    with patch("shutil.which", return_value="/bin/skwd-wall"), \
         patch("twili.modules.wallpaper.run_command", return_value=(0, "ok", "")) as mock_run:
        success, msg = set_wallpaper(img, apply_theme=False)
        assert success is True
        assert "Wallpaper aplicado" in msg
        mock_run.assert_called_once_with(["skwd-wall", "set", str(img.resolve())])


def test_set_wallpaper_triggers_theming(tmp_path):
    img = tmp_path / "valid.png"
    img.write_text("fake image")

    with patch("shutil.which", return_value="/bin/skwd-wall"), \
         patch("twili.modules.wallpaper.run_command", return_value=(0, "ok", "")), \
         patch("twili.modules.theme.apply_theme_from_wallpaper") as mock_theme:
        success, msg = set_wallpaper(img, apply_theme=True)
        assert success is True
        mock_theme.assert_called_once_with(img)


def test_set_wallpaper_command_failure(tmp_path):
    img = tmp_path / "valid.png"
    img.write_text("fake image")

    with patch("shutil.which", return_value="/bin/skwd-wall"), \
         patch("twili.modules.wallpaper.run_command", return_value=(1, "", "Failed to apply")):
        success, msg = set_wallpaper(img)
        assert success is False
        assert "Failed to apply" in msg


def test_random_wallpaper_nonexistent_dir(tmp_path):
    fake_dir = tmp_path / "fake_dir"
    success, msg = random_wallpaper(fake_dir)
    assert success is False
    assert "El directorio de fondos no existe" in msg


def test_random_wallpaper_missing_binary(tmp_path):
    valid_dir = tmp_path / "wallpapers"
    valid_dir.mkdir()

    with patch("shutil.which", return_value=None):
        success, msg = random_wallpaper(valid_dir)
        assert success is False
        assert "Binario 'skwd-wall' no encontrado" in msg


def test_random_wallpaper_success(tmp_path):
    valid_dir = tmp_path / "wallpapers"
    valid_dir.mkdir()

    with patch("shutil.which", return_value="/bin/skwd-wall"), \
         patch("twili.modules.wallpaper.run_command", return_value=(0, "random applied", "")) as mock_run:
        success, msg = random_wallpaper(valid_dir)
        assert success is True
        mock_run.assert_called_once_with(["skwd-wall", "random", str(valid_dir.resolve())])
