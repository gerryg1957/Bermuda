// Exercise the actual catalogue -> Study -> review route from Main.qml.
const fs = require('fs'), vm = require('vm'), assert = require('node:assert/strict');
const source = fs.readFileSync('bermuda-qt/src/qml/Main.qml', 'utf8');
const start = source.indexOf('onGameSelected: function(game) {') + 'onGameSelected: '.length;
const end = source.indexOf('\n            SplitView.minimumWidth:', start);
const handler = source.slice(start, end).trim();
let calls, loadOK, replaceOK;
const context = {
  console,
  root: {navigationTrial: true, prepareStudyReplacement() { calls.push('prepare'); return replaceOK },
    finishStudyReplacement() { calls.push('study') }, cancelStudyReplacement() { calls.push('cancel') },
    openWholeGameReview() { calls.push('review') }},
  gameList: {showingMyGames: true, projectPath: '/my-games', clearSearchResults() {}},
  boardPane: {clearMatchNavigation() {}, resetPatternSelection() {}, applyLoadedPosition() { calls.push('board') }},
  gameController: {loadGame(path, id) { assert.equal(path, '/my-games'); assert.equal(id, 42); return loadOK }, error_message: 'fixture load error'},
  goBoard: {}, wholeGameReview: {startAnalysis() { calls.push('resume') }}
};
vm.createContext(context);
const open = vm.runInContext('(' + handler + ')', context);
function run(action, expected) {
  calls = []; loadOK = true; replaceOK = true;
  open({gameId: 42, analysisAction: action});
  assert.deepEqual(calls, expected);
  assert.equal(context.boardPane.selectedGame.fromMyGames, true);
}
run(undefined, ['prepare', 'board', 'study']);
run('review', ['prepare', 'board', 'study', 'review']);
run('progress', ['prepare', 'board', 'study', 'review']);
run('analyse', ['prepare', 'board', 'study', 'review']); // Settings checked before first run.
run('resume', ['prepare', 'board', 'study', 'review', 'resume']); // Saved settings restored first.
calls = []; replaceOK = false;
open({gameId: 42, analysisAction: 'resume'});
assert.deepEqual(calls, ['prepare']);
calls = []; replaceOK = true; loadOK = false;
context.console = {warn() {}};
open({gameId: 42, analysisAction: 'resume'});
assert.deepEqual(calls, ['prepare', 'cancel']);
console.log('PASS: normal Study entry, review/start/resume/progress routes and failed replacement/load');

// Back from a trial is handled by the panel. Only ordinary Back emits leaveReview.
const leave = source.match(/onLeaveReview: (\{[\s\S]*?\n        \})/)[1];
const leaveReview = vm.runInContext('(function() ' + leave + ')', context);
context.moveMapDialog = {returnToCollection() { calls.push('map') }};
context.horrorsDialog = {returnToCollection() { calls.push('horrors') }};
context.gameController.move_number = 24;
for (const origin of ['study', 'report', 'map', 'horrors']) {
  calls = [];
  Object.assign(context.root, {
    wholeGameReviewActive: true, personalReportActive: false,
    reviewFromPersonalReport: origin === 'report',
    reviewFromMoveMap: origin === 'map', reviewFromHorrors: origin === 'horrors'
  });
  leaveReview();
  assert.equal(context.root.wholeGameReviewActive, false);
  assert.equal(context.root.personalReportActive, origin !== 'study');
  if (origin === 'report') assert.equal(context.root.lastReportMove, 24);
  assert.deepEqual(calls, ['map', 'horrors'].includes(origin) ? [origin] : []);
}
console.log('PASS: Back to Study, Report Card, Move Map and Chamber of Horrors');

// Drive the saved-line handover and Study Back handlers with the same origins.
const saved = source.match(/onSavedContinuation: (\{[\s\S]*?\n        \})/)[1];
const handover = vm.runInContext('(function() ' + saved + ')', context);
const back = vm.runInContext('(' + source.match(/function studyBack\(\) \{[\s\S]*?\n    \}/)[0] + ')', context);
Object.assign(context.root, {
  studyPaneMode: 'document', josekiSearchUi: null,
  trialTool(tool) { calls.push(tool) }, trialHome() { calls.push('home') },
  trialReturnToSource() { calls.push('source') }
});
for (const origin of ['home', 'report', 'map', 'horrors']) {
  calls = [];
  Object.assign(context.root, {
    wholeGameReviewActive: true, personalReportActive: false,
    reviewFromPersonalReport: origin === 'report',
    reviewFromMoveMap: origin === 'map', reviewFromHorrors: origin === 'horrors'
  });
  let hasStart = true;
  context.gameController.returnToStudyStart = () => {
    const available = hasStart;
    hasStart = false;
    return available;
  };
  handover();
  assert.equal(context.root.wholeGameReviewActive, false);
  assert.deepEqual(calls, ['board', 'notes']);
  context.boardPane.sgfEditTool = 'move';
  calls = [];
  back();
  assert.equal(context.boardPane.sgfEditTool, '');
  assert.deepEqual(calls, ['board']);
  assert.equal(context.root.personalReportActive, false);
  calls = [];
  back();
  assert.equal(context.root.personalReportActive, origin !== 'home');
  assert.deepEqual(calls, origin === 'report' ? [] : [origin]);
}
calls = [];
handover();
context.boardPane.selectedGame = {gameId: 43};
back();
assert.equal(calls.at(-1), 'home');
context.boardPane.investigatingSearch = true;
context.boardPane.searchSourceGame = context.boardPane.selectedGame;
context.boardPane.selectedGame = {gameId: 44, fromSearchResults: true};
back();
assert.equal(calls.at(-1), 'source');
context.boardPane.selectedGame = context.boardPane.searchSourceGame;
back();
assert.equal(calls.at(-1), 'home');
console.log('PASS: saved variation, decision Back, workspace Back and replacement');
