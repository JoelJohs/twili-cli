"""Unit tests for Quickshell shell component declaration and structure."""

from pathlib import Path
import tomllib
import pytest

from twili.modules.dotfiles import get_repo_root


def test_packages_toml_contains_quickshell():
    repo_root = get_repo_root()
    packages_path = repo_root / "packages.toml"
    assert packages_path.exists()

    with open(packages_path, "rb") as f:
        data = tomllib.load(f)

    assert "quickshell" in data.get("packages", {}).get("pacman", {})
    assert "quickshell" in data.get("dotfiles", {})
    qs_dotfile = data["dotfiles"]["quickshell"]
    assert qs_dotfile["source"] == "src/quickshell/files"
    assert qs_dotfile["target"] == "$XDG_CONFIG_HOME/quickshell"


def test_quickshell_service_defined():
    repo_root = get_repo_root()
    service_path = repo_root / "src" / "systemd" / "user" / "twili-shell.service"
    assert service_path.exists()
    content = service_path.read_text(encoding="utf-8")
    assert "ExecStart=/usr/bin/quickshell" in content
    assert "Restart=on-failure" in content
    assert "PartOf=graphical-session.target" in content

    packages_path = repo_root / "packages.toml"
    with open(packages_path, "rb") as f:
        data = tomllib.load(f)
    assert "twili-shell.service" in data.get("services", {}).get("user", {})
    assert "twili_shell_service" in data.get("dotfiles", {})



def test_quickshell_files_exist():
    repo_root = get_repo_root()
    files_dir = repo_root / "src" / "quickshell" / "files"
    assert files_dir.exists()

    expected_files = ["shell.qml", "Bar.qml", "Theme.qml", "Clock.qml", "Workspaces.qml", "QuickSettings.qml", "DynamicIsland.qml", "SettingsWindow.qml"]
    for f in expected_files:
        p = files_dir / f
        assert p.exists(), f"Expected file {f} is missing in {files_dir}"
        assert p.stat().st_size > 0, f"File {f} is empty"


def test_theme_has_no_polling_timer():
    repo_root = get_repo_root()
    theme_qml = (repo_root / "src" / "quickshell" / "files" / "Theme.qml").read_text(encoding="utf-8")
    assert "Timer" not in theme_qml, "Theme.qml must be event-driven via FileView, without polling Timers"
    assert "FileView" in theme_qml
    assert "watchChanges: true" in theme_qml
    assert "islandSurface" in theme_qml
    assert "islandSurfaceBorder" in theme_qml
    assert "textPrimary" in theme_qml
    assert "textSecondary" in theme_qml
    assert "accent" in theme_qml
    assert "animDurationFast" in theme_qml
    assert "animDurationNormal" in theme_qml
    assert "animDurationSpatial" in theme_qml
    assert "curveDefaultSpatial" in theme_qml


def test_clock_has_single_timer():
    repo_root = get_repo_root()
    clock_qml = (repo_root / "src" / "quickshell" / "files" / "Clock.qml").read_text(encoding="utf-8")
    assert clock_qml.count("Timer {") == 1, "Clock.qml must have exactly one Timer"


def test_bar_has_fixed_layer_and_input_mask():
    repo_root = get_repo_root()
    bar_qml = (repo_root / "src" / "quickshell" / "files" / "Bar.qml").read_text(encoding="utf-8")
    assert "PanelWindow" in bar_qml
    assert "exclusiveZone: 44" in bar_qml or "exclusiveZone: 36" in bar_qml
    assert "implicitHeight: 44" in bar_qml or "implicitHeight: 36" in bar_qml
    assert "mask: Region" in bar_qml
    assert 'WlrLayershell.namespace: "twili:bar"' in bar_qml
    assert "leftIsland" in bar_qml
    assert "rightIsland" in bar_qml


