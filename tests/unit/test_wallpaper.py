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


def test_extract_thumbnail_for_video_wallpaper(tmp_path):
    from twili.modules.theme import extract_thumbnail_if_animated

    video_file = tmp_path / "ambient.mp4"
    video_file.write_text("fake video")
    target_thumb = tmp_path / "thumb.png"

    def fake_run_command(cmd):
        if cmd[0] == "ffmpeg":
            target_thumb.write_text("fake frame")
            return 0, "", ""
        return 1, "", "unknown"

    with patch("twili.modules.theme.run_command", side_effect=fake_run_command) as mock_run:
        result = extract_thumbnail_if_animated(video_file, output_path=target_thumb)
        assert result == target_thumb
        assert target_thumb.exists()
        assert mock_run.call_count >= 1
        args = mock_run.call_args[0][0]
        assert args[0] == "ffmpeg"
        assert "-ss" in args
        assert "-vframes" in args
        assert str(video_file.resolve()) in args
        assert str(target_thumb.resolve()) in args


def test_extract_thumbnail_skipped_for_static_image(tmp_path):
    from twili.modules.theme import extract_thumbnail_if_animated

    img_file = tmp_path / "static.png"
    img_file.write_text("fake image")

    with patch("twili.modules.theme.run_command") as mock_run:
        result = extract_thumbnail_if_animated(img_file)
        assert result == img_file
        mock_run.assert_not_called()


def test_execute_matugen_image_with_animated_wallpaper(tmp_path):
    from twili.modules.theme import execute_matugen_image
    import json

    video_file = tmp_path / "matrix.webm"
    video_file.write_text("fake webm")
    target_thumb = tmp_path / "twili_current_wall.png"

    def fake_run_command(cmd):
        if cmd[0] == "ffmpeg":
            target_thumb.write_text("fake frame")
            return 0, "", ""
        if cmd[0] == "matugen":
            assert cmd[2] == str(target_thumb.resolve())
            return 0, json.dumps({"colors": {"primary": "#123456"}}), ""
        return 1, "", "unknown"

    with patch("twili.modules.theme.run_command", side_effect=fake_run_command), \
         patch("twili.modules.theme.DEFAULT_THUMBNAIL_PATH", target_thumb):
        ok, data, err = execute_matugen_image(video_file)
        assert ok is True
        assert err == ""
        assert data["colors"]["primary"] == "#123456"

