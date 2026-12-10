import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

RowLayout {
    id: cell
    property var coverage: null
    property bool active: false
    property bool analysisBusy: false
    property string errorText: ""
    signal requested(string action)
    readonly property string state: active ? "running" : errorText ? "error" : coverage ? coverage.state : "loading"
    readonly property string progress: coverage && coverage.total ? qsTr("%1/%2").arg(coverage.completed).arg(coverage.total) : ""
    spacing: 6
    Button {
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
        ToolTip.text: cell.errorText || (cell.state === "complete" ? qsTr("Analysis complete. Open saved results.")
            : cell.state === "partial" ? qsTr("Partial analysis. Resume from saved positions, or use the menu to review them.")
            : cell.state === "running" ? qsTr("Analysis is running. Click to view progress.")
            : cell.state === "none" ? qsTr("Not yet analysed. Choose analysis settings for this game.") : qsTr("Checking for saved analysis…"))
        enabled: cell.state === "error" || cell.state === "running"
            || (cell.state !== "loading" && !cell.analysisBusy)
        onClicked: cell.requested(cell.state === "running" ? "progress"
            : cell.state === "complete" ? "review" : cell.state === "partial" ? "resume"
            : cell.state === "error" ? "retry" : "analyse")
    }
    ToolButton {
        objectName: "savedAnalysisMenu"
        topPadding: 2; bottomPadding: 2
        visible: cell.state === "partial"
        enabled: !cell.analysisBusy
        text: "⋮"
        Accessible.name: qsTr("More analysis actions")
        onClicked: savedMenu.open()
        Menu {
            id: savedMenu
            MenuItem { text: qsTr("Review saved positions"); onTriggered: cell.requested("review") }
        }
    }
    Item { Layout.fillWidth: true }
}