def test_workspaces_connected_to_hyprland_ipc():
    repo_root = get_repo_root()
    ws_qml = (repo_root / "src" / "quickshell" / "files" / "Workspaces.qml").read_text(encoding="utf-8")
    assert "Quickshell.Hyprland" in ws_qml
    assert "Quickshell.Wayland" in ws_qml
    assert "Hyprland.monitorFor" in ws_qml
    assert "ToplevelManager.activeToplevel" in ws_qml
    assert "Timer" not in ws_qml, "Workspaces.qml must not use polling Timers"
    assert "model: 9" not in ws_qml, "Workspaces must not use repeater dots/markers"
    assert "Workspace " in ws_qml
    assert "activeAppName" in ws_qml
    assert '"desktop"' in ws_qml
    assert 'Hyprland.dispatch("workspace +1")' in ws_qml
    assert 'Hyprland.dispatch("workspace -1")' in ws_qml

    bar_qml = (repo_root / "src" / "quickshell" / "files" / "Bar.qml").read_text(encoding="utf-8")
    assert "Quickshell.Hyprland" in bar_qml
    assert "Quickshell.Wayland" in bar_qml
    assert "ToplevelManager.activeToplevel" in bar_qml
    assert "model: 9" not in bar_qml, "Bar workspaces must not use repeater dots/markers"
    assert "Workspace " in bar_qml
    assert "activeAppName" in bar_qml
    assert '"desktop"' in bar_qml
    assert "wsPill" in bar_qml
    assert 'Hyprland.dispatch("workspace +1")' in bar_qml
    assert 'Hyprland.dispatch("workspace -1")' in bar_qml


def test_osd_structure_and_ipc():
    repo_root = get_repo_root()
    osd_path = repo_root / "src" / "quickshell" / "files" / "OSD.qml"
    assert osd_path.exists()
    content = osd_path.read_text(encoding="utf-8")

    assert "Quickshell.Services.Pipewire" in content
    assert "Quickshell.Io" in content
    assert 'target: "osd"' in content
    assert "showBrightness" in content
    assert "mask: Region" in content
    assert 'iconFont: "Symbols Nerd Font"' in content
    assert "repeat: false" in content
    assert "repeat: true" not in content, "OSD must only use single-shot dismiss timers"

    assert "exclusionMode: ExclusionMode.Ignore" in content
    assert "PwObjectTracker" in content
    assert "top: true" in content

    shell_qml = (repo_root / "src" / "quickshell" / "files" / "shell.qml").read_text(encoding="utf-8")
    assert ("DynamicIsland" in shell_qml or "OSD" in shell_qml)
    assert "brightnessWatcher" in shell_qml
    assert "brightness.sh" in shell_qml

    brightness_sh = (repo_root / "src" / "hyprland" / "files" / "binds" / "brightness.sh")
    assert brightness_sh.exists()
    sh_content = brightness_sh.read_text(encoding="utf-8")
    assert "quickshell ipc call osd showBrightness" in sh_content
    assert "max_allowed=50" in sh_content
    assert "watch)" in sh_content
    assert "sync)" in sh_content
    assert "udevadm monitor" in sh_content

    media_lua = (repo_root / "src" / "hyprland" / "files" / "binds" / "media.lua").read_text(encoding="utf-8")
    assert "brightness.sh" in media_lua
    assert "-l 1.5" in media_lua


def test_notifications_server_and_persistence():
    repo_root = get_repo_root()
    notif_path = repo_root / "src" / "quickshell" / "files" / "Notifications.qml"
    assert notif_path.exists()
    content = notif_path.read_text(encoding="utf-8")

    assert "Quickshell.Services.Notifications" in content
    assert "NotificationServer" in content
    assert "mask: Region" in content
    assert 'iconFont: "Symbols Nerd Font"' in content
    assert "repeat: true" not in content, "Notifications must not use repetitive timers"
    assert "notifications.json" in content
    assert ".tmp" in content
    assert "mv -f" in content
    assert "uniqueId" in content
    assert "notifCounter" in content
    assert "toastActions" in content
    assert "wl-copy" in content
    assert "toastHover" in content
    assert "dismissTimer.stop()" in content

    shell_qml = (repo_root / "src" / "quickshell" / "files" / "shell.qml").read_text(encoding="utf-8")
    assert ("Notifications" in shell_qml or "DynamicIsland" in shell_qml)


