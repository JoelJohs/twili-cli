const fs = require('fs');
const vm = require('vm');
const path = require('path');

/**
 * Carga un archivo JavaScript de QML (.pragma library) eliminando directivas de pragma
 * y ejecutándolo en un contexto aislado de vm con soporte para CommonJS exports.
 *
 * @param {string} filePath Ruta al archivo .js
 * @param {object} customContext Contexto opcional a inyectar en el sandbox
 * @returns {object} Las exportaciones del módulo
 */
function loadQmlModule(filePath, customContext = {}) {
    const absolutePath = path.resolve(filePath);
    let code = fs.readFileSync(absolutePath, 'utf8');

    // Remover '.pragma library' o cualquier otra directiva .pragma inicial
    code = code.replace(/^\s*\.pragma\s+[^\r\n]*(\r?\n)?/gm, '');

    const moduleObj = { exports: {} };
    const sandbox = {
        console,
        setTimeout,
        clearTimeout,
        setInterval,
        clearInterval,
        module: moduleObj,
        exports: moduleObj.exports,
        require,
        __filename: absolutePath,
        __dirname: path.dirname(absolutePath),
        ...customContext,
    };
    sandbox.global = sandbox;

    const script = new vm.Script(code, { filename: absolutePath });
    const vmContext = vm.createContext(sandbox);
    script.runInContext(vmContext);

    return moduleObj.exports;
}

module.exports = { loadQmlModule };
