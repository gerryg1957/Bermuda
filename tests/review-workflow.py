"""Exercise actual review controls and catalogue analysis cells using Qt 6.
QT_QPA_PLATFORM=offscreen python3 tests/review-workflow.py
"""
import os
os.environ.setdefault('QT_QPA_PLATFORM', 'offscreen')
from pathlib import Path
from PySide6.QtCore import QUrl, QMetaObject, Q_RETURN_ARG, Q_ARG, QObject
from PySide6.QtGui import QGuiApplication, QFont
from PySide6.QtQuick import QQuickWindow, QQuickItem
from PySide6.QtQml import QQmlEngine, QQmlComponent
from PySide6.QtTest import QTest

app = QGuiApplication([])
engine = QQmlEngine()
base = Path(__file__).resolve().parents[1]
component = QQmlComponent(engine)
component.setData(('''
import QtQuick
import QtQuick.Controls
import "''' + (base / 'bermuda-qt/src/qml').as_uri() + '''" as Bermuda
Item {
    id: root
    width: 1000; height: 850
    property string lastAction: ""
    QtObject {
        id: fake; objectName: "fakeController"
        property int savedOpens: 0
        property int starts: 0
        property int move_number: 0
        property int move_count: 264
        property string stones_json: "[]"
        property string sgf_tree_json: "{}"
        property string whole_game_report: "{}"
        property string whole_game_status: "Saved analysis opened · 141 / 265 positions"
        property bool whole_game_busy: false
        property bool whole_game_preparing: false
        property string whole_game_notice: ""
        property bool candidate_analysis_busy: false
        property bool katago_analysis_in_progress: false
        property bool matches: true
        property string error_message: ""
        property bool failSave: true
        property string saved: ""
        function previewWholeGameCandidate(turn, index, step, moves) {
            if (JSON.parse(moves).length && JSON.parse(moves)[0].Point?.x === 3) {
                error_message = "Occupied"
                return "{}"
            }
            return JSON.stringify({stones: [], nextPlayer: "White", step: step, moves: moves})
        }
        function saveWholeGameCandidate(turn, index, step, moves) {
            if (failSave) { error_message = "Study not saved"; return false }
            saved = JSON.stringify([turn, index, step, JSON.parse(moves)])
            return true
        }
        function wholeGameMatchesLoaded() { return matches }
        function reviewPlayerRanks() { return '{"date":"2026-12-09","black":"7k+","white":"7k+"}' }
        function analyseWholeGame() { starts++; whole_game_busy = true; whole_game_preparing = true; return true }
        function openLatestSavedAnalysis(positionOnly) { savedOpens++; return true }
        function pauseWholeGame() { whole_game_busy = false; whole_game_preparing = false; whole_game_status = "Paused — saved" }
    }
    Bermuda.GameAnalysisCell {
        id: cell; objectName: "analysisCell"
        width: 320; visible: false
        onRequested: function(action) { root.lastAction = action }
    }
    Bermuda.WholeGameReviewPanel {
        id: panel; objectName: "panel"
        anchors.fill: parent
        controller: fake
        gameIdentity: ({black: "pdn16836", white: "Me"})
        property int exits: 0
        onLeaveReview: exits++
        onNavigate: function(turn) { fake.move_number = turn }
    }
    function check(ok, message) { if (!ok) throw new Error(message) }
    function click(label) {
        const items = [panel]
        while (items.length) {
            const item = items.pop()
            if (item.text === label && item.visible && item.enabled) {
                item.clicked()
                return
            }
            for (const child of item.children) items.push(child)
        }
        throw new Error("Missing enabled control " + label)
    }
    function load() {
        let moves = [], results = [], decisions = []
        for (let i = 0; i < 264; ++i) moves.push({colour: i % 2 ? "White" : "Black", vertex: {Point: {x: 3, y: 15}}})
        for (let i = 0; i < 141; ++i) {
            results.push({turn_number: i, preferred_index: 0, current_player: i % 2 ? "White" : "Black", score_lead: Math.sin(i / 15) * 10,
                win_rate: 0.5, candidates: [{vertex: {Point: {x: 15, y: 15}}, visits: 1000, score_lead: 1.2, win_rate: 0.55}]})
            if (i > 0) decisions.push({move: i, player: i % 2 ? "Black" : "White", estimated_loss: [8.1, 10.6, 100.0][i % 3], win_loss: 60 - i / 10,
                score_before: 5, score_after: 0, win_before: 0.7, win_after: 0.5})
        }
        fake.whole_game_report = JSON.stringify({run_id: "saved", total: 265, completed: 141, complete: false,
            board_size: 19, visits: 1000, komi: 0.5, rules: "japanese", moves: moves, results: results, decisions: decisions})
        panel.beginReview()
    }
    function completeAnalysis() {
        let run = JSON.parse(fake.whole_game_report)
        while (run.results.length < run.total) {
            const turn = run.results.length
            run.results.push(Object.assign({}, run.results[turn - 1], {turn_number: turn}))
        }
        run.complete = true; run.completed = run.total
        fake.whole_game_report = JSON.stringify(run)
        fake.whole_game_status = "Saved analysis opened · 265 / 265 positions · japanese · komi 0.5 · 1000 visits"
        fake.whole_game_busy = false; fake.whole_game_preparing = false
    }
    function checkRecommendations() {
        const itemsToVisit = [panel]
        let finder, tabs, decision
        while (itemsToVisit.length) {
            const item = itemsToVisit.pop()
            if (item.objectName === "decisionFinder") finder = item
            if (item.objectName === "reviewTabs") tabs = item
            if (item.modelData && item.modelData.move === 12 && item.clicked) decision = item
            for (const child of item.children) itemsToVisit.push(child)
        }
        check(tabs.count === 2 && tabs.currentIndex === 0 && tabs.itemAt(0).text === "Candidates"
            && tabs.itemAt(1).text === "Summary" && !finder.checked, "Default Candidates")
        finder.checked = true
        check(decision.visible, "Significant moves expanded")
        decision.clicked()
        check(fake.move_number === 11 && !finder.checked && panel.currentDecision.move === 12,
            "Collapse at position before decision")
        panel.selectTurn(24)
        const run = JSON.parse(fake.whole_game_report)
        const result = run.results[24]
        result.candidates = [6, 3, 4, 5, 7, 8].map((x, i) => ({
            vertex: {Point: {x: x, y: 4}}, visits: 100 - i, score_lead: 1, win_rate: 0.55
        }))
        Object.assign(result.candidates[4], {focused: true, visits: 100000, ranking_visits: 1})
        result.preferred_index = 5
        fake.whole_game_report = JSON.stringify(run)
        const points = JSON.stringify(panel.candidatePoints)
        check(panel.candidatePoints.map(p => p.label).join("") === "ABCDE"
            && panel.candidatePoints[0].recommended && panel.candidatePoints[0].x === 8
            && panel.recommendations.map(c => c.sourceIndex).join() === "5,0,1,2,3"
            && panel.currentResult.candidates.length === 6, "Preferred A, original visits and retained evidence")
        const items = [panel], rows = []
        while (items.length) {
            const item = items.pop()
            if (item.visible && item.contentItem && item.contentItem.candidate) rows.push(item)
            for (const child of item.children) items.push(child)
        }
        check(rows.length === 5 && rows.find(r => r.index === 0).highlighted, "Default A")
        const b = rows.find(r => r.index === 1)
        b.clicked()
        check(b.highlighted && rows.filter(r => r.highlighted).length === 1
            && b.contentItem.description === "B · G5 · B +1.0 · 55.0% · 100"
            && JSON.stringify(panel.candidatePoints) === points, "Only the table selection changes")
        click("Investigate highlighted move")
        check(panel.previewActive && panel.chosenCandidate.sourceIndex === 0, "Investigate B by original index")
        panel.back()
        click("Investigate highlighted move")
        check(panel.chosenCandidate.sourceIndex === 5, "Back restores default A")
        panel.back()
        for (const target of panel.recommendations.slice(2)) {
            panel.selectCandidate(panel.recommendations.indexOf(target))
            click("Investigate highlighted move")
            check(panel.previewActive && panel.chosenCandidate.sourceIndex === target.sourceIndex,
                "Investigate " + target.letter)
            panel.back()
        }
        click("Why not this?")
        panel.boardClick(7, 14)
        check(panel.previewActive && panel.chosenCandidate.sourceIndex === 4
            && panel.recommendations.length === 5, "Reuse hidden refinement as trial")
        panel.back()
        result.candidates[5].vertex = "Pass"
        fake.whole_game_report = JSON.stringify(run)
        check(panel.candidatePoints.map(p => p.label).join("") === "BCDE", "Pass retains its letter without a marker")
        click("Investigate highlighted move")
        panel.back()
        for (const invalid of [null, 99]) {
            result.preferred_index = invalid
            fake.whole_game_report = JSON.stringify(run)
            check(!panel.investigationTarget && panel.candidatePoints.map(p => p.label).join("") === "BCDE"
                && !panel.candidatePoints.some(p => p.recommended), "No substitute preference")
            panel.selectCandidate(0)
            click("Investigate highlighted move")
            panel.back()
        }
    }
    function runTests(): string {
        load()
        check(panel.results.length === 141, "Partial graph available")
        panel.startAnalysis()
        check(panel.results.length === 141 && panel.reviewStatus.indexOf("Saved results remain available") >= 0, "Retain graph during startup")
        fake.pauseWholeGame()
        check(panel.results.length === 141, "Pause retains saved results")
        fake.whole_game_status = "Analysis stopped: connection failed. Completed positions remain saved."
        check(panel.reviewStatus.indexOf("connection failed") >= 0 && panel.hasReport, "Error keeps graph and explanation")
        fake.matches = false
        check(!panel.hasReport, "Do not display a different game's saved graph")
        fake.matches = true
        panel.positionOnly = true
        check(!panel.hasReport, "Do not mix whole-game and position-only scopes")
        panel.positionOnly = false
        panel.selectTurn(24)
        check(fake.move_number === 24 && panel.currentDecision.move === 25, "Decision shows board before played move")
        checkRecommendations()
        load()
        panel.selectTurn(24)
        const run = JSON.parse(fake.whole_game_report)
        const candidate = run.results[24].candidates[0]
        candidate.principal_variation = [candidate.vertex, "Pass", {Point: {x: 0, y: 0}}]
        run.results[24].candidates.push({vertex: {Point: {x: 3, y: 15}}, visits: 100000, ranking_visits: 20, score_lead: 1, win_rate: 0.5})
        fake.whole_game_report = JSON.stringify(run)
        panel.boardClick(15, 3)
        check(panel.previewStep === 3 && !panel.candidatePoints.length, "Select candidate on recorded board")
        panel.boardClick(4, 5)
        check(panel.experimenting && panel.previewStep === 3, "Direct reply at end")
        click("Undo")
        check(!panel.experimenting, "Undo restores engine stepping")
        click("Previous")
        click("Previous")
        panel.boardClick(3, 3)
        check(panel.startError === "Occupied" && !panel.manualMoves.length, "Rejected move leaves preview intact")
        panel.boardClick(4, 5)
        click("Pass")
        click("Undo")
        panel.boardClick(6, 7)
        const expected = [{Point: {x: 4, y: 13}}, {Point: {x: 6, y: 11}}]
        check(panel.previewState.moves === JSON.stringify(expected) && panel.previewState.step === 1
            && !panel.candidatePoints.length && !panel.playedMovePoint, "Undo and replace pass at intermediate step")
        click("Save variation to Study")
        check(panel.startError === "Study not saved" && panel.manualMoves.length === 2, "Failed save retains experiment")
        panel.back()
        check(!panel.previewActive && !panel.experimenting && panel.currentDecision.move === 25
            && fake.move_number === 24 && !fake.saved, "Return restores decision without saving")
        panel.back()
        check(panel.exits === 1, "Ordinary Back requests the previous activity")
        click("Investigate played move")
        check(panel.selectedCandidate === 1 && panel.previewActive, "Investigate saved played move")
        panel.boardClick(15, 3)
        check(panel.selectedCandidate === 1 && panel.manualMoves.length === 1, "Candidate point becomes a reply")
        panel.back()
        click("Why not this?")
        panel.boardClick(3, 3)
        check(panel.previewActive && !panel.choosingOwnMove, "Explicit trial selection")
        panel.boardClick(4, 5)
        check(panel.experimenting, "Continue an explicit trial")
        panel.back()
        panel.chooseCandidate(1)
        click("Previous")
        panel.boardClick(4, 5)
        check(panel.experimenting && panel.previewStep === 0, "Branch at step zero")
        click("Pass")
        panel.selectTurn(23)
        check(!panel.previewActive && !panel.experimenting && !fake.saved, "Navigation discards experiment")
        panel.selectTurn(24)
        click("Investigate highlighted move")
        panel.previewCandidate(1)
        click("Pass")
        run.completed++
        fake.whole_game_report = JSON.stringify(run)
        check(!panel.previewActive && !panel.experimenting, "A replaced report invalidates the experiment")
        click("Investigate highlighted move")
        panel.previewCandidate(1)
        click("Pass")
        fake.failSave = false
        click("Save variation to Study")
        check(fake.saved === JSON.stringify([24, 0, 1, ["Pass"]]) && !panel.previewActive, "Save prefix and manual suffix")
        panel.chooseCandidate(0)
        panel.previewCandidate(1)
        panel.saveCandidate(true)
        check(fake.saved === JSON.stringify([24, 0, 3, []]), "Save entire engine line")
        panel.chooseCandidate(0)
        panel.saveCandidate(false)
        check(fake.saved === JSON.stringify([24, 0, 1, []]), "Save only the first move")
        load()
        fake.whole_game_status = "Paused · 141 / 265 positions saved"
        return "PASS: saved graph, startup, pause, failure, history/scope guards, navigation and manual continuations"
    }
}
''').encode(), QUrl())
root = component.create()
if root is None:
    raise RuntimeError('\n'.join(e.toString() for e in component.errors()))