def test_launcher_structure_and_integration():
    repo_root = get_repo_root()
    launcher_path = repo_root / "src" / "quickshell" / "files" / "Launcher.qml"
    assert launcher_path.exists()
    content = launcher_path.read_text(encoding="utf-8")

    assert "DesktopEntries.applications" in content
    assert 'target: "launcher"' in content
    assert "function toggle(): void" in content
    assert "mask: Region" in content
    assert "WlrKeyboardFocus.Exclusive" in content
    assert "repeat: true" not in content, "Launcher must not use repetitive polling timers"
    assert '"uwsm", "app"' in content, "Apps must launch through uwsm to inherit the systemd session"
    assert "islandContainer" in content
    assert "Behavior on height" in content
    assert "targetHeight" in content
    assert "genericName" in content
    assert "Theme.textPrimary" in content
    assert "Theme.textSecondary" in content
    assert "Theme.islandSurface" in content
    assert "opacity: 0." not in content, "Must not use cascade opacity on the island container"
    assert "exclusionMode: ExclusionMode.Ignore" in content
    assert "WlrLayer.Overlay" in content
    assert "noDisplay" in content
    assert "categoriesList" in content
    assert "onTabPressed" in content
    assert "launcher_favorites.json" in content
    assert "toggleFavorite" in content
    assert "isFavorite" in content
    assert '{ id: "games"' in content
    assert '{ id: "favorites"' in content
    assert "Key_D" in content

    shell_qml = (repo_root / "src" / "quickshell" / "files" / "shell.qml").read_text(encoding="utf-8")
    assert "Launcher" in shell_qml

    apps_lua = (repo_root / "src" / "hyprland" / "files" / "binds" / "apps.lua").read_text(encoding="utf-8")
    assert "Space" in apps_lua
    assert "quickshell ipc call launcher toggle" in apps_lua
    assert "backdropArea" in content


def test_quicksettings_structure_and_integration():
    repo_root = get_repo_root()
    qs_path = repo_root / "src" / "quickshell" / "files" / "QuickSettings.qml"
    assert qs_path.exists()
    content = qs_path.read_text(encoding="utf-8")

    assert "PanelWindow" in content
    assert "exclusionMode: ExclusionMode.Ignore" in content
    assert "WlrLayer.Overlay" in content
    assert "mask: Region" in content
    assert "backdropArea" in content
    assert "activeAccordion" in content
    assert "toggleAccordion" in content
    assert "wifiNetworksList" in content
    assert "rescanWifi" in content
    assert "scanBluetooth" in content
    assert 'target: "quicksettings"' in content
    assert "function toggle(): void" in content
    assert "Quickshell.Services.Pipewire" in content
    assert "Pipewire.defaultAudioSink" in content
    assert "Quickshell.Bluetooth" in content
    assert "nmcli" in content
    assert "hyprlock" in content
    assert "systemctl" in content
    assert "repeat: true" not in content, "QuickSettings must not use repetitive polling timers"
    assert "Theme.islandSurface" in content
    assert "Theme.islandSurfaceBorder" in content
    assert "Theme.textPrimary" in content
    assert "Theme.textSecondary" in content
    assert "Theme.accent" in content
    assert "opacity: 0." not in content, "Must not use cascade opacity on the island container"
    assert "anchors.topMargin: 6" in content
    assert "anchors.rightMargin: 12" in content
    assert "Behavior on width" in content
    assert "Behavior on height" in content
    assert "isExpanded" in content

    shell_qml = (repo_root / "src" / "quickshell" / "files" / "shell.qml").read_text(encoding="utf-8")
    assert "QuickSettings" in shell_qml

    apps_lua = (repo_root / "src" / "hyprland" / "files" / "binds" / "apps.lua").read_text(encoding="utf-8")
    assert "quicksettings toggle" in apps_lua


