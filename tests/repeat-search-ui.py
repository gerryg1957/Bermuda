"""Exercise the real QML workflow functions with deterministic document/search doubles.

Run with PySide6 and QT_QPA_PLATFORM=offscreen. No database or KataGo needed.
"""
import os
os.environ.setdefault('QT_QPA_PLATFORM', 'offscreen')
from pathlib import Path
import json
from PySide6.QtCore import QUrl, QMetaObject
from PySide6.QtGui import QGuiApplication
from PySide6.QtQuick import QQuickWindow
from PySide6.QtTest import QTest
from PySide6.QtQml import QQmlEngine, QQmlComponent
import shiboken6

base = Path(__file__).resolve().parents[1]
main = (base / 'bermuda-qt/src/qml/Main.qml').read_text()
def function(name):
    start = main.index('            function ' + name + '(')
    end = main.index('\n            }', start) + len('\n            }')
    return main[start:end]
start = main.index('            property string previousSearchProjectPath:')
end = main.index('\n            property bool comparingContinuations:', start)
workflow = main[start:end]
for name in ('beginSearchSession', 'searchSelectedPattern', 'beginNewSearch', 'adjustSearchArea'):
    workflow += '\n' + function(name)
# Include the actual wrapping controls as well as the workflow functions.
actions_start = main.rfind('                        Flow {', 0, main.index('text: qsTr("Search this position")'))
actions_end = main.index('                                                         RowLayout {\n                                                             id: patternStatusRow', actions_start)
actions = main[actions_start:actions_end].replace('Flow {', 'Flow {\n id: patternActions; objectName: "patternActions"', 1)
qml = '''
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "PreviousMatch.js" as PreviousMatch
Item {
    id: root
    width: 640; height: 400
    property bool playingGame: false
    property var josekiSearchUi: null
    QtObject { id: studyToolsTabs; property int currentIndex: 1 }
    ColumnLayout { width: parent.width; ACTIONS }
    property real actionHeight: patternActions.implicitHeight
    property string studyPaneMode: "document"
    property bool includeHandicapGames: true
    property bool studyWorkspaceActive: true
    property bool patternResultsWorkspaceIsStudy: true
    readonly property bool patternSearchBusy: gameList.searchInProgress || boardPane.previousMatchActive
    property alias move: gameController.move_number
    property alias node: gameController.sgf_tree_current_node
    property alias document: gameController.document
    property alias active: boardPane.previousMatchActive
    property alias message: boardPane.previousMatchMessage
    property alias queries: gameList.queries
    property alias stale: boardPane.searchPositionChanged
    property alias sourceMove: boardPane.searchSourceMoveNumber
    property alias cacheClears: gameList.cacheClears
    property alias results: gameList.searchHasRun
    property alias validArea: goBoard.patternSelectionValid
    property alias selecting: boardPane.selectingPattern
    function showPatternResults() {}
    function startFind() { boardPane.findPreviousMatch() }
    function returnFromResult() {
        gameController.document = "result"
        boardPane.selectedGame = {id: "result"}
        gameController.showPosition(20)
        if (!boardPane.restorePreviousMatchStart()) throw Error("restore failed")
    }
    function repeatEarlier() {
        gameController.showPosition(5)
        boardPane.searchSelectedPattern(boardPane.repeatSearchProjectPath)
    }
    function changeArea() { boardPane.adjustSearchArea() }
    function newArea() { boardPane.beginNewSearch() }
    function startNoMatch() {
        gameList.matchMove = -1
        gameController.showPosition(2)
        boardPane.findPreviousMatch()
    }
    function startHold() {
        gameController.showPosition(6)
        gameList.hold = true
        boardPane.findPreviousMatch()
    }
    function cancelFind() { boardPane.previousMatchRunner.cancel() }
    function moveOn() { gameController.showPosition(gameController.move_number + 1) }
    QtObject {
        id: gameController
        property int move_number: 6
        property int sgf_tree_current_node: 106
        property int board_size: 19
        property string error_message: ""
        property bool whole_game_busy: false
        property string document: "original"
        readonly property string stones_json: JSON.stringify([{x:move_number,y:2,color:"black"}])
        property var snapshot: null
        function snapshotSearchSource() {
            snapshot = {document:document, move:move_number}
            return true
        }
        function restoreSearchSource() {
            if (snapshot === null) return false
            document = snapshot.document
            showPosition(snapshot.move)
            snapshot = null
            return true
        }
        function showPosition(move) { move_number = move; sgf_tree_current_node = 100 + move; return true }
        function showSgfNode(node) { return showPosition(node - 100) }
    }
    QtObject {
        id: goBoard
        property bool patternSelectionValid: true
        property var continuationPoints: []
        property bool hoverValid: false
        function currentViewTransform() { return "rotate90" }
        function setViewTransform(transform) { if (transform !== "rotate90") throw Error("lost view") }
        function setPatternSelection(l,t,r,b) {
            if (l !== 0 || t !== 0 || r !== 18 || b !== 18) throw Error("lost area")
            patternSelectionValid = true
        }
    }
    QtObject {
        id: gameList
        property string currentSearchProjectPath: "/pro"
        property string projectPath: "/my-games"
        property string myGamesProjectPath: "/my-games"
        property bool searchInProgress: false
        property bool searchHasRun: true
        property string searchErrorMessage: ""
        property int matchMove: 3
        property bool hold: false
        property string queries: "[]"
        property int cacheClears: 0
        property QtObject searchModel: QtObject {
            property int matching_games: 0
            property bool search_cancelled: false
            function cancelSearch() {
                search_cancelled = true
                gameList.searchInProgress = false
            }
        }
        function clearSearchResults() {
            ++cacheClears
            searchHasRun = false
            currentSearchProjectPath = ""
        }
        function showSourceContinuationMap() {}
        function searchProject(path, size, stones, l, t, w, h, handicap) {
            if (path !== "/pro" || size !== 19 || l !== 0 || t !== 0 || w !== 19 || h !== 19 || !handicap)
                throw Error("query changed area/database/options")
            if (stones !== gameController.stones_json) throw Error("not the displayed position")
            const log = JSON.parse(queries)
            log.push(gameController.move_number)
            queries = JSON.stringify(log)
            currentSearchProjectPath = path
            searchHasRun = true
            searchModel.search_cancelled = false
            searchInProgress = true
            if (!hold) Qt.callLater(function() {
                searchModel.matching_games = gameController.move_number === matchMove ? 1 : 0
                searchInProgress = false
            })
            return true
        }
    }
    Item {
        id: boardPane
        property var selectedGame: ({id:"original"})
        property bool editingPosition: false
        property var searchSourceGame: null
        property bool searchSourceEditingPosition: false
        property var searchSourceViewTransform: null
        property bool investigatingSearch: gameList.searchHasRun && !root.patternSearchBusy
        property string investigationMode: "pattern"
        property bool selectingPattern: false
        property bool comparingContinuations: false
        property string comparisonStep: "A"
        property int patternLeft: 0
        property int patternRight: 18
        property int patternTop: 0
        property int patternBottom: 18
        function clearMatchNavigation() {}
        function applyLoadedPosition() {}
        function resetPatternSelection() { goBoard.patternSelectionValid = false }
        WORKFLOW
    }
}
'''.replace('WORKFLOW', workflow).replace('ACTIONS', actions)
app = QGuiApplication([])
engine = QQmlEngine()
warnings = []
engine.warnings.connect(lambda errors: warnings.extend(e.toString() for e in errors))
component = QQmlComponent(engine)
component.setData(qml.encode(), QUrl.fromLocalFile(str(base / 'bermuda-qt/src/qml/RepeatSearchHarness.qml')))
obj = component.create()
assert obj is not None, '\n'.join(e.toString() for e in component.errors())
window = QQuickWindow()
window.resize(640, 400)
obj.setParentItem(window.contentItem())
window.show()
def invoke(name):
    assert QMetaObject.invokeMethod(obj, name)
    for _ in range(30): app.processEvents()
    QTest.qWait(20)
    assert not warnings, '\n'.join(warnings)
