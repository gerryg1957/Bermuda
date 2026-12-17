"""Exercise the real catalogue row/menu and removal dialog with a fake store.
QT_QPA_PLATFORM=offscreen python3 tests/my-game-menu.py
No game database is opened or modified.
"""
import os
os.environ.setdefault('QT_QPA_PLATFORM', 'offscreen')
from pathlib import Path
import tempfile
from PySide6.QtCore import QObject, QUrl, Qt, QMetaObject, QPointF
from PySide6.QtGui import QGuiApplication
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtQuick import QQuickItem
from PySide6.QtTest import QTest

base = Path(__file__).resolve().parents[1]
source = (base / 'bermuda-qt/src/qml/GameList.qml').read_text()
main = (base / 'bermuda-qt/src/qml/Main.qml').read_text()
start = source.rfind('delegate: ItemDelegate {', 0, source.index('id: rowDelegate'))
end = source.index('            Kirigami.PlaceholderMessage {', start)
row = source[start:end].replace('id: rowDelegate', 'id: rowDelegate; objectName: "gameRow" + index', 1)
row = row.replace('GameAnalysisCell {', 'Bermuda.GameAnalysisCell {')
start = main.rfind('    Dialog {', 0, main.index('id: removeMyGameDialog'))
dialog = main[start:main.index('    Settings {', start)]
start = main.index('    function requestMyGameRemoval(game)')
functions = main[start:main.index('\n    Dialog {', start)]
start = main.index('            onRemoveMyGameRequested: function(game)')
handler = main[start:main.index('                       onGameSelected:', start)]

