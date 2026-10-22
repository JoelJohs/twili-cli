const fs = require('fs');
const vm = require('vm');
const path = require('path');

/**
 * Carga un archivo JavaScript de QML (.pragma library) eliminando directivas de pragma
 * y ejecutándolo en el contexto de Node.js mediante CommonJS module wrapper estándar.
 *
 * @param {string} filePath Ruta al archivo .js
 * @returns {object} Las exportaciones del módulo
 */
function loadQmlModule(filePath) {
    const absolutePath = path.resolve(filePath);
    let code = fs.readFileSync(absolutePath, 'utf8');

    // Remover directivas '.pragma library'
    code = code.replace(/^\s*\.pragma\s+[^\r\n]*(\r?\n)?/gm, '');

    const moduleObj = { exports: {} };
    const wrapper = `(function (exports, require, module, __filename, __dirname) {\n${code}\n})`;
    const compiledWrapper = vm.runInThisContext(wrapper, { filename: absolutePath });
    compiledWrapper(moduleObj.exports, require, moduleObj, absolutePath, path.dirname(absolutePath));

    return moduleObj.exports;
}

module.exports = { loadQmlModule };