def test_quicksettings_bluetooth_battery_monitoring():
    repo_root = get_repo_root()
    qs_path = repo_root / "src" / "quickshell" / "files" / "QuickSettings.qml"
    assert qs_path.exists()
    content = qs_path.read_text(encoding="utf-8")

    assert "function getDeviceBattery(dev)" in content
    assert "dev.batteryAvailable" in content
    assert "UPower.devices" in content
    assert "function getBatteryIconForLevel" in content
    assert "firstConnectedBtDevice" in content
    assert "firstConnectedBtBattery" in content
    assert "battBadgeRow" in content
    assert "devDelegate.devBattery" in content


def test_dnd_and_sink_switcher_contextual_glyphs():
    repo_root = get_repo_root()
    theme_qml = (repo_root / "src" / "quickshell" / "files" / "Theme.qml").read_text(encoding="utf-8")
    assert "property bool dndEnabled" in theme_qml

    clock_qml = (repo_root / "src" / "quickshell" / "files" / "Clock.qml").read_text(encoding="utf-8")
    assert "Theme.dndEnabled" in clock_qml
    assert "󰂛" in clock_qml

    qs_path = repo_root / "src" / "quickshell" / "files" / "QuickSettings.qml"
    qs_content = qs_path.read_text(encoding="utf-8")
    assert "Theme.dndEnabled" in qs_content
    assert "function toggleDnd" in qs_content
    assert "function getSinkIcon" in qs_content
    assert "function getCleanSinkName" in qs_content
    assert "wpctl" in qs_content
    assert "set-default" in qs_content
    assert "sinkDelegate" in qs_content
    assert "󰋋" in qs_content  # Auriculares
    assert "󰂱" in qs_content  # Bluetooth
    assert "󰡁" in qs_content  # HDMI
    assert "󰓃" in qs_content  # Altavoz interno

    island_qml = (repo_root / "src" / "quickshell" / "files" / "DynamicIsland.qml").read_text(encoding="utf-8")
    assert "Theme.dndEnabled" in island_qml
    assert "!root.dnd" in island_qml or "!Theme.dndEnabled" in island_qml


def test_dynamic_island_structure_and_triptych():
    repo_root = get_repo_root()
    island_path = repo_root / "src" / "quickshell" / "files" / "DynamicIsland.qml"
    assert island_path.exists()
    content = island_path.read_text(encoding="utf-8")

    assert "PanelWindow" in content
    assert "WlrLayer.Overlay" in content
    assert "exclusionMode: ExclusionMode.Ignore" in content
    assert "mask: Region" in content
    assert "backdropArea" in content
    assert 'target: "dynamicisland"' in content
    assert 'target: "osd"' in content
    assert "NotificationServer" in content
    assert "Quickshell.Services.Mpris" in content
    assert "Quickshell.Services.Pipewire" in content
    assert "PwObjectTracker" in content
    assert "Theme.islandSurface" in content
    assert "Theme.islandSurfaceBorder" in content
    assert "Behavior on width" in content
    assert "Behavior on height" in content
    assert "showDashboard" in content
    assert "collapseToIdle" in content
    assert "isMediaPlaying" in content
    assert "timerSecondsLeft" in content
    assert "isTimerRunning" in content
    assert "isTimerUrgent" in content
    assert "toastActions" in content
    assert "toastHover" in content
    assert "wl-copy" in content

    bar_path = repo_root / "src" / "quickshell" / "files" / "Bar.qml"
    bar_content = bar_path.read_text(encoding="utf-8")
    assert "leftIsland" in bar_content
    assert "rightIsland" in bar_content
    assert "Quickshell.Services.SystemTray" in bar_content
    assert "Quickshell.Services.UPower" in bar_content

    shell_qml = (repo_root / "src" / "quickshell" / "files" / "shell.qml").read_text(encoding="utf-8")
    assert "DynamicIsland" in shell_qml
    assert "QuickSettings" in shell_qml
    assert "Launcher" in shell_qml
    assert "WorkspaceOverview" in shell_qml