def prop(name): return obj.property(name)
invoke('startFind')
assert json.loads(prop('queries')) == [5,4,3]
assert prop('move') == 3 and not prop('active') and prop('results')
assert not prop('stale') and prop('sourceMove') == 3
wide_height = prop('actionHeight')
obj.setProperty('width', 360)
QTest.qWait(40)
assert prop('actionHeight') > wide_height, 'Search actions must wrap at narrow widths'
obj.setProperty('width', 640)
invoke('returnFromResult')
assert prop('move') == 6 and prop('node') == 106 and prop('document') == 'original'
assert prop('stale') and prop('validArea')
invoke('repeatEarlier')
assert prop('move') == 5 and prop('sourceMove') == 5 and not prop('stale')
assert json.loads(prop('queries'))[-1] == 5
invoke('startNoMatch')
assert json.loads(prop('queries'))[-2:] == [1,0]
assert prop('move') == 2 and prop('node') == 102 and not prop('results')
assert 'No earlier match' in prop('message') and prop('validArea')
invoke('startHold')
assert prop('active') and prop('move') == 5
invoke('cancelFind')
assert not prop('active') and prop('move') == 6 and prop('validArea')
assert 'cancelled' in prop('message')
invoke('moveOn')
invoke('changeArea')
assert prop('move') == 7 and prop('validArea') and prop('selecting')
invoke('newArea')
assert prop('move') == 7 and not prop('validArea') and prop('selecting')
print('PASS: QML repeat search uses current board; nearest match; exact start restored from result game; exhaustion/cancellation; retained area, database and options; changing area never jumps back; controls wrap at narrow widths')
window.close()
shiboken6.delete(obj)
shiboken6.delete(window)
shiboken6.delete(engine)
