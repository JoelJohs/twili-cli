const fs = require('fs');
const path = require('path');

const testDir = __dirname;
let testFiles = process.argv.slice(2);

if (testFiles.length === 0) {
    testFiles = fs.readdirSync(testDir)
        .filter(f => f.startsWith('test_') && f.endsWith('.js'))
        .sort()
        .map(f => path.join(testDir, f));
}

let totalTests = 0;
let passedTests = 0;
let failedTests = 0;

for (const file of testFiles) {
    const resolved = path.resolve(file);
    console.log(`\n=== Running ${path.basename(resolved)} ===`);
    try {
        delete require.cache[resolved];
        const testSuite = require(resolved);
        if (typeof testSuite === 'function') {
            const stats = testSuite();
            if (stats) {
                totalTests += (stats.total || 0);
                passedTests += (stats.passed || 0);
                failedTests += (stats.failed || 0);
            }
        } else if (testSuite && typeof testSuite.run === 'function') {
            const stats = testSuite.run();
            if (stats) {
                totalTests += (stats.total || 0);
                passedTests += (stats.passed || 0);
                failedTests += (stats.failed || 0);
            }
        }
    } catch (err) {
        console.error(`FAILED test execution in ${path.basename(resolved)}:`, err);
        failedTests++;
        totalTests++;
    }
}

console.log(`\n----------------------------------------`);
console.log(`Summary: ${passedTests} passed, ${failedTests} failed, ${totalTests} total.`);
console.log(`----------------------------------------`);

if (failedTests > 0) {
    process.exit(1);
}