def test_dynamic_island_tabbed_dashboard():
    repo_root = get_repo_root()
    island_path = repo_root / "src" / "quickshell" / "files" / "DynamicIsland.qml"
    content = island_path.read_text(encoding="utf-8")

    # 5-tab system (Tab 0 renamed to Dashboard)
    assert "property int selectedDashboardTab: 0" in content
    assert ('"Dashboard"' in content or '"Resumen"' in content)
    assert '"Calendario"' in content
    assert '"Rendimiento"' in content
    assert '"Herramientas"' in content
    assert '"Historial"' in content
    assert "calendar_events.json" in content

    # Caelestia Bento Grid components
    assert "weather.sh" in content
    assert "weatherProc" in content
    assert "weatherTemp" in content
    assert "uptimeProc" in content
    assert "hostUptime" in content
    assert "bentoCalendarCard" in content
    assert "radialProgressCanvas" in content
    assert "vinylDisk" in content
    assert "leftPaw" in content
    assert "rightPaw" in content

    # Animated active tab indicator
    assert "tabIndicator" in content
    assert "Behavior on x" in content
    assert "Behavior on width" in content
    assert "duration: 200" in content
    assert "Easing.OutCubic" in content

    # Navigation methods: Wheel and Alt+1..5 shortcuts
    assert "wheel.angleDelta.y" in content
    assert "selectedDashboardTab = Math.min" in content
    assert "selectedDashboardTab = Math.max" in content
    assert "Qt.AltModifier" in content
    assert "Qt.Key_1" in content
    assert "Qt.Key_2" in content
    assert "Qt.Key_3" in content
    assert "Qt.Key_4" in content
    assert "Qt.Key_5" in content


def test_dynamic_island_hardware_monitor_strict_perf_and_metrics():
    repo_root = get_repo_root()
    island_path = repo_root / "src" / "quickshell" / "files" / "DynamicIsland.qml"
    content = island_path.read_text(encoding="utf-8")

    # Strict performance condition: 0.0% CPU when not expanded or on another tab
    assert 'readonly property bool isHwMonitorActive: (root.currentState === "expanded") && (root.selectedDashboardTab === 2)' in content
    assert "running: root.isHwMonitorActive" in content
    assert "interval: 1800" in content

    # Hardware stats script exists and is executable
    script_path = repo_root / "src" / "quickshell" / "files" / "scripts" / "hw_stats.sh"
    assert script_path.exists(), "hw_stats.sh script must exist"
    assert script_path.stat().st_mode & 0o111 != 0, "hw_stats.sh must be executable"

    # Hardware monitor metrics & bindings
    assert "hwCpuUsage" in content
    assert "hwCpuTemp" in content
    assert "hwCpuFreq" in content
    assert "hwMemTotal" in content
    assert "hwMemUsed" in content
    assert "hwSwapTotal" in content
    assert "hwSwapUsed" in content
    assert "hwRxRate" in content
    assert "hwTxRate" in content
    assert "hwDisks" in content
    assert "hwProcs" in content
    assert "hwProfile" in content
    assert "setPowerProfile" in content
    assert "powerprofilesctl" in content
    assert "power-saver" in content
    assert "balanced" in content
    assert "performance" in content


