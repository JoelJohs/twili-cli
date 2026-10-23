const assert = require('assert');
const path = require('path');
const { loadQmlModule } = require('./launcher/qml_loader');

function run() {
    let passed = 0;
    let failed = 0;
    let total = 0;

    function test(name, fn) {
        total++;
        try {
            fn();
            console.log(`  ✓ ${name}`);
            passed++;
        } catch (err) {
            console.error(`  ✗ ${name}`);
            console.error(`    ${err.message}`);
            failed++;
        }
    }

    console.log('Testing Hyprland Monitor State (T004c)...');

    const modulePath = path.resolve(__dirname, '../../src/quickshell/files/twili/services/hyprland_monitor_state.js');
    const MonitorState = loadQmlModule(modulePath);

    // 1. Estado inicial
    test('Estado inicial sin fullscreen', () => {
        const state = MonitorState.createMonitorState();
        assert.strictEqual(MonitorState.isFullscreenFor(state, "eDP-1"), false);
        assert.strictEqual(MonitorState.isFullscreenFor(state, "HDMI-A-1"), false);
        assert.strictEqual(MonitorState.isFullscreenFor(state, null), false);
    });

    // 2. Fullscreen en monitor principal no afecta secundario
    test('Fullscreen en monitor eDP-1 no afecta a HDMI-A-1', () => {
        const state = MonitorState.createMonitorState();
        state.activeMonitorName = "eDP-1";

        const changed = MonitorState.setFullscreenForMonitor(state, "eDP-1", true);
        assert.strictEqual(changed, true);
        assert.strictEqual(MonitorState.isFullscreenFor(state, "eDP-1"), true);
        assert.strictEqual(MonitorState.isFullscreenFor(state, "HDMI-A-1"), false);
        assert.strictEqual(state.hasFullscreen, true); // active monitor is eDP-1
    });

    // 3. Fullscreen en secundario no afecta principal
    test('Fullscreen en monitor HDMI-A-1 no afecta a eDP-1', () => {
        const state = MonitorState.createMonitorState();
        state.activeMonitorName = "eDP-1";

        const changed = MonitorState.setFullscreenForMonitor(state, "HDMI-A-1", true);
        assert.strictEqual(changed, true);
        assert.strictEqual(MonitorState.isFullscreenFor(state, "HDMI-A-1"), true);
        assert.strictEqual(MonitorState.isFullscreenFor(state, "eDP-1"), false);
        assert.strictEqual(state.hasFullscreen, false); // active monitor is eDP-1
    });

    // 4. Salida de fullscreen restaura estado limpiamente
    test('Salida de fullscreen restaura el estado a false', () => {
        const state = MonitorState.createMonitorState();
        MonitorState.setFullscreenForMonitor(state, "eDP-1", true);
        assert.strictEqual(MonitorState.isFullscreenFor(state, "eDP-1"), true);

        const changed = MonitorState.setFullscreenForMonitor(state, "eDP-1", false);
        assert.strictEqual(changed, true);
        assert.strictEqual(MonitorState.isFullscreenFor(state, "eDP-1"), false);
    });

    // 5. Sincronización desde lista de workspaces
    test('Sincroniza estado de fullscreen desde workspaces multi-monitor', () => {
        const state = MonitorState.createMonitorState();
        state.activeMonitorName = "eDP-1";

        const workspaces = [
            { id: 1, monitor: "eDP-1", hasfullscreen: false, windows: 2 },
            { id: 2, monitor: "HDMI-A-1", hasfullscreen: true, windows: 1 },
            { id: 3, monitor: "eDP-1", hasfullscreen: false, windows: 0 }
        ];

        MonitorState.syncWorkspacesFullscreen(state, workspaces);
        assert.strictEqual(MonitorState.isFullscreenFor(state, "eDP-1"), false);
        assert.strictEqual(MonitorState.isFullscreenFor(state, "HDMI-A-1"), true);
    });

    return { total, passed, failed };
}

module.exports = { run };

if (require.main === module) {
    const res = run();
    process.exit(res.failed > 0 ? 1 : 0);
}