print(QMetaObject.invokeMethod(root, 'runTests', Q_RETURN_ARG(str)))
window = QQuickWindow()
window.resize(1000, 850)
root.setParentItem(window.contentItem())
window.show()
QTest.qWait(150)
cell = root.findChild(QObject, 'analysisCell')
action = cell.findChild(QObject, 'analysisAction')
for state, expected in [('none', 'analyse'), ('partial', 'resume'), ('complete', 'review')]:
    cell.setProperty('coverage', {'state': state, 'completed': 41, 'total': 265})
    assert action.property('enabled'), state
    QMetaObject.invokeMethod(action, 'clicked')
    assert root.property('lastAction') == expected
cell.setProperty('analysisBusy', True)
assert not action.property('enabled')
cell.setProperty('active', True)
assert action.property('enabled')
QMetaObject.invokeMethod(action, 'clicked')
assert root.property('lastAction') == 'progress'
cell.setProperty('active', False)
cell.setProperty('analysisBusy', False)
cell.setProperty('coverage', None)
assert not action.property('enabled'), 'An unknown status must not imply unanalysed'
cell.setProperty('errorText', 'Cannot read saved results')
QMetaObject.invokeMethod(action, 'clicked')
assert root.property('lastAction') == 'retry'
print('PASS: catalogue states, actions, busy lock and unknown/error status')