def test_workspace_overview_structure_and_integration():
    repo_root = get_repo_root()
    overview_path = repo_root / "src" / "quickshell" / "files" / "WorkspaceOverview.qml"
    assert overview_path.exists(), "WorkspaceOverview.qml must exist"
    content = overview_path.read_text(encoding="utf-8")

    assert "WlrLayershell.namespace: \"twili:workspaceoverview\"" in content
    assert "WlrLayer.Overlay" in content
    assert "exclusionMode: ExclusionMode.Ignore" in content
    assert "backdropArea" in content
    assert 'target: "workspaceoverview"' in content
    assert "Quickshell.Hyprland" in content
    assert "Hyprland.workspaces" in content
    assert "Hyprland.toplevels" in content
    assert "activeWorkspaces" in content
    assert "totalWindows" in content
    assert "windowsForWorkspace" in content
    assert "changeWorkspace" in content
    assert "focusWindow" in content
    assert "repeat: true" not in content, "WorkspaceOverview must not use polling Timers"
    assert "Theme.islandSurface" in content
    assert "Theme.islandSurfaceBorder" in content
    assert "Behavior on implicitHeight" in content
    assert "anchors.topMargin: 6" in content
    assert "anchors.leftMargin: 12" in content
    assert "Behavior on width" in content
    assert "Behavior on height" in content
    assert "isExpanded" in content
    assert "Keys.onEscapePressed" in content
    assert "dynamicIslandRef" in content
    assert "quickSettingsRef" in content
    assert "launcherRef" in content

    bar_path = repo_root / "src" / "quickshell" / "files" / "Bar.qml"
    bar_content = bar_path.read_text(encoding="utf-8")
    assert '"workspaceoverview", "toggle"' in bar_content
    assert "getWindowsForWorkspace" in content
    assert "new Set" in content


def test_screenshot_script_and_hyprland_binds():
    repo_root = get_repo_root()
    sh_path = repo_root / "src" / "hyprland" / "files" / "binds" / "screenshot.sh"
    assert sh_path.exists(), "screenshot.sh must exist"
    assert sh_path.stat().st_mode & 0o111 != 0, "screenshot.sh must be executable"

    sh_content = sh_path.read_text(encoding="utf-8")
    assert "slurp" in sh_content
    assert "grim" in sh_content
    assert "wl-copy" in sh_content
    assert "notify-send" in sh_content
    assert "Screenshots" in sh_content
    assert "Screenshot_" in sh_content
    assert "flock" in sh_content

    sys_lua = (repo_root / "src" / "hyprland" / "files" / "binds" / "system.lua").read_text(encoding="utf-8")
    assert "screenshot.sh region" in sys_lua
    assert "screenshot.sh full" in sys_lua
    assert "Print" in sys_lua
    assert "SHIFT + Print" in sys_lua
    assert "screenshot.sh window" in sh_content


def test_dashboard_tab2_tools_and_design_system_standardization():
    repo_root = get_repo_root()
    di_path = repo_root / "src" / "quickshell" / "files" / "DynamicIsland.qml"
    qs_path = repo_root / "src" / "quickshell" / "files" / "QuickSettings.qml"
    ln_path = repo_root / "src" / "quickshell" / "files" / "Launcher.qml"
    wo_path = repo_root / "src" / "quickshell" / "files" / "WorkspaceOverview.qml"
    bar_path = repo_root / "src" / "quickshell" / "files" / "Bar.qml"

    di_content = di_path.read_text(encoding="utf-8")
    qs_content = qs_path.read_text(encoding="utf-8")
    ln_content = ln_path.read_text(encoding="utf-8")
    wo_content = wo_path.read_text(encoding="utf-8")
    bar_content = bar_path.read_text(encoding="utf-8")

    # Tab 2 tools in DynamicIsland
    assert "cliphist" in di_content
    assert "clipboardItems" in di_content
    assert "filteredClipboardItems" in di_content
    assert "refreshClipboard" in di_content
    assert "wipeClipboard" in di_content
    assert "copyClipItem" in di_content
    assert "hyprsunset" in di_content
    assert "checkNightLightStatus" in di_content
    assert "toggleNightLight" in di_content
    assert "hyprpicker" in di_content
    assert "screenshot.sh region" in di_content
    assert "screenshot.sh window" in di_content
    assert "screenshot.sh full" in di_content

    # Design System: Expanded container radius 18
    assert "radius: (root.currentState === \"expanded\") ? 18 : 16" in di_content or "radius: 18" in di_content
    assert ("radius: 18" in qs_content or "radius: root.isExpanded ? 18 : 16" in qs_content)
    assert "radius: 18" in ln_content
    assert ("radius: 18" in wo_content or "radius: root.isExpanded ? 18 : 16" in wo_content)

    # Design System: Idle pills height 32, radius 16 in Bar
    assert "implicitHeight: 32" in bar_content
    assert "radius: 16" in bar_content

    # Standard animation duration or kinematics token
    assert "duration: 200" in di_content or "Theme.animDuration" in di_content
    assert "duration: 200" in qs_content or "Theme.animDuration" in qs_content
    assert "duration: 200" in ln_content or "Theme.animDuration" in ln_content
    assert "duration: 200" in wo_content or "Theme.animDuration" in wo_content


