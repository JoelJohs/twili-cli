const assert = require('assert');
const fs = require('fs');
const path = require('path');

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

    console.log('Testing Theme Tokens & Roles (No Regresion)...');

    const themePath = path.resolve(__dirname, '../../../src/quickshell/files/twili/theme/Theme.qml');
    const content = fs.readFileSync(themePath, 'utf8');

    // Helper para extraer el valor o expresión de una propiedad en Theme.qml
    function getPropDefinition(propName) {
        // Matches: property <type> <name>: <value> or readonly property <type> <name>: <value>
        const regex = new RegExp(`(?:readonly\\s+)?property\\s+([\\w<>]+)\\s+${propName}\\s*:\\s*([^\\n\\r]+)`);
        const match = content.match(regex);
        return match ? { type: match[1], value: match[2].trim() } : null;
    }

    // 1. Invariantes preexistentes (No regresión en valores de color existentes)
    test('Conserva valores y claves preexistentes de color', () => {
        const expectedLegacy = {
            mode: '"dark"',
            primary: '"#d7bafb"',
            on_primary: '"#3c255a"',
            primary_container: '"#543b72"',
            on_primary_container: '"#f0ddff"',
            secondary: '"#cfc2da"',
            surface: '"#151218"',
            on_surface: '"#e7e0e8"',
            surface_variant: '"#4a454e"',
            on_surface_variant: '"#ccc4cf"',
            surface_container: '"#211e24"',
            surface_container_high: '"#2c292f"',
            outline: '"#958e99"',
            outline_variant: '"#4a454e"',
            background: '"#151218"',
            on_background: '"#e7e0e8"',
            error: '"#ffb4ab"',
            on_error: '"#690005"',
        };

        for (const [key, expectedVal] of Object.entries(expectedLegacy)) {
            const def = getPropDefinition(key);
            assert.ok(def, `Propiedad existente ${key} no encontrada en Theme.qml`);
            assert.strictEqual(def.value, expectedVal, `Valor de ${key} cambió: esperado ${expectedVal}, actual ${def.value}`);
        }
    });

    // 2. Roles de superficie normalizados
    test('Superficies normalizadas mapeadas a los tokens de colors.json', () => {
        const surfaces = {
            surfaceBase: 'theme.background',
            surfaceLow: 'theme.surface',
            surfaceContainer: 'theme.surface_container',
            surfaceHigh: 'theme.surface_container_high',
            surfaceHighest: 'theme.surface_variant',
        };

        for (const [key, expectedVal] of Object.entries(surfaces)) {
            const def = getPropDefinition(key);
            assert.ok(def, `Superficie ${key} no encontrada`);
            assert.strictEqual(def.value, expectedVal);
        }
    });

    // 3. Aliases camelCase para ergonomía
    test('Aliases camelCase para colores esenciales', () => {
        assert.strictEqual(getPropDefinition('onSurface').value, 'theme.on_surface');
        assert.strictEqual(getPropDefinition('onSurfaceVariant').value, 'theme.on_surface_variant');
        assert.strictEqual(getPropDefinition('outlineVariant').value, 'theme.outline_variant');
        assert.strictEqual(getPropDefinition('primaryContainer').value, 'theme.primary_container');
        assert.strictEqual(getPropDefinition('onPrimary').value, 'theme.on_primary');
    });

    // 4. Tokens de radios
    test('Escala de radios con nombre (radiusSm, radiusMd, radiusLg, radiusXl, radiusFull)', () => {
        assert.strictEqual(getPropDefinition('radiusSm').value, '4');
        assert.strictEqual(getPropDefinition('radiusMd').value, '8');
        assert.strictEqual(getPropDefinition('radiusLg').value, '16');
        assert.strictEqual(getPropDefinition('radiusXl').value, '24');
        assert.strictEqual(getPropDefinition('radiusFull').value, '9999');
    });

    // 5. Espaciado y padding
    test('Tokens de espaciado y padding con nombre', () => {
        assert.strictEqual(getPropDefinition('spacingXs').value, '4');
        assert.strictEqual(getPropDefinition('spacingSm').value, '8');
        assert.strictEqual(getPropDefinition('spacingMd').value, '12');
        assert.strictEqual(getPropDefinition('spacingLg').value, '16');
        assert.strictEqual(getPropDefinition('spacingXl').value, '24');

        assert.strictEqual(getPropDefinition('paddingXs').value, '4');
        assert.strictEqual(getPropDefinition('paddingSm').value, '8');
        assert.strictEqual(getPropDefinition('paddingMd').value, '12');
        assert.strictEqual(getPropDefinition('paddingLg').value, '16');
        assert.strictEqual(getPropDefinition('paddingXl').value, '24');
    });

    // 6. Tipografía
    test('Tokens de tamaños de tipografía con nombre', () => {
        assert.strictEqual(getPropDefinition('fontSizeCaption').value, '11');
        assert.strictEqual(getPropDefinition('fontSizeSm').value, '12');
        assert.strictEqual(getPropDefinition('fontSizeBody').value, '13');
        assert.strictEqual(getPropDefinition('fontSizeSubheading').value, '14');
        assert.strictEqual(getPropDefinition('fontSizeTitle').value, '16');
        assert.strictEqual(getPropDefinition('fontSizeHeadline').value, '20');
        assert.strictEqual(getPropDefinition('fontFamily').value, '"sans-serif"');
    });

    // 7. Animaciones y curvas
    test('Tokens de duración de animación y curvas estándar y expresivas', () => {
        assert.strictEqual(getPropDefinition('animDurationFast').value, '150');
        assert.strictEqual(getPropDefinition('animDurationNormal').value, '200');
        assert.strictEqual(getPropDefinition('animDurationSlow').value, '350');
        assert.strictEqual(getPropDefinition('animDurationOvershoot').value, '500');
        assert.strictEqual(getPropDefinition('easingOutCubic').value, 'Easing.OutCubic');
        assert.strictEqual(getPropDefinition('easingEmphasized').value, 'Easing.OutBack');
    });

    // 8. Medidas de isla/píldora
    test('Medidas de isla/píldora con valores equivalentes a la shell', () => {
        assert.strictEqual(getPropDefinition('pillHeight').value, '34');
        assert.strictEqual(getPropDefinition('itemHeight').value, '48');
        assert.strictEqual(getPropDefinition('pillPadding').value, '8');
        assert.strictEqual(getPropDefinition('pillPaddingHorizontal').value, '12');
        assert.strictEqual(getPropDefinition('pillPaddingVertical').value, '6');
    });

    return { total, passed, failed };
}

module.exports = run;