# Completed reviews keep one short status and the Analysis menu, with no idle Pause/progress.
QMetaObject.invokeMethod(root, 'completeAnalysis')
fake = root.findChild(QObject, 'fakeController')
panel = root.findChild(QQuickItem, 'panel')
progress = root.findChild(QQuickItem, 'analysisProgress')
pause = root.findChild(QQuickItem, 'pauseAnalysisButton')
resume = root.findChild(QQuickItem, 'resumeAnalysisButton')
status = root.findChild(QObject, 'reviewStatus')
assert status.property('text') == 'Analysis complete'
assert not progress.isVisible() and not pause.isVisible() and not resume.isVisible()
assert root.findChild(QObject, 'recordedMoveHeading').property('text') == 'Move 25 · Black played D16'
QMetaObject.invokeMethod(root.findChild(QObject, 'openSavedAction'), 'triggered')
assert fake.property('savedOpens') == 1
settings = root.findChild(QQuickItem, 'reviewSettings')
QMetaObject.invokeMethod(root.findChild(QObject, 'analysisSettingsAction'), 'triggered')
assert settings.isVisible() and resume.isVisible()
QMetaObject.invokeMethod(root.findChild(QObject, 'analysisSettingsAction'), 'triggered')
starts = fake.property('starts')
QMetaObject.invokeMethod(root.findChild(QObject, 'reanalyseAction'), 'triggered')
assert fake.property('starts') == starts + 1
assert pause.isVisible() and progress.isVisible() and not resume.isVisible()
QMetaObject.invokeMethod(pause, 'clicked')
assert not fake.property('whole_game_busy')
# A failed reanalysis of a complete report must still show its error.
fake.setProperty('whole_game_status', 'Analysis stopped: connection failed. Completed positions remain saved.')
assert 'connection failed' in status.property('text')
QMetaObject.invokeMethod(root, 'completeAnalysis')
metric = root.findChild(QObject, 'graphMetric')
metric.setProperty('currentIndex', 1)
QMetaObject.invokeMethod(metric, 'activated', Q_ARG(int, 1))
assert panel.property('showWinRate')
metric.setProperty('currentIndex', 0)
QMetaObject.invokeMethod(metric, 'activated', Q_ARG(int, 0))
assert not panel.property('showWinRate')
print('PASS: complete/failed/busy states, combined move heading, Analysis menu, direct Pause and graph selector')