def test_workspace_overview_anti_bounce_navigation():
    repo_root = get_repo_root()
    wo_path = repo_root / "src" / "quickshell" / "files" / "WorkspaceOverview.qml"
    content = wo_path.read_text(encoding="utf-8")

    assert "function navigateToWorkspace(" in content
    assert "focuswindow" in content
    assert "address:" in content
    assert "mouse.accepted = true" in content
    assert "root.navigateToWorkspace(" in content


def test_hyprlock_configuration_and_integration():
    repo_root = get_repo_root()
    hyprlock_path = repo_root / "src" / "hyprland" / "files" / "hyprlock.conf"
    assert hyprlock_path.exists(), "hyprlock.conf must exist in src/hyprland/files/"

    content = hyprlock_path.read_text(encoding="utf-8")
    assert "/tmp/twili_current_wall.png" in content
    assert "blur_passes = 3" in content
    assert "blur_size = 7" in content
    assert "noise = 0.0117" in content
    assert "JetBrains Mono Nerd Font" in content
    assert "font_size = 64" in content
    assert "%A, %d de %B de %Y" in content
    assert "size = 280, 50" in content
    assert "outline_thickness = 1" in content
    assert "rounding = 16" in content
    assert "fade_on_empty = true" in content
    assert "Introduce tu contraseña..." in content
    assert "Contraseña incorrecta" in content

    # Package declaration and dotfiles
    packages_path = repo_root / "packages.toml"
    with open(packages_path, "rb") as f:
        pkg_data = tomllib.load(f)
    assert "hyprlock" in pkg_data.get("packages", {}).get("pacman", {})

    manifest_path = repo_root / "src" / "hyprland" / "manifest.toml"
    with open(manifest_path, "rb") as f:
        manifest_data = tomllib.load(f)
    hyprlock_file_entry = any(
        f.get("source") == "files/hyprlock.conf" for f in manifest_data.get("files", [])
    )
    assert hyprlock_file_entry, "hyprlock.conf must be declared in src/hyprland/manifest.toml"

    # Keybinds
    sys_lua = (repo_root / "src" / "hyprland" / "files" / "binds" / "system.lua").read_text(encoding="utf-8")
    assert 'CONFIG.keys.mainMod .. " + L"' in sys_lua
    assert 'CONFIG.keys.mainMod .. " + SHIFT + L"' in sys_lua
    assert "hyprlock" in sys_lua


def test_settings_window_structure_and_integration():
    repo_root = get_repo_root()
    settings_path = repo_root / "src" / "quickshell" / "files" / "SettingsWindow.qml"
    assert settings_path.exists(), "SettingsWindow.qml must exist in src/quickshell/files/"
    content = settings_path.read_text(encoding="utf-8")

    assert "PanelWindow" in content
    assert "exclusionMode: ExclusionMode.Ignore" in content
    assert "WlrLayer.Overlay" in content
    assert "mask: Region" in content
    assert "backdropArea" in content
    assert 'target: "settings"' in content
    assert "function toggle(): void" in content
    assert "function show(): void" in content
    assert "function hide(): void" in content

    # CLI actions without touching code
    assert '"twili", "theme", "mode"' in content or "twili theme mode" in content
    assert '"twili", "theme", "preset"' in content or "twili theme preset" in content
    assert "skwd" in content and "wall" in content
    assert "twili" in content and "doctor" in content

    # Aesthetic tokens and zero polling
    assert "Theme.islandSurface" in content
    assert "Theme.islandSurfaceBorder" in content
    assert "Theme.textPrimary" in content
    assert "Theme.accent" in content
    assert "repeat: true" not in content, "SettingsWindow must not use repetitive polling timers"

    # Integration in shell.qml and hyprland binds
    shell_qml = (repo_root / "src" / "quickshell" / "files" / "shell.qml").read_text(encoding="utf-8")
    assert "SettingsWindow" in shell_qml
    assert "settingsOverlay" in shell_qml

    apps_lua = (repo_root / "src" / "hyprland" / "files" / "binds" / "apps.lua").read_text(encoding="utf-8")
    assert "quickshell ipc call settings toggle" in apps_lua