app = QGuiApplication([])
warnings = []
with tempfile.TemporaryDirectory() as folder:
    imports = Path(folder) / 'org/kde/kirigami'
    imports.mkdir(parents=True)
    (imports / 'qmldir').write_text('module org.kde.kirigami\nsingleton Units 1.0 Units.qml\n')
    (imports / 'Units.qml').write_text('pragma Singleton\nimport QtQml\nQtObject { readonly property int smallSpacing: 4 }')
    engine = QQmlApplicationEngine()
    engine.addImportPath(folder)
    engine.warnings.connect(lambda errors: warnings.extend(e.toString() for e in errors))
    qml = '''
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import "FOLDER" as Bermuda
ApplicationWindow {
    id: root
    width: 1500; height: 650; visible: true
    property bool libraryNavigation: true
    property bool showingMyGames: true
    property bool whiteColumnFirst: false
    property var importedGameIds: []
    property int selectedRow: -1
    property var selectedMyGame: null
    property bool analysisBusy: false
    property int activeAnalysisGameId: -1
    property var activeAnalysisReport: ({})
    property var analysisStates: ({"42": {state: "complete"}, "84": {state: "partial", completed: 41, total: 265}})
    property int playerColumnWidth: 135
    property int dateColumnWidth: 95
    property int analysisColumnWidth: 240
    property int resultColumnWidth: 60
    property int komiColumnWidth: 42
    property int eventColumnWidth: 240
    property int opens: 0
    property int lastOpened: -1
    property string lastAnalysisAction: ""
    property int removals: 0
    property string removalWarning: ""
    property string dialogTitle: ""
    property int lastRemoved: -1
    property int reportRefreshes: 0
    property int reloads: 0
    property int returnsHome: 0
    property var parkedWorkspaceUi: null
    signal removeMyGameRequested(var game)
    HANDLER
    FUNCTIONS
    DIALOG
    QtObject { id: myGamesGameModel; property string analysis_error: "" }
    QtObject { id: verticalScrollBar; property int width: 16 }
    QtObject {
        id: gameList
        property bool showingMyGames: root.showingMyGames
        property bool searchResultsSelected: false
        property var analysisStates: root.analysisStates
        property string analysisStatusError: ""
        function reloadMyGamesProject() { root.reloads++ }
        function refreshAnalysisStatus() {}
    }
    QtObject {
        id: boardPane; objectName: "boardPane"
        property var selectedGame: ({gameId: 999, gameSourceId: 999, fromMyGames: true})
    }
    QtObject {
        id: collectionManagementController
        property string error_message: root.removalWarning
        function removeGameFromMyGames(sourceId, key) { if (key !== "pair") return false; root.removals++; root.lastRemoved = sourceId; return true }
    }
    QtObject { id: personalReport; property bool batchBusy: false; function refresh() { root.reportRefreshes++ } }
    QtObject { id: gameController; property bool whole_game_busy: false }
    QtObject { id: removalErrorDialog; property string message: ""; property string title: ""; function open() { root.dialogTitle = title } }
    function gameSelected(game) { opens++; lastOpened = game.gameId }
    function analysisRequested(game, action) { lastAnalysisAction = action; lastOpened = game.gameId }
    function refreshAnalysisStatus() {}
    function showBrowserTab(tab) { returnsHome++ }
    function selectOther() { selectedRow = 1; selectedMyGame = {gameId: 84, gameSourceId: 1002} }
    ListView {
        id: gameView; width: parent.width; height: parent.height; contentWidth: width
        model: ListModel {
            ListElement { gameId: 42; gameSourceId: 1001; pairedSources: true; removalKey: "pair"; blackRank: "7k"; whiteRank: "6k"; blackPlayer: "Menu target"; whitePlayer: "Me"; playedDate: "2026-12-11"; winner: "white"; result: "W+36.5"; event: "Fixture"; komi: "0.5" }
            ListElement { gameId: 84; gameSourceId: 1002; pairedSources: false; removalKey: "single"; blackRank: "7k"; whiteRank: "6k"; blackPlayer: "Other game"; whitePlayer: "Me"; playedDate: "2026-12-10"; winner: "black"; result: "B+3.5"; event: "Fixture"; komi: "0.5" }
        }
        ROW
    }
}
'''.replace('FOLDER', (base / 'bermuda-qt/src/qml').as_uri()).replace('ROW', row).replace('FUNCTIONS', functions).replace('HANDLER', handler).replace('DIALOG', dialog)
    engine.loadData(qml.encode(), QUrl())
    assert engine.rootObjects(), warnings
    window = engine.rootObjects()[0]
    QTest.qWait(150)
    def visual(item, name):
        if item.objectName() == name:
            return item
        for sub in item.childItems():
            found = visual(sub, name)
            if found is not None:
                return found
    rows = [visual(window.contentItem(), 'gameRow' + str(i)) for i in range(2)]
    assert all(rows)
    confirmation = window.findChild(QObject, 'removeMyGameDialog')
    description = confirmation.findChild(QQuickItem, 'removeMyGameDescription')
    def child(row, name):
        item = rows[row].findChild(QObject, name)
        assert item is not None, name
        return item
    def click(item, button=Qt.LeftButton, point=None):
        point = point or QPointF(item.width() / 2, item.height() / 2)
        QTest.mouseClick(window, button, Qt.NoModifier, item.mapToScene(point).toPoint())
        QTest.qWait(100)
    def menu(row=0):
        if os.environ.get('BERMUDA_MENU_CAPTURE'):
            window.grabWindow().save('/tmp/bermuda-game-actions-closed.png')
        click(child(row, 'savedAnalysisMenu'))
        assert child(row, 'gameActionsMenu').property('visible')
        if os.environ.get('BERMUDA_MENU_CAPTURE'):
            window.grabWindow().save('/tmp/bermuda-game-menu.png')
    def remove_prompt(row=0):
        menu(row)
        click(child(row, 'removeMyGameAction'))
        assert confirmation.property('visible')
        assert window.property('removals') == 0
        if os.environ.get('BERMUDA_MENU_CAPTURE'):
            window.grabWindow().save('/tmp/bermuda-game-removal.png')
    # Menu opens directly from the catalogue, leaving Study untouched.
    remove_prompt()
    assert window.property('opens') == 0
    assert 'Menu target — Me\n2026-12-11' in description.property('text')
    assert 'both catalogue entries' in description.property('text')
    assert confirmation.findChild(QObject, 'deleteSavedAnalysisCheck') is None
    assert confirmation.findChild(QQuickItem, 'confirmMyGameRemoval').property('text') == 'Remove'
    click(confirmation.findChild(QQuickItem, 'cancelMyGameRemoval'))
    assert not confirmation.property('visible') and window.property('removals') == 0
    # Escape and Space (focus on Cancel) are safe exits too.
    for key in (Qt.Key_Escape, Qt.Key_Space):
        remove_prompt()
        QTest.keyClick(window, key)
        QTest.qWait(100)
        assert not confirmation.property('visible') and window.property('removals') == 0
    remove_prompt()
    QTest.keyClick(window, Qt.Key_Return); QTest.qWait(100)
    assert window.property('removals') == 0, "Return must not accidentally confirm removal"
    if confirmation.property('visible'):
        click(confirmation.findChild(QQuickItem, 'cancelMyGameRemoval'))
    # Right-click selects exactly its own row, without entering Study.
    click(rows[1], Qt.RightButton, QPointF(40, rows[1].height() / 2))
    assert child(1, 'gameActionsMenu').property('visible')
    assert window.property('selectedRow') == 1 and window.property('opens') == 0
    click(child(1, 'reviewSavedPositions'))
    assert window.property('lastAnalysisAction') == 'review' and window.property('lastOpened') == 84
    # All game actions are available in the same menu, with the right state.
    menu()
    assert not child(0, 'analyseGameMenuAction').property('visible'), 'A completed game already has Review'
    click(child(0, 'reviewSavedPositions'))
    assert window.property('lastOpened') == 42 and window.property('lastAnalysisAction') == 'review'
    menu(1)
    assert child(1, 'analyseGameMenuAction').property('text') == 'Resume analysis'
    click(child(1, 'analyseGameMenuAction'))
    assert window.property('lastOpened') == 84 and window.property('lastAnalysisAction') == 'resume'
    window.setProperty('analysisStates', {'42': {'state': 'none'}})
    menu()
    assert not child(0, 'reviewSavedPositions').property('visible'), 'No review without saved analysis'
    assert child(0, 'analyseGameMenuAction').property('text') == 'Analyse game…'
    click(child(0, 'analyseGameMenuAction'))
    assert window.property('lastAnalysisAction') == 'analyse'
    window.setProperty('analysisStates', {})
    menu()
    assert not child(0, 'analyseGameMenuAction').property('enabled'), 'Wait for status rather than assume unanalysed'
    assert child(0, 'removeMyGameAction').property('enabled')
    click(child(0, 'openGameInStudy'))
    assert window.property('opens') == 1 and window.property('lastOpened') == 42
    window.setProperty('analysisStates', {'42': {'state': 'complete', 'completed': 265, 'total': 265}})
    # Left-click and the main analysis action retain their original routes.
    click(rows[0], point=QPointF(40, rows[0].height() / 2))
    assert window.property('opens') == 2 and window.property('lastOpened') == 42
    click(child(0, 'analysisAction'))
    assert window.property('opens') == 2 and window.property('lastAnalysisAction') == 'review'
    # Confirm retains the menu's target even if selection changes meanwhile.
    remove_prompt()
    assert QMetaObject.invokeMethod(window, 'selectOther')
    click(confirmation.findChild(QQuickItem, 'confirmMyGameRemoval'))
    assert window.property('removals') == 1 and window.property('lastRemoved') == 1001
    assert window.property('reportRefreshes') == 1
    assert window.property('reloads') == 1 and window.property('returnsHome') == 1
    board = window.findChild(QObject, 'boardPane').property('selectedGame').toVariant()
    assert board['gameId'] == 999 and board['fromMyGames'], 'Unrelated open Study must stay intact'
    assert window.property('dialogTitle') == ''
    # A committed removal with outstanding work refreshes the UI and warns.
    window.setProperty('removalWarning', 'Queue update pending')
    menu()
    click(child(0, 'removeMyGameAction'))
    click(confirmation.findChild(QQuickItem, 'confirmMyGameRemoval'))
    assert window.property('dialogTitle') == 'Game removed — cleanup pending'
    assert window.property('reloads') == 2 and window.property('returnsHome') == 2
    # Management stays visible but removal is unavailable during analysis.
    window.setProperty('analysisBusy', True)
    menu()
    assert not child(0, 'removeMyGameAction').property('enabled')
    QTest.keyClick(window, Qt.Key_Escape); QTest.qWait(100)
    window.setProperty('activeAnalysisGameId', 42)
    menu()
    assert child(0, 'analyseGameMenuAction').property('text') == 'View analysis progress'
    click(child(0, 'analyseGameMenuAction'))
    assert window.property('lastAnalysisAction') == 'progress'
    window.setProperty('showingMyGames', False)
    assert not child(0, 'savedAnalysisMenu').property('visible')
    click(rows[0], Qt.RightButton, QPointF(40, rows[0].height() / 2))
    assert not child(0, 'gameActionsMenu').property('visible')
    assert not warnings, warnings
    print('PASS: joined-button menu, right-click, Study/review/analyse/resume/progress routes, confirmation identity, cancellation, fake removal, Study preservation and busy/unknown/professional guards')
    window.close()
    del engine