graph = root.findChild(QQuickItem, 'reviewGraph')
scroll = root.findChild(QQuickItem, 'decisionList')

# Candidate investigation must not expose stderr or move the graph as engine
# diagnostics change. Exercise both local startup and a remote reconnect.
panel.setProperty('investigatingMove', 'White S17')
panel.setProperty('deeperRequested', True)
fake.setProperty('candidate_analysis_busy', True)
fake.setProperty('whole_game_busy', True)
QTest.qWait(50)
investigation_graph_y = graph.mapToItem(root, 0, 0).y()
for diagnostic in [
    'Starting the engine (2 s): OpenCL backend thread 0: Model name: ' + 'kata1-b18c384-' * 30,
    'Starting the engine (11 s): Started, ready to begin handling requests',
    'Waiting for the engine (20 s): katago-remote: renewing the connection…',
]:
    fake.setProperty('whole_game_status', diagnostic)
    QTest.qWait(50)
    assert status.property('text') == 'Investigating White S17…'
    assert fake.property('whole_game_status') == diagnostic, 'Retain diagnostics for the tooltip'
    assert abs(graph.mapToItem(root, 0, 0).y() - investigation_graph_y) <= 1
assert pause.isVisible() and pause.property('text') == 'Stop'
fake.setProperty('whole_game_status', 'Stopping candidate analysis; previous results retained…')
assert status.property('text') == 'Stopping investigation…'
fake.setProperty('whole_game_busy', False)
fake.setProperty('candidate_analysis_busy', False)
fake.setProperty('whole_game_status', 'Deeper candidate analysis saved')
assert status.property('text') == 'Investigation complete'
fake.setProperty('whole_game_status', 'Connection failed while investigating S17')
assert 'Connection failed' in status.property('text'), 'Do not hide investigation failures'
panel.setProperty('investigatingMove', '')
panel.setProperty('deeperRequested', False)
fake.setProperty('whole_game_busy', True)
fake.setProperty('whole_game_status', 'Waiting for the engine (4 s): GPU diagnostic output')
assert status.property('text') == 'Analysing game…'
fake.setProperty('whole_game_status', '142 / 265 positions saved · 100 positions/min · about 1 min remaining')
assert status.property('text') == fake.property('whole_game_status'), 'Retain useful whole-game progress'
QMetaObject.invokeMethod(root, 'completeAnalysis')
print('PASS: investigation status, stable graph during diagnostics, stop/completion/failure and whole-game progress')