def test_shell_microinteractions_and_kinematics():
    repo_root = get_repo_root()
    files_dir = repo_root / "src" / "quickshell" / "files"

    qs_content = (files_dir / "QuickSettings.qml").read_text(encoding="utf-8")
    island_content = (files_dir / "DynamicIsland.qml").read_text(encoding="utf-8")
    settings_content = (files_dir / "SettingsWindow.qml").read_text(encoding="utf-8")
    launcher_content = (files_dir / "Launcher.qml").read_text(encoding="utf-8")

    # Microinteractions scale feedback on press/click
    assert "pressed ? 0.9" in qs_content or "pressed ? 0.9" in settings_content or "pressed ? 0.9" in island_content
    assert "Behavior on scale" in qs_content or "Behavior on scale" in settings_content or "Behavior on scale" in island_content

    # Centralized kinematic tokens usage
    assert "Theme.animDuration" in island_content or "Theme.animDuration" in qs_content or "Theme.animDuration" in settings_content


def test_shell_evolution_wifi_power_hotspot_avatar():
    repo_root = get_repo_root()
    files_dir = repo_root / "src" / "quickshell" / "files"

    bar_content = (files_dir / "Bar.qml").read_text(encoding="utf-8")
    qs_content = (files_dir / "QuickSettings.qml").read_text(encoding="utf-8")
    di_content = (files_dir / "DynamicIsland.qml").read_text(encoding="utf-8")
    session_path = files_dir / "SessionMenu.qml"

    # 1. Wi-Fi fix (not assuming wlan0, uses getWifiIcon and nmcli dev/status)
    assert "wlan0" not in bar_content
    assert "getWifiIcon" in bar_content
    assert "getWifiIcon" in qs_content
    assert "wifi:connected" in bar_content
    assert "wifi:connected" in qs_content

    # 2. Power pill in SessionMenu overlay separated by 8px from QuickSettings
    assert session_path.exists(), "SessionMenu.qml must exist"
    session_content = session_path.read_text(encoding="utf-8")
    assert "powerPill" in session_content
    assert "width: 32" in session_content
    assert "height: 32" in session_content
    assert "radius: 16" in session_content
    assert "rightMargin: 12" in session_content
    assert "rightMargin: 52" in qs_content  # 52 - (12 + 32) = 8px gap
    assert 'WlrLayershell.namespace: "twili:session"' in session_content
    assert "hyprlock" in session_content
    assert "systemctl" in session_content
    assert "poweroff" in session_content
    assert "reboot" in session_content
    assert "suspend" in session_content
    assert "pendingAction" in session_content

    # 3. Hotspot card in QuickSettings
    assert "hotspotActive" in qs_content
    assert "toggleHotspot" in qs_content
    assert "Twili-Hotspot" in qs_content
    assert "802-11-wireless-security.psk" in qs_content

    # 4. Incompatible power profile omitted dynamically
    assert "hasPowerProfiles" in di_content
    assert "/sys/firmware/acpi/platform_profile" in di_content

    # 5. User avatar in DynamicIsland
    assert "userAvatarPath" in di_content
    assert ".face" in di_content
    assert "avatar.png" in di_content
    assert "userAvatarImg" in di_content
    assert "󰮯" in di_content












