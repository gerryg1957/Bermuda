// Run with QT_QPA_PLATFORM=offscreen qml6 tests/study-workflow.qml
import QtQuick
import "../bermuda-qt/src/qml" as Bermuda

Item {
    width: 360
    height: 420
    Bermuda.StudyToolBar {
        id: bar
        width: parent.width
        onToolSelected: function(tool) {
            activeTool = tool
            playingVariation = tool === "moves"
            canContinue = false
        }
    }

    function check(condition, message) {
        if (!condition) throw new Error(message)
    }
    Component.onCompleted: Qt.callLater(function() {
        try {
            const moves = bar.children.find(item => item.objectName === "studyMoves")
            check(moves.text === "Play variation", "Idle action")
            moves.clicked()
            check(moves.text === "Done" && moves.highlighted, "Active action")
            moves.clicked()
            check(!bar.playingVariation && moves.text === "Play variation", "Stop playing")
            bar.canContinue = true
            check(moves.text === "Continue playing" && moves.highlighted, "Review handover")
            moves.clicked()
            check(bar.playingVariation && moves.text === "Done", "Extend saved line")
            bar.children.find(item => item.objectName === "studyNotes").clicked()
            check(!bar.playingVariation, "Switch to notes")
            console.info("PASS: Study move entry and Review handover")
            Qt.quit()
        } catch (error) {
            console.error(error, error.stack)
            Qt.exit(1)
        }
    })
}
