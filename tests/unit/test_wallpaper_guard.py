from twili.modules.wallpaper_guard import is_relevant_hyprland_event


def test_parse_hyprland_event_triggers_window_count_check():
    assert is_relevant_hyprland_event("openwindow>>5614074518e0,1,firefox,Mozilla Firefox") is True
    assert is_relevant_hyprland_event("closewindow>>5614074518e0") is True
    assert is_relevant_hyprland_event("movewindow>>5614074518e0,2") is True
    assert is_relevant_hyprland_event("workspace>>3") is True
    assert is_relevant_hyprland_event("focusedmon>>eDP-1,3") is True
    assert is_relevant_hyprland_event("submap>>clean") is False
    assert is_relevant_hyprland_event("randomjunk>>123") is False

import signal
from unittest.mock import MagicMock
from twili.modules.wallpaper_guard import WallpaperGuard


def test_pause_signal_sent_when_active_workspace_has_windows():
    sender = MagicMock()
    resolver = MagicMock(return_value=55777)
    guard = WallpaperGuard(pid_resolver=resolver, signal_sender=sender)

    # First event with windows > 0
    guard.handle_window_count(windows=1)
    sender.assert_called_once_with(55777, signal.SIGSTOP)
    assert guard.is_paused is True

    # Second event with windows still > 0: do NOT send STOP twice
    guard.handle_window_count(windows=2)
    assert sender.call_count == 1
    assert guard.is_paused is True


def test_resume_signal_sent_when_active_workspace_becomes_empty():
    sender = MagicMock()
    resolver = MagicMock(return_value=55777)
    guard = WallpaperGuard(pid_resolver=resolver, signal_sender=sender)

    # Put it in paused state
    guard.handle_window_count(windows=1)
    assert guard.is_paused is True
    sender.reset_mock()

    # Workspace becomes empty: windows == 0
    guard.handle_window_count(windows=0)
    sender.assert_called_once_with(55777, signal.SIGCONT)
    assert guard.is_paused is False

    # Second event with windows == 0: do NOT send CONT again
    sender.reset_mock()
    guard.handle_window_count(windows=0)
    sender.assert_not_called()
    assert guard.is_paused is False


def test_no_signal_sent_when_wallpaper_is_static():
    from twili.modules.wallpaper_guard import find_animated_wallpaper_pid

    # Resolver returns None when only skwd-paper-still is running
    runner = MagicMock(return_value="1028 /usr/bin/skwd-paper-still --fill-mode fill\n")
    assert find_animated_wallpaper_pid(runner=runner) is None

    sender = MagicMock()
    resolver = MagicMock(return_value=None)  # No animated process running (static)
    guard = WallpaperGuard(pid_resolver=resolver, signal_sender=sender)

    # Windows open
    guard.handle_window_count(windows=5)
    sender.assert_not_called()
    assert guard.is_paused is False

    # Windows close
    guard.handle_window_count(windows=0)
    sender.assert_not_called()
    assert guard.is_paused is False


def test_cleanup_sends_sigcont_on_exit_or_exception():
    sender = MagicMock()
    resolver = MagicMock(return_value=55777)
    guard = WallpaperGuard(pid_resolver=resolver, signal_sender=sender)

    # Pause it first
    guard.handle_window_count(windows=1)
    assert guard.is_paused is True
    sender.reset_mock()

    # Call cleanup (e.g. on exit / SIGINT / exception)
    guard.cleanup()
    sender.assert_called_once_with(55777, signal.SIGCONT)
    assert guard.is_paused is False
    assert guard.last_paused_pid is None

    # Calling cleanup again when not paused does nothing
    sender.reset_mock()
    guard.cleanup()
    sender.assert_not_called()


def test_pid_resolved_on_each_event():
    sender = MagicMock()
    # Resolver returns PID 1000 initially, then PID 2000 after wallpaper change
    resolver = MagicMock(side_effect=[1000, 2000])
    guard = WallpaperGuard(pid_resolver=resolver, signal_sender=sender)

    # First event with windows > 0 -> pauses PID 1000
    guard.handle_window_count(windows=1)
    sender.assert_called_once_with(1000, signal.SIGSTOP)
    assert guard.last_paused_pid == 1000
    sender.reset_mock()

    # Next event: wallpaper changed to PID 2000 while windows are still open
    guard.handle_window_count(windows=1)
    # Resolver was called again (not cached)
    assert resolver.call_count == 2
    # Because PID changed to 2000 and windows > 0, pause signal is applied to PID 2000
    sender.assert_called_once_with(2000, signal.SIGSTOP)
    assert guard.last_paused_pid == 2000


def test_wallpaper_guard_service_declared_in_manifest():
    import tomllib
    from pathlib import Path

    manifest_path = Path("packages.toml")
    assert manifest_path.is_file()

    with open(manifest_path, "rb") as f:
        data = tomllib.load(f)

    # 1. Declared in [services.user]
    user_services = data.get("services", {}).get("user", {})
    assert "twili-wallpaper-guard.service" in user_services
    cfg = user_services["twili-wallpaper-guard.service"]
    assert cfg.get("enabled") is True
    assert cfg.get("active") is True

    # 2. Declared in [dotfiles]
    dotfiles = data.get("dotfiles", {})
    guard_entry = next(
        (v for v in dotfiles.values() if v.get("target") == "$XDG_CONFIG_HOME/systemd/user/twili-wallpaper-guard.service"),
        None,
    )
    assert guard_entry is not None, "Debe existir un dotfile para twili-wallpaper-guard.service en systemd/user"
    source_path = Path(guard_entry["source"])
    assert source_path.is_file(), f"El archivo de unidad de servicio debe existir en {source_path}"

    content = source_path.read_text(encoding="utf-8")
    assert "PartOf=graphical-session.target" in content
    assert "After=graphical-session.target" in content
    assert "ExecStart=" in content
    assert "twili wallpaper watch" in content
    assert "Restart=on-failure" in content
    assert "WantedBy=graphical-session.target" in content
