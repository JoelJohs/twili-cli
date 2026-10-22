const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { loadQmlModule } = require('./qml_loader');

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

    const historyModulePath = path.resolve(__dirname, '../../../src/quickshell/files/twili/panels/launcher/launcher_history.js');
    const History = loadQmlModule(historyModulePath);

    console.log('Testing Launcher History & Persistence...');

    // Helper para directorios temporales limpios
    function createTempDir() {
        return fs.mkdtempSync(path.join(os.tmpdir(), 'twili_hist_test_'));
    }

    // 1. Inicialización ante archivo y directorio ausente
    test('Inicializa estado por defecto y asegura directorio con permisos 0700', () => {
        const tmpDir = path.join(createTempDir(), 'nested_state');
        const histFile = path.join(tmpDir, 'launcher_history.json');

        const state = History.loadHistory(histFile);
        assert.strictEqual(state.version, 1);
        assert.deepStrictEqual(state.entries, {});
        assert.strictEqual(state.last_launched, null);

        // Directorio creado con 0700
        const statDir = fs.statSync(tmpDir);
        assert.strictEqual(statDir.mode & 0o777, 0o700);

        fs.rmSync(path.dirname(tmpDir), { recursive: true, force: true });
    });

    // 2. Manejo de corrupción
    test('JSON corrupto se rota a .bak con 0600 y retorna estado limpio sin fallar', () => {
        const tmpDir = createTempDir();
        const histFile = path.join(tmpDir, 'launcher_history.json');
        const bakFile = path.join(tmpDir, 'launcher_history.json.bak');

        fs.writeFileSync(histFile, '{ "version": 1, entries: CORRUPT_DATA', { mode: 0o600 });

        const state = History.loadHistory(histFile);
        assert.strictEqual(state.version, 1);
        assert.deepStrictEqual(state.entries, {});

        // Comprobar rotación a .bak
        assert.ok(fs.existsSync(bakFile), 'El archivo .bak debe existir tras la rotación');
        const statBak = fs.statSync(bakFile);
        assert.strictEqual(statBak.mode & 0o777, 0o600);

        fs.rmSync(tmpDir, { recursive: true, force: true });
    });

    // 3. Escritura atómica y permisos 0600
    test('Guardado atómico establece permisos 0600 en el archivo resultante', () => {
        const tmpDir = createTempDir();
        const histFile = path.join(tmpDir, 'launcher_history.json');

        const state = {
            version: 1,
            entries: { 'firefox.desktop': ['2026-10-21T12:00:00.000Z'] },
            last_launched: '2026-10-21T12:00:00.000Z'
        };

        History.saveHistorySync(histFile, state);

        assert.ok(fs.existsSync(histFile));
        const stat = fs.statSync(histFile);
        assert.strictEqual(stat.mode & 0o777, 0o600);

        const loaded = JSON.parse(fs.readFileSync(histFile, 'utf8'));
        assert.strictEqual(loaded.version, 1);
        assert.ok(loaded.entries['firefox.desktop']);

        fs.rmSync(tmpDir, { recursive: true, force: true });
    });

    // 4. Debounce y Flush síncrono
    test('Debounce difiere escritura pero flush() escribe inmediatamente', () => {
        const tmpDir = createTempDir();
        const histFile = path.join(tmpDir, 'launcher_history.json');

        History.init(histFile);
        History.recordLaunch('kitty.desktop');

        // Antes de flush() el archivo aún no debe haberse escrito
        assert.ok(!fs.existsSync(histFile), 'No debe escribir a disco sincrónicamente sin flush');

        // flush() fuerza escritura atómica
        History.flush();
        assert.ok(fs.existsSync(histFile), 'flush() debe escribir a disco inmediatamente');

        const content = JSON.parse(fs.readFileSync(histFile, 'utf8'));
        assert.ok(content.entries['kitty.desktop']);

        fs.rmSync(tmpDir, { recursive: true, force: true });
    });

    // 5. Poda LRU a 500 claves
    test('Poda LRU limita el historial a un máximo de 500 aplicaciones', () => {
        const entries = {};
        const baseTime = Date.now();

        // Generar 550 aplicaciones con marcas de tiempo ordenadas
        for (let i = 0; i < 550; i++) {
            const timeIso = new Date(baseTime + i * 1000).toISOString();
            entries[`app_${i}.desktop`] = [timeIso];
        }

        const pruned = History.pruneLRU(entries, 500);
        const keys = Object.keys(pruned);
        assert.strictEqual(keys.length, 500);

        // Las primeras 50 (las más antiguas) deben haber sido podadas
        assert.strictEqual(pruned['app_0.desktop'], undefined);
        assert.strictEqual(pruned['app_49.desktop'], undefined);
        assert.ok(pruned['app_50.desktop'] !== undefined);
        assert.ok(pruned['app_549.desktop'] !== undefined);
    });

    // 6. Cálculo de decaimiento temporal de frecency
    test('Cálculo de frecency aplica decaimiento: <=48h 100%, <=7d 70%, <=30d 40%, >30d 10%', () => {
        const now = Date.now();
        const h24 = 24 * 60 * 60 * 1000;

        const tsRecent = new Date(now - 1 * h24).toISOString();     // 1 día  (<= 48h -> 100)
        const tsWeek = new Date(now - 5 * h24).toISOString();       // 5 días (<= 7d  -> 70)
        const tsMonth = new Date(now - 20 * h24).toISOString();     // 20 días(<= 30d -> 40)
        const tsOld = new Date(now - 45 * h24).toISOString();       // 45 días(> 30d  -> 10)

        const scoreRecent = History.calculateFrecency([tsRecent], now);
        const scoreWeek = History.calculateFrecency([tsWeek], now);
        const scoreMonth = History.calculateFrecency([tsMonth], now);
        const scoreOld = History.calculateFrecency([tsOld], now);

        assert.strictEqual(scoreRecent, 100);
        assert.strictEqual(scoreWeek, 70);
        assert.strictEqual(scoreMonth, 40);
        assert.strictEqual(scoreOld, 10);

        const scoreCombined = History.calculateFrecency([tsRecent, tsWeek], now);
        assert.strictEqual(scoreCombined, 170);
    });

    return { total, passed, failed };
}

module.exports = run;
