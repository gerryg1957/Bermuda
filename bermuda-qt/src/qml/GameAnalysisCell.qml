import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

RowLayout {
    id: cell
    property var coverage: null
    property bool active: false
    property bool analysisBusy: false
    property string errorText: ""
    property bool canRemove: false
    property string gameLabel: ""
    signal requested(string action)
    signal studyRequested()
    signal removalRequested()
    signal menuOpened()
    readonly property string state: active ? "running" : errorText ? "error" : coverage ? coverage.state : "loading"
    readonly property string progress: coverage && coverage.total ? qsTr("%1/%2").arg(coverage.completed).arg(coverage.total) : ""
    readonly property bool hasSavedAnalysis: !!coverage && (coverage.completed > 0 || coverage.state === "partial" || coverage.state === "complete")
    readonly property string mainAction: state === "running" ? "progress"
        : state === "complete" ? "review" : state === "partial" ? "resume"
        : state === "error" ? "retry" : "analyse"
    spacing: 0
    function openMenu() {
        if (gameMenuButton.visible && gameMenuButton.enabled)
            savedMenu.open()
    }
    Button {
        id: primaryButton
        objectName: "analysisAction"
        topPadding: 2; bottomPadding: 2
        text: cell.state === "running" ? (cell.progress ? qsTr("Analysing · %1").arg(cell.progress) : qsTr("Analysing…"))
            : cell.state === "complete" ? qsTr("Review ✓")
            : cell.state === "partial" ? qsTr("Resume · %1").arg(cell.progress)
            : cell.state === "error" ? qsTr("Retry") : cell.state === "loading" ? qsTr("Checking…") : qsTr("Analyse")
        Accessible.name: cell.state === "complete" ? qsTr("Review completed analysis")
            : cell.state === "running" ? qsTr("View analysis progress: %1 positions saved").arg(cell.progress)
            : cell.state === "partial" ? qsTr("Resume analysis: %1 positions saved").arg(cell.progress)
            : text
        ToolTip.visible: hovered
        ToolTip.text: cell.errorText || (cell.coverage && cell.coverage.different ? (cell.coverage.version_changed ? qsTr("Analysed with different settings · KataGo version changed or unknown") : qsTr("Analysed with different settings or unverified provenance"))
            : cell.state === "complete" ? qsTr("Analysis complete. Open saved results.")
            : cell.state === "partial" ? qsTr("Partially analysed. Resume from saved positions, or use the menu to review them.")
            : cell.state === "running" ? qsTr("Analysis is running. Click to view progress.")
            : cell.state === "none" ? qsTr("Awaiting analysis. Choose analysis settings for this game.") : qsTr("Checking for saved analysis…"))
        enabled: cell.state === "error" || cell.state === "running"
            || (cell.state !== "loading" && !cell.analysisBusy)
        onClicked: cell.requested(cell.mainAction)
    }
    Button {
        id: gameMenuButton
        objectName: "savedAnalysisMenu"
        topPadding: 2; bottomPadding: 2
        // A bordered, adjoining arrow is easier to discover than a tiny ellipsis.
        implicitWidth: Math.max(28, implicitContentWidth + 12)
        implicitHeight: primaryButton.implicitHeight
        text: "▾"
        Accessible.name: cell.gameLabel ? qsTr("Actions for %1").arg(cell.gameLabel) : qsTr("Game actions")
        ToolTip.visible: hovered
        ToolTip.text: qsTr("More actions for this game")
        onClicked: cell.openMenu()
        Menu {
            id: savedMenu
            objectName: "gameActionsMenu"
            onAboutToShow: cell.menuOpened()
            MenuItem {
                objectName: "openGameInStudy"
                text: qsTr("Open in Study")
                onTriggered: cell.studyRequested()
            }
            MenuItem {
                objectName: "reviewSavedPositions"
                text: qsTr("Review saved analysis")
                visible: cell.hasSavedAnalysis
                height: visible ? implicitHeight : 0
                enabled: !cell.analysisBusy
                onTriggered: cell.requested("review")
            }
            MenuItem {
                objectName: "analyseGameMenuAction"
                text: cell.state === "running" ? qsTr("View analysis progress")
                    : cell.state === "partial" ? qsTr("Resume analysis")
                    : cell.state === "error" ? qsTr("Retry analysis status")
                    : cell.state === "loading" ? qsTr("Checking analysis…") : qsTr("Analyse game…")
                visible: cell.state !== "complete"
                height: visible ? implicitHeight : 0
                enabled: primaryButton.enabled
                onTriggered: cell.requested(cell.mainAction)
            }
            MenuSeparator { visible: cell.canRemove; height: visible ? implicitHeight : 0 }
            MenuItem {
                objectName: "removeMyGameAction"
                text: qsTr("Remove from My games…")
                visible: cell.canRemove
                height: visible ? implicitHeight : 0
                enabled: !cell.analysisBusy
                onTriggered: cell.removalRequested()
            }
        }
    }
    Item { Layout.fillWidth: true }
}
