// Run with node tests/startup-recovery.cjs. Exercise the QML handlers with
// disposable in-memory paths and simulated catalogue completions.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const qml = name => fs.readFileSync('bermuda-qt/src/qml/' + name + '.qml', 'utf8');
const main = qml('Main');
const list = qml('GameList');

function block(source, marker) {
    const start = source.indexOf(marker);
    assert.ok(start >= 0, marker);
    const indent = source.slice(source.lastIndexOf('\n', start) + 1, start);
    const end = source.indexOf('\n' + indent + '}', start);
    assert.ok(end > start);
    return source.slice(start, end + indent.length + 2);
}

const valid = new Set();
const present = new Set();
const ctx = vm.createContext({
    managedProjectPath: '/managed', legacyManagedProjectPath: '/legacy',
    uiSettings: { knownDatabasePathsJson: '[]' },
    gameController: {
        projectExists: path => valid.has(path),
        projectPathPresent: path => present.has(path)
    },
    gameList: { projectLoaded: true, databaseProjectLoaded: false },
    clearProjectSelection() {}, showBrowserTab() {}
});
ctx.root = ctx;
for (const name of ['defaultDatabasePath', 'startupDatabasePath', 'finishStartupIfReady',
                    'openDatabasePath', 'rememberDatabase']) {
    vm.runInContext(block(main, 'function ' + name + '('), ctx);
}

assert.equal(ctx.startupDatabasePath(), ''); // first run
present.add('/managed'); // incomplete or inaccessible
assert.equal(ctx.startupDatabasePath(), '/managed');
valid.add('/legacy');
assert.equal(ctx.startupDatabasePath(), '/legacy');
valid.add('/managed');
assert.equal(ctx.startupDatabasePath(), '/managed');
valid.clear();
present.clear();
ctx.rememberDatabase('/managed');
ctx.rememberDatabase('/other');
valid.add('/other');
ctx.projectPath = ctx.startupDatabasePath();
assert.equal(ctx.projectPath, '/managed'); // missing, no silent switch
const before = ctx.uiSettings.knownDatabasePathsJson;

function handler(name) {
    return vm.runInContext('(function() ' + block(main, name + ': ').slice(name.length + 2) + ')', ctx);
}
ctx.databaseLoadFailed = handler('onDatabaseLoadFailed');
const changed = handler('onDatabaseProjectLoadedChanged');
const finish = vm.runInContext('(' + block(list, 'function onLoadFinished(success)') + ')', ctx);
function complete(success) {
    finish(success);
    ctx.gameList.databaseProjectLoaded = ctx.databaseProjectLoaded;
    if (success) changed();
}

ctx.startupMode = 'loading';
ctx.startupMinimumElapsed = false;
complete(false);
assert.equal(ctx.startupMode, 'failed');
ctx.startupMinimumElapsed = true;
ctx.finishStartupIfReady();
assert.equal(ctx.startupMode, 'failed'); // My Games and timer cannot dismiss failure
assert.equal(ctx.uiSettings.knownDatabasePathsJson, before);

valid.add('/corrupt'); // valid project structure, unreadable catalogue
assert.ok(ctx.openDatabasePath('/corrupt'));
assert.equal(ctx.startupMode, 'loading');
complete(false);
assert.equal(ctx.startupMode, 'failed');
assert.equal(ctx.uiSettings.knownDatabasePathsJson, before);
assert.ok(ctx.openDatabasePath('/other'));
complete(true);
assert.equal(ctx.startupMode, 'ready');
assert.equal(ctx.startupDatabasePath(), '/managed');
complete(false);
assert.equal(ctx.startupMode, 'ready'); // later errors stay in the workspace

ctx.startupMode = 'loading';
ctx.startupMinimumElapsed = false;
complete(true);
assert.equal(ctx.startupMode, 'loading');
ctx.startupMinimumElapsed = true;
ctx.finishStartupIfReady();
assert.equal(ctx.startupMode, 'ready');

ctx.startupMode = 'failed';
const recovery = main.slice(main.indexOf('text: qsTr("Open another database…")'));
assert.match(recovery, /onClicked: databaseChooser\.open\(\)/);
const skip = recovery.slice(recovery.indexOf('text: qsTr("Continue without database")'));
vm.runInContext(block(skip, 'onClicked: {'), ctx);
assert.equal(ctx.projectPath, '');
assert.equal(ctx.startupMode, 'ready');
assert.equal(ctx.startupDatabasePath(), '/managed');
