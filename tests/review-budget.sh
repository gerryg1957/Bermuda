#!/bin/bash
# Two fresh Qt processes, one disposable settings file and no engine.
set -eu
cd "$(dirname "$0")/.."
fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT
export XDG_CONFIG_HOME="$fixture" QT_QPA_PLATFORM=offscreen
printf '[MainWindow]\nstandardVisits=3300\nkatagoVisitBudget=400\n' > "$fixture/moyodb.ini"
cat > "$fixture/Budget.qml" <<EOF_QML
import QtQuick
import QtQuick.Controls
import "file://$PWD/bermuda-qt/src/qml" as Bermuda
EOF_QML
cat >> "$fixture/Budget.qml" <<'QML'
Item {
    width: 1000; height: 900
    QtObject {
        id: fake
        property int move_number: 0
        property int move_count: 1
        property string stones_json: "[]"
        property string sgf_tree_json: "{}"
        property string whole_game_report: "{}"
        property string whole_game_status: ""
        property bool whole_game_busy: false
        property bool candidate_analysis_busy: false
        property string error_message: ""
        property var requests: []
        function wholeGameMatchesLoaded() { return true }
        function reviewPlayerRanks() { return "{}" }
        function previewWholeGameCandidate() { return '{"stones":[]}' }
        function analyseReviewMove(turn, x, y, visits) { requests.push(visits); return true }
        function deepenWholeGameCandidate(turn, index, visits) { requests.push(visits); return true }
    }
    Bermuda.WholeGameReviewPanel {
        id: panel
        anchors.fill: parent
        controller: fake
        visitBudget: 3300
        onNavigate: function(turn) { fake.move_number = turn }
    }
    function findControl(test) {
        const items = [panel]
        while (items.length) {
            const item = items.pop()
            if (test(item)) return item
            for (const child of item.children) items.push(child)
        }
        throw Error("Missing control " + test)
    }
    function button(label) { return findControl(i => i.text === label) }
    function click(label) {
        const b = button(label)
        if (!b.enabled) throw Error(label)
        b.clicked()
    }
    function check(ok, message) { if (!ok) throw Error(message) }
    function testBudget() {
        const vertex = {Point: {x: 3, y: 15}}
        const candidate = {vertex, visits: 12781, score_lead: 1, win_rate: 0.5}
        const result = {turn_number: 0, current_player: "Black", preferred_index: 0,
                        candidates: [candidate], score_lead: 1, win_rate: 0.5}
        const run = {moves: [{vertex, colour: "Black"}], board_size: 19, results: [result],
                     visits: 6000, total: 2, completed: 1, rules: "japanese", komi: 6.5}
        fake.whole_game_report = JSON.stringify(run)
        panel.beginReview()
        const budget = findControl(i => i instanceof SpinBox && i.stepSize === 100)
        if (Qt.application.arguments.indexOf("restore") >= 0) {
            check(budget.value === 1500, "restore explicit preference")
            run.results.push(null, Object.assign({}, result, {turn_number: 2}))
            run.completed = 2
            run.total = 4
            fake.whole_game_report = JSON.stringify(run)
            panel.selectTurn(1)
            check(!panel.currentResult && !panel.recommendations.length, "missing estimate")
            panel.selectTurn(2)
            return
        }
        check(budget.value === 1000, "independent default")
        click("Investigate highlighted move")
        check(budget.value === 1000 && !button("Saved visits meet this budget").enabled, "no 63905")
        budget.value = 1500
        budget.valueModified()
        for (const count of [1500, 100000]) {
            candidate.visits = count
            fake.whole_game_report = JSON.stringify(run)
            click("Investigate played move")
            check(panel.previewActive && budget.value === 1500, "reuse played move")
            click("Why not this?")
            panel.boardClick(3, 3)
            check(panel.previewActive && budget.value === 1500 && !fake.requests.length, "reuse trial")
        }
        panel.selectTurn(1)
        panel.selectTurn(0)
        panel.visitBudget = 2700
        panel.beginReview()
        candidate.visits = 100
        fake.whole_game_report = JSON.stringify(run)
        click("Investigate highlighted move")
        click("Analyse this candidate more deeply")
        click("Investigate played move")
        panel.back()
        click("Why not this?")
        panel.boardClick(5, 5)
        check(fake.requests.join(",") === "1500,1500,1500", "exact requested budgets")
        check(findControl(i => i instanceof SpinBox && i !== budget).value === 6000, "whole game unchanged")
    }
    Component.onCompleted: Qt.callLater(function() {
        try {
            testBudget()
            panel.returnToGamePosition()
            width = 346
            panel.font.pixelSize = 21
            layoutCheck.start()
        }
        catch (e) { console.error(e, e.stack); Qt.exit(1) }
    })
    Timer {
        id: layoutCheck
        interval: 150
        onTriggered: {
            try {
                const details = findControl(i => i.objectName === "reviewDetails")
                const row = findControl(i => i.contentItem && i.contentItem.candidate)
                const heading = findControl(i => i.text === "Visits")
                const visits = row.contentItem.children[4]
                check(visits.text === String(row.modelData.visits), "candidate visits")
                for (const cell of [heading, visits]) {
                    const right = cell.mapToItem(details, cell.width, 0).x
                    check(right <= details.availableWidth && !cell.truncated, "Visits overflow")
                }
                const progress = findControl(i => i.objectName === "analysisProgress")
                check(progress.visible && progress.value === panel.report.completed && progress.to === panel.report.total && progress.value < progress.to, "partial report")
                Qt.quit()
            }
            catch (e) { console.error(e, e.stack); Qt.exit(1) }
        }
    }
}
QML
qml6 "$fixture/Budget.qml"
qml6 "$fixture/Budget.qml" -- restore
grep -qx 'standardVisits=3300' "$fixture/moyodb.ini"
grep -qx 'katagoVisitBudget=400' "$fixture/moyodb.ini"
echo "PASS: independent Review budget, repeated investigations and persistence"
