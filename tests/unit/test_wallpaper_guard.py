from twili.modules.wallpaper_guard import is_relevant_hyprland_event


def test_parse_hyprland_event_triggers_window_count_check():
    assert is_relevant_hyprland_event("openwindow>>5614074518e0,1,firefox,Mozilla Firefox") is True
    assert is_relevant_hyprland_event("closewindow>>5614074518e0") is True
    assert is_relevant_hyprland_event("movewindow>>5614074518e0,2") is True
    assert is_relevant_hyprland_event("workspace>>3") is True
    assert is_relevant_hyprland_event("focusedmon>>eDP-1,3") is True
    assert is_relevant_hyprland_event("submap>>clean") is False
    assert is_relevant_hyprland_event("randomjunk>>123") is False
