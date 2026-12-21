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
  gameController: {loadGame(path, id) { assert.equal(path, context.gameList.projectPath); assert.equal(id, 42); return loadOK }, error_message: 'fixture load error'},
  goBoard: {}, wholeGameReview: {startAnalysis() { calls.push('resume') }}
};
vm.createContext(context);
const open = vm.runInContext('(' + handler + ')', context);
function run(action, expected) {
  calls = []; loadOK = true; replaceOK = true;
  open({gameId: 42, analysisAction: action});
  assert.deepEqual(calls, expected);
  assert.equal(context.boardPane.selectedGame.fromMyGames, context.gameList.showingMyGames);
}
Object.assign(context.gameList, {showingMyGames: false, projectPath: '/professional'});
run(undefined, ['prepare', 'board', 'study']);
Object.assign(context.gameList, {showingMyGames: true, projectPath: '/my-games'});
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
const leave = source.match(/onLeaveReview: (\{[\s\S]*?\n            \})/)[1];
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
const saved = source.match(/onSavedContinuation: (\{[\s\S]*?\n            \})/)[1];
const handover = vm.runInContext('(function() ' + saved + ')', context);
const back = vm.runInContext('(' + source.match(/function studyBack\(\) \{[\s\S]*?\n    \}/)[0] + ')', context);
Object.assign(context.root, {
  studyPaneMode: 'document', josekiSearchUi: null,
  reviewToStudy: vm.runInContext('(' + source.match(/function reviewToStudy\(\) \{[\s\S]*?\n    \}/)[0] + ')', context),
  trialTool(tool) { this.wholeGameReviewActive = false; calls.push(tool) }, trialHome() { calls.push('home') },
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

// Same turn, different structural nodes. Tree clicks always cancel previews,
// including a click on the selected decision while a reply is pending.
const selectTreeNode = vm.runInContext('(' + source.match(/function selectTreeNode\(nodeId\) \{[\s\S]*?\n    \}/)[0] + ')', context);
context.boardPane.clearContinuationMap = () => {};
context.boardPane.investigatingSearch = false;
context.wholeGameReview.returnToGamePosition = () => calls.push('restore');
context.gameController.sgf_tree_current_node = 5;
context.gameController.showReviewNode = id => id === 6;
context.gameController.showStudyStructureNode = id => { calls.push(id); return true };
for (const origin of ['home', 'report', 'map', 'horrors']) {
  calls = [];
  Object.assign(context.root, {
    wholeGameReviewActive: true, personalReportActive: false,
    reviewFromPersonalReport: origin === 'report',
    reviewFromMoveMap: origin === 'map', reviewFromHorrors: origin === 'horrors'
  });
  selectTreeNode(5);
  assert.deepEqual(calls, ['restore']);
  selectTreeNode(6);
  assert.equal(context.wholeGameReview.selectedTurn, 24);
  assert.equal(context.root.wholeGameReviewActive, true);
  selectTreeNode(7);
  assert.equal(context.root.wholeGameReviewActive, false);
  assert.deepEqual(calls, ['restore', 'restore', 'board', 'restore', 'notes', 7, 'board']);
  calls = [];
  back();
  assert.equal(context.root.personalReportActive, origin !== 'home');
  assert.deepEqual(calls, origin === 'report' ? [] : [origin]);
}
context.wholeGameReview.positionOnly = true;
context.root.wholeGameReviewActive = true;
selectTreeNode(6);
assert.equal(context.root.wholeGameReviewActive, false);
console.log('PASS: tree trial cancellation, compatible navigation, sibling and position exits, contextual Back');


// Preparing either scope and viewing either saved scope must never submit work.
Object.assign(context, {katagoKomiField: {text: '6.5'}, uiSettings: {katagoVisitBudget: 400}});
Object.assign(context.gameController, {komi: '6.5', whole_game_busy: false, katago_analysis_in_progress: false});
Object.assign(context.wholeGameReview, {
  beginReview() { calls.push(this.positionOnly ? 'position' : 'game') },
  preparePosition(visits, komi) { calls.push([visits, komi]) },
  openSavedAnalysis() { calls.push('saved') }
});
for (const [name, argument, expected] of [
  ['openPositionReview', false, ['position', [400, '6.5']]],
  ['openPositionReview', true, ['position', 'saved']],
  ['openWholeGameReview', true, ['game']],
  ['openWholeGameReview', undefined, ['game', 'saved']]
]) {
  calls = [];
  const begin = source.indexOf('function ' + name + '(');
  const end = source.indexOf('\n    }', begin);
  vm.runInContext('(' + source.slice(begin, end + 6) + ')', context)(argument);
  assert.deepEqual(calls, expected);
}
console.log('PASS: preparing analysis and reading saved results in both scopes');