finder = root.findChild(QQuickItem, 'decisionFinder')
finder.setProperty('checked', True)
for width, height, size in [(1000, 850, 10), (640, 650, 10), (1000, 900, 16)]:
    font = QFont(); font.setPointSize(size)
    panel.setProperty('font', font)
    root.setWidth(width); root.setHeight(height); window.resize(width, height)
    QTest.qWait(100)
    assert scroll.height() >= 200, (width, height, size, scroll.height())
    graph_y = graph.mapToItem(root, 0, 0).y()
    flick = scroll.property('contentItem')
    flick.setProperty('contentY', 280)
    QTest.qWait(100)
    offset = flick.property('contentY')
    finder.setProperty('checked', False)
    QTest.qWait(50)
    assert root.findChild(QQuickItem, 'reviewDetails').isVisible()
    finder.setProperty('checked', True)
    QTest.qWait(50)
    assert abs(flick.property('contentY') - offset) <= 1
    assert graph.mapToItem(root, 0, 0).y() == graph_y
    assert graph_y >= 0 and graph_y + graph.height() < height
    assert scroll.mapToItem(root, 0, 0).y() + scroll.height() <= height
    # Varying digit counts must not move individual rows or their headings.
    # Repeater delegates belong to the visual tree, not the QObject parent tree.
    visual_items, pending = [], [panel]
    while pending:
        item = pending.pop()
        visual_items.append(item)
        pending.extend(item.childItems())
    for column in ('Move', 'Colour', 'Loss', 'Win'):
        heading = root.findChild(QQuickItem, 'decision' + column + 'Heading')
        cells = [item for item in visual_items if item.objectName() == 'decision' + column + 'Cell']
        assert len(cells) == 20
        heading_left = heading.mapToItem(panel, 0, 0).x()
        for cell in cells:
            cell_left = cell.mapToItem(panel, 0, 0).x()
            assert abs(cell_left - heading_left) <= 1, (width, size, column, cell_left, heading_left)
            assert abs(cell.width() - heading.width()) <= 1, (width, size, column, cell.width(), heading.width())
    if os.environ.get('BERMUDA_REVIEW_CAPTURE'):
        window.grabWindow().save('/tmp/bermuda-review-' + str(width) + '.png')
settings = root.findChild(QQuickItem, 'reviewSettings')
settings.setProperty('visible', True)
QTest.qWait(100)
assert scroll.height() >= 80
assert scroll.mapToItem(root, 0, 0).y() + scroll.height() <= root.height(), 'Expanded settings must fit a short window'
settings.setProperty('visible', False)
QTest.qWait(100)
assert graph.isVisible(), 'Closing settings restores the saved graph'
print('PASS: compact review leaves at least 200px for details, pins graph and wraps controls with enlarged fonts')
print('PASS: decision rows align with headings across varied digit counts, window widths and font sizes')
window.close()
root.deleteLater()
app.processEvents()
