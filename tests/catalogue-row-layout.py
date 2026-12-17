"""Check the actual catalogue delegate with native controls and enlarged fonts.
QT_QPA_PLATFORM=offscreen python3 tests/catalogue-row-layout.py
Optionally pass an older GameList.qml to verify the regression is detected.
"""
import os
os.environ.setdefault('QT_QPA_PLATFORM', 'offscreen')
from pathlib import Path
import sys
import tempfile
import re
from PySide6.QtCore import QUrl
from PySide6.QtGui import QGuiApplication, QFont
from PySide6.QtQuick import QQuickItem, QQuickWindow
from PySide6.QtQml import QQmlComponent, QQmlEngine
from PySide6.QtTest import QTest

base = Path(__file__).resolve().parents[1]
source = Path(sys.argv[1]).read_text() if len(sys.argv) > 1 else (base / 'bermuda-qt/src/qml/GameList.qml').read_text()
start = source.rfind('delegate: ItemDelegate {', 0, source.index('id: rowDelegate'))
end = source.index('            Kirigami.PlaceholderMessage {', start)
row = source[start:end].strip().removeprefix('delegate: ')
values = dict(winner='"white"', index='0', gameId='42', gameSourceId='1', pairedSources='false', removalKey='"key"', blackRank='"7k+"', whiteRank='"7k+"', blackPlayer='"gerryg"', whitePlayer='"pdn16836"', playedDate='"2026-12-09"', result='"W+28.5"', event='"Internet Go Server game"', komi='"0.5"')
for name, value in values.items():
    row = re.sub(r'required property (\w+) ' + name + r'\b', r'property \1 ' + name + ': ' + value, row)
row = row.replace('id: rowDelegate', 'id: rowDelegate; objectName: "catalogueRow"', 1)
row = row.replace('GameAnalysisCell {', 'Bermuda.GameAnalysisCell {')
if 'id: analysisColumnFontProbe' in source:
    width_start = source.index('    Label { id: analysisColumnFontProbe;')
    width_end = source.index('    readonly property int playerColumnWidth:', width_start)
    width_settings = source[width_start:width_end]
else:
    width_settings = 'property int analysisColumnWidth: 320'
app = QGuiApplication([])
with tempfile.TemporaryDirectory() as folder:
    imports = Path(folder) / 'org/kde/kirigami'
    imports.mkdir(parents=True)
    (imports / 'qmldir').write_text('module org.kde.kirigami\nsingleton Units 1.0 Units.qml\n')
    (imports / 'Units.qml').write_text('pragma Singleton\nimport QtQml\nQtObject { readonly property int gridUnit: 18; readonly property int smallSpacing: 4 }')
    engine = QQmlEngine()
    engine.addImportPath(folder)
    component = QQmlComponent(engine)
    qml = '''
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import "''' + (base / 'bermuda-qt/src/qml').as_uri() + '''" as Bermuda
Control {
    id: root
    width: 1600; height: 160
    property bool libraryNavigation: true
    property bool showingMyGames: true
    property bool whiteColumnFirst: false
    property var importedGameIds: []
    property int selectedRow: -1
    property var selectedMyGame: null
    property bool analysisBusy: false
    property int activeAnalysisGameId: -1
    property var activeAnalysisReport: ({})
    property var analysisStates: ({"42": {state: "none"}})
    property int playerColumnWidth: 135
    property int dateColumnWidth: 95
    WIDTH_SETTINGS
    property int resultColumnWidth: 60
    property int komiColumnWidth: 42
    property int eventColumnWidth: 240
    QtObject { id: myGamesGameModel; property string analysis_error: "" }
    QtObject { id: verticalScrollBar; property int width: 16 }
    QtObject { id: gameView; property real width: root.width; property real contentWidth: root.width }
    function gameSelected(game) {}
    function analysisRequested(game, action) {}
    function refreshAnalysisStatus() {}
    contentItem: Item { ROW }
}
'''.replace('ROW', row).replace('WIDTH_SETTINGS', width_settings)
    component.setData(qml.encode(), QUrl())
    root = component.create()
    if root is None:
        raise RuntimeError('\n'.join(e.toString() for e in component.errors()))
    window = QQuickWindow()
    window.resize(1600, 160)
    root.setParentItem(window.contentItem())
    window.show()
    delegate = root.findChild(QQuickItem, 'catalogueRow')
    delegate.setProperty("whitePlayer", "Me")
    delegate.setProperty("blackPlayer", "A & <B>")
    for winner in ("white", "black", ""):
        delegate.setProperty("winner", winner)
        for swapped in (True, False):
            root.setProperty("whiteColumnFirst", swapped)
            labels = [item.property("text") for item in delegate.findChildren(QQuickItem)
                      if " · 7k+" in str(item.property("text"))]
            expected = ["<b>Me</b>" if winner == "white" else "Me",
                        "<b>A &amp; &lt;B&gt;</b>" if winner == "black" else "A &amp; &lt;B&gt;"]
            if not swapped:
                expected.reverse()
            assert labels == [name + " · 7k+" for name in expected], labels
    delegate.setProperty("winner", "white")
    action = delegate.findChild(QQuickItem, 'analysisAction')
    for size in (10, 14, 20, 28):
        font = QFont(); font.setPointSize(size)
        app.setFont(font)
        root.setProperty('font', font)
        for state in ('none', 'partial', 'complete', 'running'):
            root.setProperty('analysisStates', {'42': {'state': state, 'completed': 41, 'total': 265}})
            root.setProperty('analysisBusy', state == 'running')
            root.setProperty('activeAnalysisGameId', 42 if state == 'running' else -1)
            QTest.qWait(50)
            controls = [item for item in delegate.findChildren(QQuickItem)
                        if item.isVisible() and item.property('text') is not None]
            assert action.isVisible()
            cell = action.parentItem()
            arrow = delegate.findChild(QQuickItem, 'savedAnalysisMenu')
            assert arrow.isVisible() and arrow.property('text') == '▾'
            assert abs(arrow.x() - action.x() - action.width()) < 0.5, 'The button and arrow must adjoin'
            assert abs(arrow.height() - action.height()) < 0.5 and arrow.width() >= 28
            for control in [action, arrow]:
                if control.isVisible():
                    x = control.mapToItem(cell, 0, 0).x()
                    assert x >= -0.5 and x + control.width() <= cell.width() + 0.5, (size, state, 'analysis control overflows column', x, control.width(), cell.width())
            for item in controls:
                y = item.mapToItem(delegate, 0, 0).y()
                assert y >= -0.5 and y + item.height() <= delegate.height() + 0.5, (
                    size, state, item.property('text'), 'top', y, 'bottom', y + item.height(), 'row height', delegate.height())
        # The professional catalogue stays usable too, with no analysis controls.
        root.setProperty('showingMyGames', False)
        QTest.qWait(50)
        assert not action.isVisible()
        root.setProperty('showingMyGames', True)
    print('PASS: joined buttons fit at 10, 14, 20 and 28 pt; pending, partial, complete, running and professional rows')
    if os.environ.get('BERMUDA_ROW_CAPTURE'):
        window.grabWindow().save('/tmp/bermuda-catalogue-row.png')
    window.close()
    root.deleteLater()
    app.processEvents()
