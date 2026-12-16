import QtCore
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.bermuda.app

Frame {
    id: panel
    padding: 16
    property string projectPath: ""
    property var importedIds: []
    property bool postImportChoices: false
    property var batchSelectionIds: importedIds
    property string executable: ""
    property string network: ""
    property string configuration: ""
    // The KataGo engine choice: "remote" with its name, or local.
    property string engine: ""
    property string remoteName: ""
    property int visitBudget: 200
    readonly property bool batchBusy: reportModel.batch_busy
    readonly property string batchStatus: {
        const status = reportModel.batch_status
        if (!batchBusy) return status // Keep completion, pauses and failures explicit.
        if (status === "Preparing queue and identifying engine files…") return qsTr("Preparing analysis…")
        const waiting = status.match(/^Game (\d+) of (\d+) · (?:Starting|Waiting for) the engine\b/)
        return waiting ? qsTr("Analysing game %1 of %2…").arg(waiting[1]).arg(waiting[2]) : status
    }
    property bool pauseRequested: false
    function requestPause() {
        if (!batchBusy || pauseRequested) return
        pauseRequested = true
        reportModel.pauseBatch()
    }
    function syncBatchDialog() {
        if (panel.visible && panel.batchBusy) batchProgress.open()
        else batchProgress.close()
    }
    onVisibleChanged: Qt.callLater(syncBatchDialog)
    onBatchBusyChanged: {
        if (!batchBusy) pauseRequested = false
        Qt.callLater(syncBatchDialog)
    }
    property var queue: {
        try { return JSON.parse(reportModel.queue_json || "{}") }
        catch (error) { return ({}) }
    }
    readonly property var allPendingIds: report.all_pending_ids || []
    readonly property var importedPendingIds: report.selected_pending_ids || []
    readonly property var batchOutstandingIds: batchSelectionIds.length
        ? allPendingIds.filter(function(id) { return batchSelectionIds.indexOf(id) >= 0 })
        : importedPendingIds
    readonly property bool importSelectionDiffers: {
        if (!postImportChoices) return false
        if (allPendingIds.length !== importedPendingIds.length) return true
        return allPendingIds.some(function(id) { return importedPendingIds.indexOf(id) < 0 })
    }
    function sameSelection(left, right) {
        return left.length === right.length && left.every(function(id) { return right.indexOf(id) >= 0 })
    }
    function chooseImportSelection(ids) {
        batchSelectionIds = ids.slice()
    }
    signal batchRequested(bool resume)
    function startBatch(resume) {
        pauseRequested = false
        reportModel.startBatch(projectPath, resume, batchVisits.value, batchRules.currentText,
            batchKomi.text, executable, network, configuration, engine, remoteName)
    }
    property string openError: ""
    property var report: {
        try { return JSON.parse(reportModel.report_json || "{}") }
        catch (error) { return ({}) }
    }
    readonly property var groups: report.groups || []
    readonly property var group: groups.reduce(function(total, g) {
        total.decisions += g.decisions || 0
        total.games += g.games || 0
        total.analysed = total.analysed.concat(g.analysed || [])
        for (let i = 0; i < 4; ++i) total.buckets[i] += (g.buckets || [0,0,0,0])[i]
        return total
    }, {decisions: 0, games: 0, buckets: [0,0,0,0], analysed: []})
    function contextText(d) {
        return qsTr("Your win estimate %1% → %2%")
            .arg((d.win_before * 100).toFixed(1)).arg((d.win_after * 100).toFixed(1))
            + (d.already_unlikely ? qsTr(" · Already ≤5% before this move") : "")
    }
    property string reviewTitle: ""
    property int reviewMove: 0
    signal continueReview()
    signal reportReady()
    function defaultGame(previousId, previousMove) {
        const analysed = groups.reduce(function(all, g) { return all.concat(g.analysed || []) }, [])
        const previous = analysed.find(function(g) { return g.game_id === previousId })
        if (previous) return Object.assign({}, previous, {move: previousMove + 1})
        const game = analysed.slice().sort(function(a, b) {
            return String(b.date || "").localeCompare(String(a.date || "")) || b.game_id - a.game_id
        })[0]
        if (!game) return null
        const examples = groups.reduce(function(all, g) { return all.concat(g.win_examples || []) }, [])
            .filter(function(d) { return d.game_id === game.game_id })
            .sort(function(a, b) { return b.win_loss - a.win_loss })
        return Object.assign({}, game, {move: examples.length ? examples[0].move : 1})
    }
    signal openHorrors()
    signal openMoveMap()
    signal closeReport()
    signal manageNames()
    signal openDecision(var decision)
    signal openGame(var game)
    function refresh() { openError = ""; reportModel.refresh(projectPath); snapshotsDialog.refreshAnalysis(projectPath) }
    background: Rectangle { color: panel.palette.base; border.color: panel.palette.mid }
    Settings {
        id: reportPreferences
        location: StandardPaths.writableLocation(StandardPaths.ConfigLocation) + "/moyodb.ini"
        category: "PersonalReports"
        property int gameLimit: 20
    }
    PersonalReportModel {
        id: reportModel
        recent_game_limit: reportPreferences.gameLimit
        selected_ids_json: JSON.stringify(panel.importedIds)
        batch_selection_ids_json: JSON.stringify(panel.batchSelectionIds)
        onBatch_busyChanged: if (!batch_busy) panel.refresh()
        onLoadingChanged: if (!loading && !error_message.length) Qt.callLater(function() { if (!reportModel.loading && !reportModel.error_message.length) panel.reportReady() })
    }
    PersonalSnapshotsDialog { id: snapshotsDialog }
    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: batchProgress
        parent: Overlay.overlay
        anchors.centerIn: parent
        width: Math.min(650, parent.width - 40)
        title: qsTr("Analysing My games")
        modal: true
        closePolicy: Popup.NoAutoClose
        contentItem: ColumnLayout {
            spacing: 12
            Label {
                text: panel.pauseRequested ? qsTr("Pausing — waiting for the worker to stop. Saved positions will be kept.") : panel.batchStatus
                wrapMode: Text.Wrap; Layout.fillWidth: true
                HoverHandler { id: batchDialogStatusHover }
                ToolTip.visible: batchDialogStatusHover.hovered
                ToolTip.text: reportModel.batch_status
            }
            Label { text: qsTr("%1 of %2 games complete").arg(reportModel.completed_games).arg(reportModel.total_games) }
            ProgressBar { Layout.fillWidth: true; from: 0; to: Math.max(1, reportModel.total_games); value: reportModel.completed_games; indeterminate: reportModel.total_games === 0 }
            Label { text: qsTr("Current game") }
            ProgressBar { Layout.fillWidth: true; from: 0; to: Math.max(1, reportModel.total_positions); value: reportModel.completed_positions; indeterminate: reportModel.total_positions === 0 }
            Button { text: panel.pauseRequested ? qsTr("Pausing…") : qsTr("Pause batch"); enabled: !panel.pauseRequested; onClicked: panel.requestPause() }
            Label { text: qsTr("Saved positions are kept. You can resume here after restarting Bermuda."); wrapMode: Text.Wrap; Layout.fillWidth: true }
        }
    }
    contentItem: ColumnLayout {
        spacing: 10
        Button { text: qsTr("Home"); onClicked: panel.closeReport() }
        RowLayout {
            Layout.fillWidth: true
            Label { text: qsTr("My games · Report card"); font.pixelSize: 22; font.bold: true; Layout.fillWidth: true; wrapMode: Text.Wrap }
        }
        Flow {
            Layout.fillWidth: true
            spacing: 8
            Button {
                text: qsTr("Reports…")
                enabled: !panel.batchBusy && !reportModel.loading
                onClicked: snapshotsDialog.openForProject(panel.projectPath)
                ToolTip.visible: hovered
                ToolTip.text: qsTr("Weekly reports, saved reports and comparisons.")
            }
            Button {
                text: qsTr("Move map…")
                enabled: !panel.batchBusy && !reportModel.loading
                onClicked: panel.openMoveMap()
                ToolTip.visible: hovered
                ToolTip.text: qsTr("Experimental: distance from the recommendation versus estimated loss.")
            }
            Button {
                text: qsTr("Chamber of Horrors…")
                enabled: !panel.batchBusy && !reportModel.loading
                onClicked: panel.openHorrors()
            }
        }
        Label { text: panel.importedIds.length ? qsTr("%1 imported games selected").arg(panel.importedIds.length) : (reportPreferences.gameLimit === 0 ? qsTr("All my games") : qsTr("Most recent %1 games").arg(reportPreferences.gameLimit)); wrapMode: Text.Wrap; Layout.fillWidth: true }
        RowLayout {
            visible: panel.importedIds.length === 0
            enabled: !panel.batchBusy && !reportModel.loading
            Label { text: qsTr("Games in live report") }
            SpinBox { id: gameLimit; from: 0; to: 100000; editable: true; value: reportPreferences.gameLimit }
            Label { text: qsTr("0 = all") }
            Button {
                text: qsTr("Apply")
                onClicked: { reportPreferences.gameLimit = gameLimit.value; panel.refresh() }
            }
        }
        Frame {
            visible: panel.reviewTitle.length > 0
            Layout.fillWidth: true
            contentItem: ColumnLayout {
                Label {
                    text: qsTr("Board shown: %1 · before move %2").arg(panel.reviewTitle).arg(panel.reviewMove + 1)
                    font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true
                }
                Button { text: qsTr("Continue reviewing"); onClicked: panel.continueReview() }
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 8
            Label { text: qsTr("Analysis"); font.bold: true }
            Flow {
                visible: panel.postImportChoices && !reportModel.loading && panel.importedIds.length > 0
                Layout.fillWidth: true; spacing: 8
                Button {
                    highlighted: panel.sameSelection(panel.batchSelectionIds, panel.allPendingIds)
                    text: qsTr("Analyse all pending games (%1)").arg(panel.allPendingIds.length)
                    enabled: panel.allPendingIds.length > 0 && !panel.batchBusy
                    onClicked: panel.chooseImportSelection(panel.allPendingIds)
                }
                Button {
                    visible: panel.importSelectionDiffers && panel.importedPendingIds.length > 0
                    highlighted: panel.sameSelection(panel.batchSelectionIds, panel.importedPendingIds)
                    text: qsTr("This import only (%1)").arg(panel.importedPendingIds.length)
                    enabled: panel.importedPendingIds.length > 0 && !panel.batchBusy
                    onClicked: panel.chooseImportSelection(panel.importedPendingIds)
                }
            }
            Label {
                visible: panel.queue.remaining > 0
                Layout.fillWidth: true; wrapMode: Text.Wrap
                text: qsTr("An existing queue is saved. Resume finishes that queue, not this import. To analyse this import instead, clear the paused queue below; saved results are kept.")
            }
            Flow {
                Layout.fillWidth: true
                spacing: 8
                Button {
                    text: panel.queue.remaining > 0 ? qsTr("Resume batch (%1 games left)").arg(panel.queue.remaining)
                        : panel.postImportChoices ? qsTr("Start analysis (%1 games)").arg(panel.batchOutstandingIds.length)
                        : panel.batchSelectionIds.length ? qsTr("Start analysis (%1 games)").arg(panel.batchOutstandingIds.length)
                        : panel.importedIds.length ? qsTr("Analyse imported games") : qsTr("Analyse pending games")
                    visible: !panel.batchBusy
                    enabled: !reportModel.loading && (panel.queue.remaining > 0 || (panel.postImportChoices ? panel.batchOutstandingIds.length > 0 : (panel.batchOutstandingIds.length > 0 || (panel.report.pending || []).length + (panel.report.partial || 0) > 0)))
                    onClicked: panel.batchRequested(panel.queue.remaining > 0)
                }
                Button {
                    text: panel.pauseRequested ? qsTr("Pausing…") : qsTr("Pause batch")
                    visible: panel.batchBusy
                    enabled: !panel.pauseRequested
                    onClicked: panel.requestPause()
                }
                Button {
                    text: qsTr("Refresh report")
                    enabled: !reportModel.loading && !panel.batchBusy
                    onClicked: panel.refresh()
                    ToolTip.visible: hovered
                    ToolTip.text: qsTr("Update the report from saved results without starting analysis.")
                }
                Button {
                    text: qsTr("Batch settings")
                    visible: !(panel.queue.remaining > 0)
                    enabled: !reportModel.loading && !panel.batchBusy
                    checkable: true; checked: batchSettings.visible
                    onClicked: batchSettings.visible = !batchSettings.visible
                }
                Button { text: qsTr("Show batch progress"); visible: panel.batchBusy; onClicked: batchProgress.open() }
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                visible: !panel.batchBusy && !reportModel.loading && panel.report.needs_names === true
                text: qsTr("To analyse your games, first choose Manage my names below and tell Bermuda which player names are yours.")
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                visible: text.length > 0
                text: panel.pauseRequested ? qsTr("Pausing — saved positions will be kept.") : panel.batchStatus
                HoverHandler { id: batchStatusHover }
                ToolTip.visible: batchStatusHover.hovered
                ToolTip.text: reportModel.batch_status
            }
            ProgressBar {
                visible: panel.batchBusy
                Layout.fillWidth: true
                from: 0; to: Math.max(1, reportModel.total_positions)
                value: reportModel.completed_positions
                indeterminate: reportModel.total_positions === 0
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                visible: panel.queue.remaining > 0 || batchSettings.visible
                text: panel.queue.remaining > 0
                    ? qsTr("Saved queue · %1 visits · %2 rules. Resume uses its original settings. New imports do not join this queue.").arg(panel.queue.visits).arg(panel.queue.rules)
                    : qsTr("Pending and partial games in this report · %1 visits · %2 rules · recorded komi (fallback %3). Matching checkpoints are reused; other saved runs are retained.").arg(batchVisits.value).arg(batchRules.currentText).arg(batchKomi.text)
            }
            Flow {
                visible: panel.queue.remaining > 0
                Layout.fillWidth: true
                spacing: 8
                Button {
                    text: qsTr("Clear paused queue")
                    enabled: !reportModel.loading && !panel.batchBusy
                    onClicked: reportModel.clearQueue(panel.projectPath)
                }
                Label {
                    width: Math.min(implicitWidth, parent.width)
                    wrapMode: Text.Wrap
                    text: qsTr("Keeps saved analysis. Start a fresh batch afterwards to include new games.")
                }
            }
            GridLayout {
                id: batchSettings
                visible: false
                enabled: !(panel.queue.remaining > 0) && !reportModel.loading && !panel.batchBusy
                columns: 2
                Layout.fillWidth: true
                Label { text: qsTr("Visits / position") }
                SpinBox { id: batchVisits; from: 10; to: 100000; value: panel.visitBudget; editable: true }
                Label { text: qsTr("Analysis rules") }
                ComboBox { id: batchRules; model: ["japanese", "chinese", "aga", "tromp-taylor"] }
                Label { text: qsTr("Komi when absent from game") }
                TextField { id: batchKomi; text: "6.5" }
            }
        }
        BusyIndicator { running: reportModel.loading; visible: running; Layout.alignment: Qt.AlignHCenter }
        Label {
            visible: text.length > 0
            text: panel.openError || reportModel.error_message
            color: "#a42d30"; wrapMode: Text.Wrap; Layout.fillWidth: true
        }
        SplitView {
            id: summarySplit
            Layout.fillWidth: true; Layout.fillHeight: true
            orientation: width >= 1050 ? Qt.Horizontal : Qt.Vertical
        ScrollView {
            rightPadding: summarySplit.orientation === Qt.Horizontal ? 12 : 0
            SplitView.preferredWidth: summarySplit.width / 2
            SplitView.minimumWidth: summarySplit.orientation === Qt.Horizontal ? 400 : 0
            SplitView.preferredHeight: 340
            SplitView.minimumHeight: 180
            clip: true
            contentWidth: availableWidth
            ColumnLayout {
                width: parent.width
                spacing: 14
                visible: !reportModel.loading && reportModel.error_message.length === 0
                Label {
                    visible: panel.report.needs_names === true
                    text: qsTr("First tell Bermuda which player names are yours.")
                    wrapMode: Text.Wrap; Layout.fillWidth: true
                }
                Button { text: qsTr("Manage my names…"); visible: panel.report.needs_names === true || (panel.report.total || 0) > (panel.report.identified || 0); onClicked: panel.manageNames() }
                ColumnLayout {
                    visible: panel.report.selected !== undefined
                    Layout.fillWidth: true
                    Label {
                        text: {
                            const counts = []
                            const complete = panel.report.complete || 0
                            const partial = panel.report.partial || 0
                            const pending = (panel.report.pending || []).length
                            if (complete) counts.push(qsTr("%1 complete").arg(complete))
                            if (partial) counts.push(qsTr("%1 partial").arg(partial))
                            if (pending) counts.push(qsTr("%1 awaiting analysis").arg(pending))
                            return counts.join(" · ")
                        }
                        font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    ProgressBar { Layout.fillWidth: true; from: 0; to: Math.max(1, panel.report.selected || 0); value: panel.report.complete || 0 }
                    Label {
                        visible: panel.importedIds.length ? panel.importedIds.length > (panel.report.selected || 0) : (panel.report.total || 0) > (panel.report.identified || 0)
                        text: panel.importedIds.length
                            ? qsTr("%1 of %2 imported games identified. %3 excluded because your colour is unknown or ambiguous.")
                                .arg(panel.report.selected || 0).arg(panel.importedIds.length)
                                .arg(panel.importedIds.length - (panel.report.selected || 0))
                            : qsTr("Showing %1 of %2 identified games. %3 other games are excluded because your colour is unknown or ambiguous.")
                            .arg(panel.report.selected || 0).arg(panel.report.identified || 0)
                            .arg((panel.report.total || 0) - (panel.report.identified || 0))
                        wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                }
                Label {
                    visible: panel.groups.length === 0 && panel.report.needs_names === false
                    text: qsTr("No saved whole-game analysis in this selection yet. Use Analyse pending games, or expand Games below.")
                    wrapMode: Text.Wrap; Layout.fillWidth: true
                }
                ColumnLayout {
                    visible: panel.groups.length > 0
                    Layout.fillWidth: true
                    spacing: 8
                    Label { text: qsTr("Estimated cost of my moves"); font.pixelSize: 18; font.bold: true }
                    Label {
                        text: qsTr("%1 of your moves assessed across %2 games")
                            .arg(panel.group.decisions || 0).arg(panel.group.games || 0)
                        wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                    Repeater {
                        model: [qsTr("Below 1 point"), qsTr("1–3 points"), qsTr("3–5 points"), qsTr("5+ points")]
                        delegate: RowLayout {
                            required property string modelData
                            required property int index
                            Layout.fillWidth: true
                            Label { text: modelData; Layout.preferredWidth: 105 }
                            Rectangle {
                                Layout.fillWidth: true; implicitHeight: 18; color: "#edf0f2"; radius: 3
                                Rectangle {
                                    height: parent.height; radius: 3; color: ["#32877d", "#6b93ae", "#b58a45", "#ab6262"][index]
                                    width: parent.width * ((panel.group.buckets || [0,0,0,0])[index] / Math.max(1, panel.group.decisions || 0))
                                }
                            }
                            Label { text: (panel.group.buckets || [0,0,0,0])[index]; Layout.preferredWidth: 42; horizontalAlignment: Text.AlignRight }
                        }
                    }
                    Button {
                        id: aboutFigures
                        text: qsTr("About these figures")
                        checkable: true
                    }
                    Label {
                        visible: aboutFigures.checked
                        text: qsTr("Estimated points lost per move. Below 1 includes estimated gains. Partial games contribute only assessed moves. These estimates are not a playing-strength grade. Uses the latest saved whole-game analysis for each selected game, including different visit budgets and komi values.")
                        wrapMode: Text.Wrap; Layout.fillWidth: true
                    }
                }
                Button {
                    id: showGames
                    text: qsTr("Games")
                    checkable: true
                }
                ColumnLayout {
                    visible: showGames.checked
                    Layout.fillWidth: true
                    Label { visible: panel.groups.length > 0; text: qsTr("Analysed games"); font.pixelSize: 18; font.bold: true }
                    Repeater {
                        model: panel.group.analysed || []
                        delegate: ItemDelegate {
                            required property var modelData
                            Layout.fillWidth: true
                            text: modelData.title + " · " + (modelData.complete ? qsTr("Complete")
                                : qsTr("Partial · %1/%2 positions").arg(modelData.positions).arg(modelData.total))
                            onClicked: panel.openGame(modelData)
                        }
                    }
                    Label { visible: (panel.report.pending || []).length > 0; text: qsTr("Awaiting analysis"); font.pixelSize: 18; font.bold: true }
                    Repeater {
                        model: panel.report.pending || []
                        delegate: ItemDelegate {
                            required property var modelData
                            Layout.fillWidth: true
                            text: modelData.title + " · " + (modelData.date || qsTr("Undated"))
                            onClicked: panel.openGame(modelData)
                        }
                    }
                }
            }
        }
            ScrollView {
                leftPadding: summarySplit.orientation === Qt.Horizontal ? 12 : 0
                SplitView.fillWidth: true; SplitView.fillHeight: true
                SplitView.minimumWidth: summarySplit.orientation === Qt.Horizontal ? 400 : 0
                SplitView.minimumHeight: 220
                clip: true; contentWidth: availableWidth
                LiveTrends {
                    width: parent.width
                    compact: true
                    report: snapshotsDialog.liveReport
                    errorMessage: snapshotsDialog.liveError
                    weeklyAnchor: snapshotsDialog.archive.weekly_anchor || ""
                    onRefreshRequested: snapshotsDialog.refreshAnalysis(panel.projectPath)
                }
            }
        }
    }
}
