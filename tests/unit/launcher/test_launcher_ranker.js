const assert = require('assert');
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

    const rankerPath = path.resolve(__dirname, '../../../src/quickshell/files/twili/panels/launcher/launcher_ranker.js');
    const Ranker = loadQmlModule(rankerPath);

    console.log('Testing Launcher Ranker...');

    const sampleCatalog = [
        { id: 'firefox.desktop', name: 'Firefox', comment: 'Web Browser', exec: 'firefox', keywords: ['browser', 'web'] },
        { id: 'kitty.desktop', name: 'Kitty', comment: 'Fast Terminal Emulator', exec: 'kitty', keywords: ['terminal', 'cli'] },
        { id: 'firewall.desktop', name: 'Firewall Config', comment: 'Security tool', exec: 'firewall-config', keywords: ['security'] },
        { id: 'gimp.desktop', name: 'GNU Image Manipulation Program', comment: 'Image Editor', exec: 'gimp', keywords: ['photo', 'graphics'] },
        { id: 'kate.desktop', name: 'Kate', comment: 'Advanced Text Editor', exec: 'kate', keywords: ['code', 'text'] },
        { id: 'alacritty.desktop', name: 'Alacritty', comment: 'GPU Terminal', exec: 'alacritty', keywords: ['terminal'] },
        { id: 'vlc.desktop', name: 'VLC Media Player', comment: 'Media Player', exec: 'vlc', keywords: ['video', 'audio'] },
    ];

    // 1. Consulta vacía
    test('Consulta vacía ordena estrictamente por frecency descendente', () => {
        const history = {
            'kitty.desktop': { score: 100 },
            'kate.desktop': { score: 50 },
            'firefox.desktop': { score: 200 }
        };
        const results = Ranker.rankEntries('', sampleCatalog, history);
        assert.strictEqual(results.length, sampleCatalog.length);
        assert.strictEqual(results[0].id, 'firefox.desktop');
        assert.strictEqual(results[1].id, 'kitty.desktop');
        assert.strictEqual(results[2].id, 'kate.desktop');
    });

    // 2. Prefijo exacto vs subcadena continua
    test('Prefijo exacto (Tier 1) tiene prioridad sobre subcadena continua (Tier 2)', () => {
        // Query 'fire': 'Firefox' y 'Firewall Config' empiezan con 'fire' (Tier 1)
        const results = Ranker.rankEntries('fire', sampleCatalog, {});
        assert.ok(results.length >= 2);
        assert.strictEqual(results[0].id, 'firefox.desktop');
        assert.strictEqual(results[1].id, 'firewall.desktop');
    });

    test('Subcadena continua (Tier 2) supera a coincidencia en comment o acrónimo', () => {
        // 'itt' es subcadena de Kitty (Tier 2) y de Alacritty (Tier 2)
        const history = { 'alacritty.desktop': { score: 10 } };
        const results = Ranker.rankEntries('itt', sampleCatalog, history);
        assert.ok(results.length >= 2);
        assert.strictEqual(results[0].id, 'alacritty.desktop'); // Mayor frecency en Tier 2
        assert.strictEqual(results[1].id, 'kitty.desktop');
    });

    // 3. Acrónimos y subsecuencia no contigua ordenada (Tier 3)
    test('Subsecuencia ordenada no contigua (acrónimo) ffx -> firefox', () => {
        const results = Ranker.rankEntries('ffx', sampleCatalog, {});
        assert.ok(results.length > 0);
        assert.strictEqual(results[0].id, 'firefox.desktop');
    });

    test('Subsecuencia ordenada no contigua (acrónimo) kty -> kitty', () => {
        const results = Ranker.rankEntries('kty', sampleCatalog, {});
        assert.ok(results.length > 0);
        assert.strictEqual(results[0].id, 'kitty.desktop');
    });

    // 4. Coincidencia en comentario o keywords (Tier 4)
    test('Búsqueda por palabras clave o comentario (Tier 4)', () => {
        // 'terminal' coincide con comment/keywords de Kitty y Alacritty
        const results = Ranker.rankEntries('terminal', sampleCatalog, {});
        assert.ok(results.length >= 2);
        const ids = results.map(r => r.id);
        assert.ok(ids.includes('kitty.desktop'));
        assert.ok(ids.includes('alacritty.desktop'));
    });

    // 5. Tolerancia adaptativa por Levenshtein (Tier 5)
    test('Levenshtein adaptativo: len <= 2 no tolera errores', () => {
        // 'fx' no debe hacer fuzzy match con 'kate' o 'vlc' por distancia
        const results = Ranker.rankEntries('fx', sampleCatalog, {});
        // 'fx' es subsecuencia de firefox (Tier 3) pero no debe matchear gimp por distancia
        assert.ok(results.every(r => r.id === 'firefox.desktop'));
    });

    test('Levenshtein adaptativo: len 3-5 tolera hasta 1 error', () => {
        // 'firfox' (1 errata: falta 'e') debe encontrar 'Firefox'
        const results = Ranker.rankEntries('firfox', sampleCatalog, {});
        assert.ok(results.length > 0);
        assert.strictEqual(results[0].id, 'firefox.desktop');
    });

    test('Levenshtein adaptativo: len >= 6 tolera hasta 2 errores', () => {
        // 'fyrefoz' (2 errores: 'y' por 'i', 'z' por 'x')
        const results = Ranker.rankEntries('fyrefoz', sampleCatalog, {});
        assert.ok(results.length > 0);
        assert.strictEqual(results[0].id, 'firefox.desktop');
    });

    test('Levenshtein adaptativo: más de 2 errores no coincide', () => {
        // 'xxxxxxx' no debe coincidir con nada
        const results = Ranker.rankEntries('xxxxxxx', sampleCatalog, {});
        assert.strictEqual(results.length, 0);
    });

    // 6. Desempate por frecency score dentro del mismo tier
    test('Desempate por frecency dentro del mismo nivel de match', () => {
        // Kitty y Kate ambos son Tier 1 para 'k'
        const history1 = { 'kate.desktop': { score: 50 }, 'kitty.desktop': { score: 10 } };
        const res1 = Ranker.rankEntries('k', sampleCatalog, history1);
        assert.strictEqual(res1[0].id, 'kate.desktop');

        const history2 = { 'kate.desktop': { score: 10 }, 'kitty.desktop': { score: 90 } };
        const res2 = Ranker.rankEntries('k', sampleCatalog, history2);
        assert.strictEqual(res2[0].id, 'kitty.desktop');
    });

    return { total, passed, failed };
}

module.exports = run;
