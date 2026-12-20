import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "VisitCounts.js" as Visits

Frame {
    id: panel
    padding: 12
    property var controller: null
    property bool positionOnly: false
    property string executable: ""
    property string network: ""
    property string configuration: ""
    // The KataGo engine choice: "remote" with its name, or local.
    property string engine: ""
    property string remoteName: ""
    property int visitBudget: 200
    property string standardRules: "japanese"
    signal useReference(string reference, int visits, string rules)
    property string komi: "6.5"
    property int selectedTurn: 0
    property bool navigating: false
    property int reportDecisionMove: 0
    readonly property string myColour: gameIdentity && gameIdentity.myColour ? gameIdentity.myColour : ""
    readonly property var recordedMove: (report.moves || [])[selectedTurn] || null
    readonly property var currentDecision: (report.decisions || []).find(function(d) { return d.move === panel.selectedTurn + 1 }) || null
    function signedScore(value) { return (value >= 0 ? "+" : "−") + Math.abs(value).toFixed(1) }
    function decisionContext(d) {
        if (!d || d.win_before === undefined) return qsTr("No before-and-after estimate saved for this move yet.")
        return qsTr("%1’s estimated score: %2 → %3 points · win chance: %4% → %5%")
            .arg(d.player).arg(signedScore(d.score_before)).arg(signedScore(d.score_after))
            .arg((d.win_before * 100).toFixed(1)).arg((d.win_after * 100).toFixed(1))
            + (d.already_unlikely ? qsTr(" · Already at ≤5% before this move; this is not necessarily where the game was lost.") : "")
    }
    property string returnText: qsTr("Return")
    property bool showSuggestions: true
    property bool showWinRate: false
    property int selectedCandidate: -1
    property var previewState: null
    property int previewStep: 0
    property bool showEngineLine: true
    property bool deeperRequested: false
    property bool choosingOwnMove: false
    property string pendingWhyVertex: ""
    property int pendingWhyTurn: -1
    property string investigatingMove: ""
    property string activeTrialVertex: ""
    readonly property var recommendedCandidate: candidates.find(function(c) { return c.recommended }) || null
    function candidateEstimate(c) {
        if (!c || !currentResult) return ""
        const black = currentResult.current_player === "Black"
        return qsTr("%1 points · %2% win estimate")
            .arg(signedScore(c.score_lead * (black ? 1 : -1)))
            .arg(((black ? c.win_rate : 1 - c.win_rate) * 100).toFixed(1))
    }
    function clearOwnMove() { activeTrialVertex = ""; investigatingMove = ""; choosingOwnMove = false; pendingWhyVertex = ""; pendingWhyTurn = -1 }
    function candidateLabel(index) { if (candidates[index] && candidates[index].user_move) return qsTr("Your trial"); return index < 26 ? String.fromCharCode(65 + index) : String(index + 1) }
    function investigatePoint(x, y) {
        if (!choosingOwnMove || !currentResult || !matchesLoaded) return
        const vertex = x === -1 && y === -1 ? "Pass" : {Point: {x: x, y: report.board_size - 1 - y}}
        activeTrialVertex = JSON.stringify(vertex)
        const saved = (currentResult.candidates || []).find(function(c) {
            return JSON.stringify(c.vertex) === panel.activeTrialVertex && c.visits >= deeperVisits.value
        })
        if (saved) {
            const index = candidates.findIndex(function(c) { return JSON.stringify(c.vertex) === panel.activeTrialVertex })
            if (index >= 0) { chooseCandidate(index); return }
        }
        pendingWhyVertex = JSON.stringify(vertex)
        pendingWhyTurn = selectedTurn
        deeperRequested = true
        startError = ""
        if (controller.analyseReviewMove(selectedTurn, x, y, deeperVisits.value, executable, engine, remoteName)) {
            investigatingMove = currentResult.current_player + " " + vertexName(vertex)
            choosingOwnMove = false
        }
        else { pendingWhyVertex = ""; activeTrialVertex = ""; startError = controller.error_message }
    }
    readonly property bool previewActive: previewState !== null
    readonly property var chosenCandidate: candidates[selectedCandidate] || null
    readonly property int continuationLength: chosenCandidate
        ? Math.max(1, (chosenCandidate.principal_variation || []).length) : 0
    signal previewPosition(var position)
    signal savedContinuation()
    onPreviewStateChanged: previewPosition(previewState)
    onVisibleChanged: if (!visible) { endPreview(); clearOwnMove() }
    onMatchesLoadedChanged: if (!matchesLoaded) { endPreview(); clearOwnMove() }
    function endPreview() { previewState = null; previewStep = 0 }
    function returnToGamePosition() {
        // Clear the pending selection before stopping: a late result must not
        // reopen its preview after the player has returned to the game.
        clearOwnMove()
        endPreview()
        selectedCandidate = -1
        deeperRequested = false
        startError = ""
        tabs.currentIndex = 1
        if (controller && controller.candidate_analysis_busy) controller.pauseWholeGame()
    }
    function chooseCandidate(index) {
        const selected = candidates[index]
        if (!selected) return
        if (!selected.user_move) activeTrialVertex = ""
        choosingOwnMove = false
        pendingWhyVertex = ""
        endPreview()
        selectedCandidate = candidates.findIndex(function(c) { return c.sourceIndex === selected.sourceIndex })
        deeperVisits.value = Math.min(100000, Math.max(1000, chosenCandidate ? chosenCandidate.visits * 5 : 1000))
        previewCandidate(showEngineLine ? continuationLength : 1)
    }
    function previewCandidate(step) {
        if (!chosenCandidate || !matchesLoaded) return
        const data = JSON.parse(controller.previewWholeGameCandidate(selectedTurn, chosenCandidate.sourceIndex, step))
        if (!data.stones) { startError = controller.error_message; return }
        startError = ""
        previewStep = step
        previewState = data
    }
    function saveCandidate(fullLine) {
        if (!chosenCandidate) return
        const turn = selectedTurn, index = chosenCandidate.sourceIndex
        endPreview()
        if (controller.saveWholeGameCandidate(turn, index, fullLine === true)) savedContinuation()
        else startError = controller.error_message
    }
    property var gameIdentity
    property string gameTitle: ""
    readonly property var playerRanks: {
        const identity = gameIdentity, revision = contextRevision
        return controller ? JSON.parse(controller.reviewPlayerRanks()) : ({})
    }
    readonly property string gameDate: playerRanks.date || (gameIdentity ? gameIdentity.reportDate || gameIdentity.date || "" : "")
    readonly property string rankedGameTitle: {
        if (!gameIdentity) return gameTitle
        const black = gameIdentity.black || "", white = gameIdentity.white || ""
        return [black + (playerRanks.black ? " · " + playerRanks.black : ""),
                white + (playerRanks.white ? " · " + playerRanks.white : "")].filter(function(n) { return n.length }).join(" — ")
            + (gameDate ? " · " + gameDate : "")
    }
    property int contextRevision: 0
    property string startError: ""
    property var rawReport: {
        try { return JSON.parse(controller ? controller.whole_game_report : "{}") }
        catch (error) { return ({}) }
    }
    // Stored results remain on the controller; show them only for this line.
    property var report: matchesLoaded && ((rawReport.focus_turn !== null && rawReport.focus_turn !== undefined) === positionOnly) ? rawReport : ({})
    property var results: report.results || []
    property var currentResult: results[selectedTurn] || null
    readonly property bool hasReport: report.total !== undefined
    readonly property string reviewStatus: {
        if (startError) return startError
        if (controller && controller.whole_game_busy) {
            if (!matchesLoaded) return qsTr("Another analysis is running. Pause it before starting here.")
            const status = controller.whole_game_status
            if (controller.candidate_analysis_busy) {
                if (status.indexOf("Stopping candidate analysis") === 0) return qsTr("Stopping investigation…")
                const move = investigatingMove || (chosenCandidate ? vertexName(chosenCandidate.vertex) : "")
                return move ? qsTr("Investigating %1…").arg(move) : qsTr("Investigating move…")
            }
            if (controller.whole_game_preparing === true)
                return hasReport ? qsTr("Checking analysis setup… Saved results remain available.") : qsTr("Preparing analysis…")
            // EngineWait includes raw stderr (model names, backend and connection
            // logs). Keep that in the status tooltip, outside the reading flow.
            if (status.indexOf("Starting the engine") === 0 || status.indexOf("Waiting for the engine") === 0)
                return positionOnly ? qsTr("Analysing position…") : qsTr("Analysing game…")
            return status
        }
        if (hasReport && (!positionOnly || currentResult)) {
            const status = controller.whole_game_status
            if (status.indexOf("Saved analysis opened") === 0 || status === "Analysis complete — saved"
                    || status === "Saved report-card decision opened")
                return report.complete ? qsTr("Analysis complete")
                    : qsTr("Partial analysis · %1/%2 positions saved").arg(report.completed).arg(report.total)
            if (status === "Deeper candidate analysis saved") return qsTr("Investigation complete")
            // Startup failures, pauses and candidate-search errors remain explicit.
            return status
        }
        return positionOnly ? qsTr("Ready to analyse this position. Matching saved results will be reused.")
                            : qsTr("Ready to analyse this game. Matching saved results will be reused.")
    }
    readonly property bool analysisBusy: controller !== null && controller.whole_game_busy
    readonly property bool canStartAnalysis: controller !== null && !controller.whole_game_busy && !controller.katago_analysis_in_progress
    property var candidates: {
        if (!currentResult) return []
        const all = (currentResult.candidates || []).map(function(c, index) { return Object.assign({}, c, {sourceIndex: index}) })
        function rank(c) { return c.ranking_visits === undefined ? c.visits : c.ranking_visits }
        const engine = all.filter(function(c) { return !c.user_move }).sort(function(a,b) { return rank(b) - rank(a) || a.sourceIndex - b.sourceIndex })
        const primary = engine.slice(0,5)
        const extra = engine.slice(5).filter(function(c) { return c.focused })
        const own = all.filter(function(c) {
            return c.user_move && panel.activeTrialVertex.length > 0
                && JSON.stringify(c.vertex) === panel.activeTrialVertex
        })
        const missing = currentResult.missing_preferences
        return primary.concat(extra, own).map(function(c,index) { return Object.assign({},c,{recommended: !(missing && missing.review) && engine.length > 0 && c.sourceIndex === engine[0].sourceIndex}) })
    }
    property var decisions: (report.decisions || []).filter(function(d) {
        return (decisionRanking.currentIndex === 0 ? d.win_loss >= 5 : d.estimated_loss >= 1) && (colourFilter.currentIndex === 0
            || d.player === (colourFilter.currentIndex === 1 ? "Black" : "White"))
    }).sort(function(a, b) { return decisionRanking.currentIndex === 0 ? b.win_loss - a.win_loss : b.estimated_loss - a.estimated_loss })
    readonly property bool matchesLoaded: {
        const identity = gameIdentity
        const revision = contextRevision
        const savedReport = rawReport
        if (!controller) return false
        const move = controller.move_number
        const count = controller.move_count
        const stones = controller.stones_json
        const tree = controller.sgf_tree_json
        return controller.wholeGameMatchesLoaded()
    }
    onGameIdentityChanged: { clearOwnMove(); endPreview(); contextRevision++; startError = ""; selectedCandidate = -1; deeperRequested = false }
    readonly property var candidatePoints: {
        // Show the accepted trial immediately, before KataGo has a result.
        if (pendingWhyVertex.length && pendingWhyTurn === selectedTurn && matchesLoaded) {
            const v = JSON.parse(pendingWhyVertex)
            if (v.Point) return [{x: v.Point.x, y: report.board_size - 1 - v.Point.y,
                userMove: true, pending: true, selected: true,
                black: currentResult.current_player === "Black", label: "?"}]
        }
        if ((previewActive && previewStep > 1) || !showSuggestions || !matchesLoaded || !currentResult
                || controller.move_number !== selectedTurn) return []
        return candidates.map(function(c, index) {
            if (!c.vertex || !c.vertex.Point) return null
            return { x: c.vertex.Point.x, y: report.board_size - 1 - c.vertex.Point.y,
                visits: c.visits, label: c.user_move ? "?" : candidateLabel(index), recommended: c.recommended, userMove: c.user_move,
                selected: index === selectedCandidate }
        }).filter(function(p) { return p !== null })
    }
    // Separate from candidates: the recorded move is evidence, not an engine ranking.
    readonly property var playedMovePoint: {
        if (previewActive || choosingOwnMove || pendingWhyVertex.length
                || !matchesLoaded || !recordedMove || !controller
                || controller.move_number !== selectedTurn || !recordedMove.vertex.Point) return null
        return {x: recordedMove.vertex.Point.x, y: report.board_size - 1 - recordedMove.vertex.Point.y}
    }
    function investigatePlayedMove() {
        if (!recordedMove || !currentResult || !matchesLoaded || !controller || controller.whole_game_busy) return
        const vertex = recordedMove.vertex
        choosingOwnMove = true
        if (vertex === "Pass") investigatePoint(-1, -1)
        else investigatePoint(vertex.Point.x, report.board_size - 1 - vertex.Point.y)
    }
    signal navigate(int moveNumber)
    signal leaveReview()
    signal analysisStarted()
    background: Rectangle {
        color: panel.palette.window
        border.color: panel.palette.mid
        MouseArea { anchors.fill: parent; onWheel: function(wheel) { wheel.accepted = true } }
    }
    function vertexName(v) {
        if (v === "Pass") return qsTr("pass")
        return v && v.Point ? "ABCDEFGHJKLMNOPQRST"[v.Point.x] + (v.Point.y + 1) : "?"
    }
    function scoreName(value) { return (value >= 0 ? "B +" : "W +") + Math.abs(value).toFixed(1) }
    function showReportDecision(move) {
        reportDecisionMove = move
        selectTurn(move - 1)
        tabs.currentIndex = 1
    }
    function selectTurn(turn) {
        const wanted = Math.max(0, Math.min(results.length - 1, turn))
        navigating = true
        clearOwnMove()
        endPreview()
        selectedCandidate = -1
        selectedTurn = wanted
        navigate(wanted)
        navigating = false
        if (controller && controller.move_number !== wanted) {
            startError = qsTr("Could not open the position before move %1. The board is after move %2.")
                .arg(wanted + 1).arg(controller.move_number)
            selectedTurn = controller.move_number
        }
        graph.requestPaint()
    }
    function navigationUnavailable() { navigationNotice.text = qsTr("Open the analysed game and line to navigate this saved report.") }
    function beginReview() {
        reportDecisionMove = 0
        colourFilter.currentIndex = myColour === "Black" ? 1 : myColour === "White" ? 2 : 0
        clearOwnMove()
        endPreview()
        deeperRequested = false
        contextRevision++
        startError = ""
        navigationNotice.text = ""
        selectedCandidate = -1
        selectedTurn = controller ? controller.move_number : 0
        tabs.currentIndex = positionOnly ? 1 : 0
        if (matchesLoaded && report.total && (!positionOnly || report.focus_turn === selectedTurn)) {
            visits.value = report.visits
            komiInput.text = String(report.komi)
            rules.currentIndex = Math.max(0, rules.find(report.rules))
        } else {
            visits.value = visitBudget
            komiInput.text = komi
            rules.currentIndex = positionOnly ? 0 : Math.max(0, rules.find(standardRules))
        }
        settings.visible = !report.total
        graph.requestPaint()
    }
    function startAnalysis() {
        clearOwnMove()
        endPreview()
        selectedCandidate = -1
        startError = ""
        if (positionOnly) selectedTurn = controller.move_number
        const ok = positionOnly
            ? controller.analysePositionForReview(visits.value, komiInput.text, rules.currentText, executable, network, configuration, engine, remoteName)
            : controller.analyseWholeGame(visits.value, komiInput.text, rules.currentText, executable, network, configuration, engine, remoteName)
        if (!ok) startError = controller.whole_game_status
        else { settings.visible = false; analysisStarted() }
        contextRevision++
    }
    Dialog {
        id: savedRuns
        title: qsTr("Saved whole-game analyses")
        anchors.centerIn: parent
        modal: true
        width: Math.min(520, panel.width - 24)
        standardButtons: Dialog.Close
        contentItem: ListView {
            id: savedChoices
            implicitHeight: Math.min(contentHeight, panel.height / 2)
            clip: true
            delegate: ItemDelegate {
                required property var modelData
                width: ListView.view.width
                text: modelData.label
                highlighted: modelData.id === panel.report.run_id
                onClicked: { savedRuns.close(); panel.openSavedAnalysis(false, modelData.id) }
            }
        }
    }
    function openSavedAnalysis(automatic, runId) {
        clearOwnMove()
        endPreview()
        selectedCandidate = -1
        deeperRequested = false
        startError = ""
        if (!(runId ? controller.openSavedAnalysisRun(runId) : controller.openLatestSavedAnalysis(positionOnly))) {
            const message = controller.error_message
            // A game with no saved run is normal on first opening.
            startError = automatic === true && message === "No saved analysis for this game and scope" ? "" : message
            return
        }
        contextRevision++
        visits.value = report.visits
        komiInput.text = String(report.komi)
        rules.currentIndex = Math.max(0, rules.find(report.rules))
        settings.visible = false
        if (positionOnly) selectedTurn = controller.move_number
        else selectTurn(Math.min(controller.move_number, results.length - 1))
    }
    function analysePosition(budget, positionKomi) {
        visits.value = budget
        komiInput.text = positionKomi
        rules.currentIndex = 0
        startAnalysis()
    }
    function countBand(player, low, high) {
        return (report.decisions || []).filter(function(d) {
            const loss = Math.max(0, d.estimated_loss)
            return d.player === player && loss >= low && loss < high
        }).length
    }
    onResultsChanged: graph.requestPaint()
    onSelectedTurnChanged: graph.requestPaint()
    onShowWinRateChanged: graph.requestPaint()
    Connections {
        target: panel.controller
        function onWhole_game_reportChanged() {
            Qt.callLater(function() {
                if (panel.pendingWhyVertex.length && panel.pendingWhyTurn === panel.selectedTurn && panel.matchesLoaded) {
                    const index = panel.candidates.findIndex(function(c) { return JSON.stringify(c.vertex) === panel.pendingWhyVertex })
                    if (index >= 0) { panel.pendingWhyVertex = ""; panel.chooseCandidate(index); return }
                }
                if (panel.previewActive && panel.chosenCandidate && panel.matchesLoaded)
                    panel.previewCandidate(Math.min(panel.previewStep, panel.continuationLength))
            })
        }
        function onMove_numberChanged() {
            if (panel.navigating) return
            panel.clearOwnMove()
            panel.endPreview()
            panel.selectedTurn = panel.controller.move_number
            panel.selectedCandidate = -1
        }
    }
    Popup {
        id: estimatesHelp
        anchors.centerIn: parent
        width: Math.min(520, panel.width - 32)
        padding: 16
        modal: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        contentItem: ColumnLayout {
            Label { text: qsTr("About these estimates"); font.bold: true }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                text: qsTr("Estimates assume strong play; they are not your personal odds against this opponent. Point losses and winning-chance drops are prompts to investigate. A large loss in an already lost game need not be where the game was decided.\n\nWin-chance changes are in percentage points (pp). Shading on the graph marks positions without saved analysis.")
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                text: panel.report.rules ? qsTr("Saved analysis: %1 · komi %2 · visit budget: %3").arg(panel.report.rules).arg(panel.report.komi).arg(Visits.count(panel.report.visits)) : ""
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WrapAnywhere
                text: panel.report.provenance && panel.report.provenance.remote && !panel.report.identified
                    ? qsTr("Remote engine %1 could not be fully identified. You can review these results, but starting a fresh analysis may incur additional charges.").arg(panel.report.provenance.remote.name)
                    : panel.report.provenance ? qsTr("KataGo %1 · network %2 · config %3 · policy %4")
                    .arg(panel.report.provenance.katago_version || "?").arg(panel.report.provenance.network_sha256 || panel.report.provenance.network)
                    .arg(panel.report.provenance.remote ? panel.report.provenance.remote.identity.analysis_config_sha256 : panel.report.provenance.config_sha256 || panel.report.provenance.config).arg(panel.report.provenance.policy) : ""
            }
            Button { text: qsTr("Close"); onClicked: estimatesHelp.close() }
        }
    }
    contentItem: ColumnLayout {
        spacing: 8
        RowLayout {
            Layout.fillWidth: true
            Label { text: panel.positionOnly ? qsTr("Review position %1").arg(panel.selectedTurn) : qsTr("Review game"); font.bold: true; Layout.fillWidth: true }
            Button { text: panel.returnText; onClicked: panel.leaveReview(); ToolTip.visible: hovered; ToolTip.text: qsTr("Return to the previous database or Study view") }
        }
        Label { Layout.fillWidth: true; wrapMode: Text.Wrap; text: (panel.rankedGameTitle || qsTr("Current game")) + (panel.controller ? qsTr(" · %1 moves").arg(panel.controller.move_count) : "") + (panel.gameIdentity && panel.gameIdentity.recordedResult ? " · " + panel.gameIdentity.recordedResult : "") }
        Label {
            objectName: "recordedMoveHeading"
            Layout.fillWidth: true; wrapMode: Text.Wrap; font.bold: true
            text: (panel.myColour ? qsTr("You: %1 · ").arg(panel.myColour) : "")
                + (panel.recordedMove ? qsTr("Before move %1 · %2 played %3")
                    .arg(panel.selectedTurn + 1).arg(panel.recordedMove.colour).arg(panel.vertexName(panel.recordedMove.vertex))
                    : panel.controller && panel.selectedTurn === panel.controller.move_count ? qsTr("End of recorded game")
                    : qsTr("Before move %1").arg(panel.selectedTurn + 1)
                        + (panel.currentResult ? qsTr(" · %1 to play").arg(panel.currentResult.current_player) : ""))
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            font.bold: true
            visible: panel.previewActive || panel.pendingWhyVertex.length > 0
            text: panel.pendingWhyVertex.length > 0
                ? qsTr("Trying %1 · recorded game unchanged")
                    .arg(panel.investigatingMove)
                : qsTr("Trial continuation for %1 · showing %2 of %3 moves · recorded game unchanged")
                    .arg(panel.chosenCandidate ? panel.vertexName(panel.chosenCandidate.vertex) : "")
                    .arg(panel.previewStep).arg(panel.continuationLength)
        }
        RowLayout {
            Layout.fillWidth: true
            visible: panel.choosingOwnMove || panel.previewActive || panel.pendingWhyVertex.length > 0
            Button {
                text: panel.choosingOwnMove ? qsTr("Cancel choosing move") : qsTr("Back to game position")
                onClicked: panel.returnToGamePosition()
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                text: qsTr("Return here to compare another candidate or continue through the game.")
            }
        }
        RowLayout {
            visible: panel.reportDecisionMove > 0
            Layout.fillWidth: true
            Label { text: qsTr("Report entry: move %1").arg(panel.reportDecisionMove); Layout.fillWidth: true }
            Button { text: qsTr("Return to this decision"); onClicked: panel.showReportDecision(panel.reportDecisionMove) }
        }
        GridLayout {
            id: settings
            objectName: "reviewSettings"
            visible: !panel.report.total
            Layout.fillWidth: true
            columns: 2
            enabled: !panel.controller || !panel.controller.whole_game_busy
            Label { text: qsTr("Settings for the next analysis"); Layout.columnSpan: 2; Layout.fillWidth: true; wrapMode: Text.Wrap }
            Label { text: qsTr("Visit budget per position") }
            SpinBox { id: visits; from: 10; to: 100000; value: panel.visitBudget; editable: true; Layout.fillWidth: true }
            Label { text: qsTr("Analysis komi") }
            TextField { id: komiInput; text: panel.komi; Layout.fillWidth: true }
            Label { text: qsTr("Analysis rules") }
            ComboBox { id: rules; model: ["japanese", "chinese", "aga", "tromp-taylor"]; Layout.fillWidth: true }
        }
        RowLayout {
            Layout.fillWidth: true
            Button {
                objectName: "analysisMenuButton"
                text: qsTr("Analysis ▾")
                onClicked: analysisMenu.open()
                Menu {
                    id: analysisMenu
                    MenuItem {
                        objectName: "analysisSettingsAction"
                        text: qsTr("Analysis settings")
                        enabled: !panel.analysisBusy
                        checkable: true; checked: settings.visible
                        onTriggered: settings.visible = !settings.visible
                    }
                    MenuItem {
                        objectName: "openSavedAction"
                        text: panel.positionOnly ? qsTr("Open latest saved") : qsTr("Open preferred analysis")
                        enabled: panel.canStartAnalysis
                        onTriggered: panel.openSavedAnalysis()
                    }
                    MenuItem {
                        text: qsTr("Choose saved analysis…")
                        visible: !panel.positionOnly
                        enabled: panel.canStartAnalysis
                        onTriggered: {
                            savedChoices.model = JSON.parse(panel.controller.savedAnalysisChoices())
                            if (savedChoices.count) savedRuns.open()
                            else panel.startError = panel.controller.error_message
                        }
                    }
                    MenuItem {
                        text: qsTr("Use saved run as standard")
                        visible: !panel.positionOnly && panel.matchesLoaded && !!panel.report.complete
                        enabled: !panel.analysisBusy && !!panel.report.identified
                        onTriggered: panel.useReference(JSON.stringify(panel.report.provenance), panel.report.visits, panel.report.rules)
                    }
                    MenuItem {
                        objectName: "reanalyseAction"
                        text: panel.positionOnly ? qsTr("Analyse this position") : qsTr("Load / reanalyse")
                        enabled: panel.canStartAnalysis
                        onTriggered: panel.startAnalysis()
                    }
                    MenuSeparator {}
                    MenuItem { text: qsTr("About these estimates"); onTriggered: estimatesHelp.open() }
                }
            }
            Button {
                objectName: "resumeAnalysisButton"
                visible: !panel.analysisBusy && (!panel.report.complete || settings.visible)
                text: panel.positionOnly ? qsTr("Analyse position") : panel.report.complete ? qsTr("Load / reanalyse")
                    : panel.results.length ? qsTr("Resume") : qsTr("Start analysis")
                enabled: panel.canStartAnalysis
                onClicked: panel.startAnalysis()
            }
            Button {
                objectName: "pauseAnalysisButton"
                visible: panel.analysisBusy
                text: panel.controller && panel.controller.candidate_analysis_busy ? qsTr("Stop") : qsTr("Pause")
                onClicked: panel.controller.pauseWholeGame()
            }
            Label {
                objectName: "reviewStatus"
                Layout.fillWidth: true; wrapMode: Text.Wrap; text: panel.reviewStatus
                HoverHandler { id: statusHover }
                ToolTip.visible: statusHover.hovered
                ToolTip.text: panel.controller ? panel.controller.whole_game_status : ""
            }
        }
        Label {
            Layout.fillWidth: true; wrapMode: Text.Wrap
            visible: panel.matchesLoaded && text.length > 0
            text: panel.controller && panel.controller.whole_game_notice ? panel.controller.whole_game_notice : ""
        }
        ProgressBar {
            objectName: "analysisProgress"
            Layout.fillWidth: true
            from: 0; to: panel.report.total || 1; value: panel.report.completed || 0
            visible: panel.analysisBusy || (panel.hasReport && !panel.report.complete)
            indeterminate: panel.analysisBusy && (panel.positionOnly || !panel.report.total || panel.controller.whole_game_preparing === true)
        }
        Canvas {
            id: graph
            objectName: "reviewGraph"
            visible: !panel.positionOnly && panel.hasReport && !settings.visible
            Layout.fillWidth: true
            Layout.preferredHeight: Math.max(80, Math.min(150, panel.height * 0.18))
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            property real low: -10
            property real high: 10
            onPaint: {
                const ctx = getContext("2d")
                ctx.reset()
                if (panel.positionOnly) return
                ctx.fillStyle = panel.palette.base; ctx.fillRect(0, 0, width, height)
                low = panel.showWinRate ? 0 : -10; high = panel.showWinRate ? 100 : 10
                if (!panel.showWinRate) for (const r of panel.results) { low = Math.min(low, r.score_lead - 1); high = Math.max(high, r.score_lead + 1) }
                const count = Math.max(1, (panel.report.total || 1) - 1)
                function x(turn) { return 42 + turn / count * Math.max(1, graph.width - 52) }
                function y(result) { const v = panel.showWinRate ? result.win_rate * 100 : result.score_lead; return 12 + (high - v) / (high - low) * (graph.height - 40) }
                ctx.font = "11px sans-serif"; ctx.fillStyle = panel.palette.text
                ctx.fillText(high.toFixed(0), 3, 14); ctx.fillText(low.toFixed(0), 3, height - 28)
                const step = count > 200 ? 50 : count > 80 ? 20 : 10
                ctx.textAlign = "center"
                for (let turn = 0; turn < count; turn += step) {
                    if (count - turn < count * 45 / Math.max(1, graph.width - 52)) continue
                    ctx.fillText(String(turn), x(turn), height - 5)
                    ctx.strokeStyle = panel.palette.mid; ctx.beginPath(); ctx.moveTo(x(turn), 16); ctx.lineTo(x(turn), height - 25); ctx.stroke()
                }
                ctx.textAlign = "right"; ctx.fillText(String(count), width - 10, height - 5)
                ctx.textAlign = "left"
                const lastSaved = panel.results.filter(function(r) { return r !== null }).slice(-1)[0]
                if (lastSaved && lastSaved.turn_number < count) {
                    ctx.fillStyle = panel.palette.alternateBase
                    ctx.fillRect(x(lastSaved.turn_number) + 1, 16, Math.max(0, width - 10 - x(lastSaved.turn_number)), height - 42)
                    ctx.fillStyle = panel.palette.text
                }
                const zeroY = 12 + (high - (panel.showWinRate ? 50 : 0)) / (high - low) * (height - 40)
                ctx.strokeStyle = panel.palette.mid; ctx.beginPath(); ctx.moveTo(42, zeroY); ctx.lineTo(width - 10, zeroY); ctx.stroke()
                ctx.strokeStyle = panel.palette.highlight; ctx.lineWidth = 2; ctx.beginPath()
                panel.results.forEach(function(r, i) { if (i === 0) ctx.moveTo(x(r.turn_number), y(r)); else ctx.lineTo(x(r.turn_number), y(r)) }); ctx.stroke()
                ctx.fillStyle = panel.palette.text
                panel.decisions.slice(0, 8).forEach(function(d) { const r = panel.results[d.move]; if (r) { ctx.beginPath(); ctx.arc(x(d.move), y(r), 3, 0, Math.PI * 2); ctx.fill() } })
                ctx.strokeStyle = panel.palette.text; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(x(panel.selectedTurn), 8); ctx.lineTo(x(panel.selectedTurn), height - 25); ctx.stroke()
            }
            MouseArea {
                anchors.fill: parent
                onClicked: function(mouse) {
                    if (panel.results.length) panel.selectTurn(Math.round((mouse.x - 42) / Math.max(1, width - 52) * Math.max(1, (panel.report.total || 1) - 1)))
                }
            }
        }
        Flow {
            objectName: "graphControls"
            Layout.fillWidth: true
            spacing: 8
            RowLayout {
                ComboBox {
                    id: graphMetric
                    objectName: "graphMetric"
                    visible: !panel.positionOnly
                    model: [qsTr("Score (Black +)"), qsTr("Win % (Black)")]
                    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                        Math.max(scoreMetricWidth.advanceWidth, winMetricWidth.advanceWidth) + leftPadding + rightPadding
                            + (indicator ? indicator.width + spacing : 0))
                    TextMetrics { id: scoreMetricWidth; font: graphMetric.font; text: qsTr("Score (Black +)") }
                    TextMetrics { id: winMetricWidth; font: graphMetric.font; text: qsTr("Win % (Black)") }
                    currentIndex: panel.showWinRate ? 1 : 0
                    onActivated: panel.showWinRate = currentIndex === 1
                    Accessible.name: qsTr("Graph measure")
                }
                Label {
                    text: panel.currentResult ? (panel.positionOnly ? qsTr("%1 · Black win estimate %2%").arg(panel.scoreName(panel.currentResult.score_lead)).arg((panel.currentResult.win_rate * 100).toFixed(1))
                        : panel.showWinRate ? qsTr("Black %1%").arg((panel.currentResult.win_rate * 100).toFixed(1)) : panel.scoreName(panel.currentResult.score_lead)) : qsTr("No saved estimate")
                }
            }
            RowLayout {
                visible: !panel.positionOnly
                Button { Layout.preferredWidth: Math.max(32, implicitContentWidth + 16); text: "|‹"; Accessible.name: qsTr("First position"); enabled: panel.results.length > 0; onClicked: panel.selectTurn(0) }
                Button { Layout.preferredWidth: Math.max(32, implicitContentWidth + 16); text: "‹"; Accessible.name: qsTr("Previous position"); enabled: panel.selectedTurn > 0; onClicked: panel.selectTurn(panel.selectedTurn - 1) }
                Label { text: qsTr("After move %1").arg(panel.selectedTurn) }
                Button { Layout.preferredWidth: Math.max(32, implicitContentWidth + 16); text: "›"; Accessible.name: qsTr("Next position"); enabled: panel.selectedTurn + 1 < panel.results.length; onClicked: panel.selectTurn(panel.selectedTurn + 1) }
                Button { Layout.preferredWidth: Math.max(32, implicitContentWidth + 16); text: "›|"; Accessible.name: qsTr("Last saved position"); enabled: panel.results.length > 0; onClicked: panel.selectTurn(panel.results.length - 1) }
            }
            CheckBox { text: qsTr("Show AI suggestions"); checked: panel.showSuggestions; onToggled: panel.showSuggestions = checked }
            Label {
                visible: graph.visible && panel.decisions.length > 0
                width: Math.min(implicitWidth, parent.width)
                height: Math.max(implicitHeight, graphMetric.height)
                verticalAlignment: Text.AlignVCenter
                wrapMode: Text.Wrap
                text: (decisionRanking.currentIndex === 0 ? qsTr("● Largest win-chance drops") : qsTr("● Largest point losses"))
                    + (colourFilter.currentIndex === 1 ? qsTr(" · Black") : colourFilter.currentIndex === 2 ? qsTr(" · White") : "")
                HoverHandler { id: decisionLegendHover }
                ToolTip.visible: decisionLegendHover.hovered
                ToolTip.text: qsTr("Dots mark up to eight of the highest-ranked moves in Decisions, using its current filters. The dot colour does not indicate the player. Select a Decisions entry to investigate the move.")
            }
        }
        TabBar {
            id: tabs
            visible: !panel.positionOnly
            Layout.fillWidth: true
            TabButton { text: qsTr("Decisions") }
            TabButton { text: qsTr("Candidate moves") }
            TabButton { text: qsTr("Summary") }
        }
        ColumnLayout {
            visible: !panel.positionOnly && tabs.currentIndex === 0
            Layout.fillWidth: true
                    RowLayout {
                        ComboBox { id: decisionRanking; Layout.fillWidth: true; model: [qsTr("Win-chance drops ≥5 percentage points"), qsTr("Point losses ≥1 point")]; onCurrentIndexChanged: graph.requestPaint() }
                        ComboBox { id: colourFilter; model: [qsTr("Both"), qsTr("Black"), qsTr("White")]; onCurrentIndexChanged: graph.requestPaint() }
                    }
                    Row {
                        id: decisionColumns
                        // Match the scrollable rows, including their padding and
                        // any width reserved by the native scrollbar style.
                        Layout.preferredWidth: Math.max(0, scroller.availableWidth - 24)
                        Layout.maximumWidth: Layout.preferredWidth
                        Layout.alignment: Qt.AlignLeft
                        Layout.leftMargin: 12
                        spacing: 8
                        readonly property real valueWidth: Math.max(0, (width - decisionMoveHeading.width - decisionColourHeading.width - 3 * spacing) / 2)
                        Label { id: decisionMoveHeading; objectName: "decisionMoveHeading"; text: qsTr("Move"); width: Math.max(50, implicitWidth + 8); font.bold: true }
                        Label { id: decisionColourHeading; objectName: "decisionColourHeading"; text: qsTr("Colour"); width: Math.max(70, implicitWidth + 8); font.bold: true }
                        Label { objectName: "decisionLossHeading"; text: qsTr("Points lost"); width: decisionColumns.valueWidth; horizontalAlignment: Text.AlignRight; font.bold: true }
                        Label { objectName: "decisionWinHeading"; text: qsTr("Win-chance drop"); width: decisionColumns.valueWidth; horizontalAlignment: Text.AlignRight; font.bold: true }
                    }
        }
        ScrollView {
            id: scroller
            objectName: "reviewDetails"
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 80
            clip: true
            contentWidth: availableWidth
            ColumnLayout {
                width: scroller.availableWidth
                spacing: 8
                ColumnLayout {
                    visible: tabs.currentIndex === 0
                    Layout.fillWidth: true
                    Repeater {
                        model: panel.decisions.slice(0, 20)
                        delegate: ItemDelegate {
                            required property var modelData
                            Layout.fillWidth: true
                            leftPadding: 12; rightPadding: 12
                            highlighted: panel.selectedTurn === modelData.move - 1
                            contentItem: ColumnLayout {
                                Row {
                                    Layout.fillWidth: true
                                    spacing: decisionColumns.spacing
                                    Label { objectName: "decisionMoveCell"; text: modelData.move; width: decisionMoveHeading.width }
                                    Label { objectName: "decisionColourCell"; text: modelData.player; width: decisionColourHeading.width }
                                    Label { objectName: "decisionLossCell"; text: modelData.estimated_loss.toFixed(1); width: decisionColumns.valueWidth; horizontalAlignment: Text.AlignRight }
                                    Label { objectName: "decisionWinCell"; text: qsTr("%1 pp").arg(modelData.win_loss.toFixed(1)); width: decisionColumns.valueWidth; horizontalAlignment: Text.AlignRight }
                                }
                                Label {
                                    visible: panel.selectedTurn === modelData.move - 1
                                    text: panel.decisionContext(modelData)
                                    Layout.fillWidth: true; wrapMode: Text.Wrap
                                }
                                Button {
                                    visible: panel.selectedTurn === modelData.move - 1
                                    text: qsTr("Investigate played move")
                                    enabled: panel.currentResult !== null && panel.matchesLoaded && !panel.controller.whole_game_busy
                                    onClicked: { tabs.currentIndex = 1; panel.investigatePlayedMove() }
                                }
                            }
                            onClicked: panel.selectTurn(modelData.move - 1)
                        }
                    }
                    Label { visible: panel.decisions.length === 0; text: qsTr("No saved decisions above this threshold."); wrapMode: Text.Wrap; Layout.fillWidth: true }
                }
                ColumnLayout {
                    visible: tabs.currentIndex === 1
                    Layout.fillWidth: true
                    Label { text: panel.decisionContext(panel.currentDecision); Layout.fillWidth: true; wrapMode: Text.Wrap }
                    RowLayout {
                        Layout.fillWidth: true
                        Label {
                            Layout.fillWidth: true; wrapMode: Text.Wrap
                            text: panel.recommendedCandidate ? qsTr("Recommended: %1").arg(panel.vertexName(panel.recommendedCandidate.vertex)) : ""
                        }
                        Button {
                            text: qsTr("Investigate played move")
                            enabled: panel.recordedMove !== null && panel.currentResult !== null && panel.matchesLoaded && panel.controller !== null && !panel.controller.whole_game_busy
                            onClicked: panel.investigatePlayedMove()
                        }
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 4
                        Button {
                            text: panel.choosingOwnMove ? qsTr("Cancel choosing move") : qsTr("Why not this?")
                            enabled: panel.currentResult !== null && panel.matchesLoaded && (panel.controller !== null) && !panel.controller.whole_game_busy
                            onClicked: {
                                panel.endPreview()
                                panel.choosingOwnMove = !panel.choosingOwnMove
                                panel.startError = ""
                            }
                        }
                        Button {
                            text: qsTr("Try pass")
                            visible: panel.choosingOwnMove
                            enabled: (panel.controller !== null) && !panel.controller.whole_game_busy
                            onClicked: panel.investigatePoint(-1, -1)
                        }
                    }
                    Label {
                        visible: panel.choosingOwnMove
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: qsTr("Click an empty intersection to try your move, or choose Try pass. Click Cancel choosing move to leave this mode.")
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        visible: panel.investigatingMove.length > 0 && panel.controller !== null && panel.controller.candidate_analysis_busy
                        text: qsTr("Investigating your move: %1…").arg(panel.investigatingMove)
                    }
                    Label { text: qsTr("Square outline: played in the game; click it to investigate. Lettered circles: engine candidates. Why not this? lets you choose another move."); wrapMode: Text.Wrap; Layout.fillWidth: true }
                    Repeater {
                        model: panel.candidates
                        delegate: ItemDelegate {
                            required property var modelData
                            required property int index
                            Layout.fillWidth: true
                            highlighted: panel.selectedCandidate === index
                            ToolTip.visible: hovered && modelData.focused === true && !modelData.user_move
                            ToolTip.text: qsTr("Original candidate visits: %1").arg(Visits.count(modelData.ranking_visits))
                            contentItem: ColumnLayout {
                                Label { text: panel.candidateLabel(index) + " · " + panel.vertexName(modelData.vertex) + " · " + panel.scoreName(modelData.score_lead) + (modelData.recommended ? qsTr(" · Best move (KataGo recommendation)") : modelData.user_move ? qsTr(" · Your idea") : qsTr(" · Alternative")); Layout.fillWidth: true; wrapMode: Text.Wrap }
                                Label {
                                    Layout.fillWidth: true
                                    wrapMode: Text.Wrap
                                    opacity: 0.8
                                    text: qsTr("Black win estimate %1%").arg((modelData.win_rate * 100).toFixed(1))
                                        + (modelData.focused
                                            ? qsTr(" · Deeper search after move: %1 root visits").arg(Visits.count(modelData.visits))
                                            : qsTr(" · %1 candidate visits").arg(Visits.count(modelData.visits)))
                                }
                            }
                            onClicked: panel.chooseCandidate(index)
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        visible: panel.chosenCandidate !== null && !panel.choosingOwnMove
                        text: panel.chosenCandidate && panel.currentResult
                            ? qsTr("Exploring %1 %2: %3")
                                .arg(panel.currentResult.current_player)
                                .arg(panel.vertexName(panel.chosenCandidate.vertex))
                                .arg(panel.candidateEstimate(panel.chosenCandidate))
                                + (panel.recommendedCandidate && !panel.chosenCandidate.recommended
                                    ? qsTr("\nRecommended %1: %2")
                                        .arg(panel.vertexName(panel.recommendedCandidate.vertex))
                                        .arg(panel.candidateEstimate(panel.recommendedCandidate)) : "")
                            : ""
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 4
                        Button { text: qsTr("Back to game position"); enabled: panel.previewActive; onClicked: panel.returnToGamePosition() }
                        Button {
                            text: qsTr("Save move to study")
                            enabled: panel.chosenCandidate !== null && panel.matchesLoaded
                                     && (panel.controller !== null) && !panel.controller.whole_game_busy
                            onClicked: panel.saveCandidate(false)
                        }
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 4
                        Label { text: qsTr("Deeper search budget"); height: deeperVisits.implicitHeight; verticalAlignment: Text.AlignVCenter }
                        SpinBox {
                            id: deeperVisits
                            from: 10; to: 100000; value: 1000; stepSize: 100
                            editable: true
                            enabled: !panel.controller || !panel.controller.whole_game_busy
                            Accessible.name: qsTr("Visit budget after chosen move")
                        }
                        Button {
                            text: qsTr("Analyse this candidate more deeply")
                            enabled: panel.chosenCandidate !== null && panel.matchesLoaded
                                     && (panel.controller !== null) && !panel.controller.whole_game_busy
                                     && deeperVisits.value > panel.chosenCandidate.visits
                            onClicked: {
                                panel.deeperRequested = true
                                panel.startError = ""
                                if (!panel.controller.deepenWholeGameCandidate(panel.selectedTurn,
                                        panel.chosenCandidate.sourceIndex, deeperVisits.value,
                                        panel.executable, panel.engine, panel.remoteName))
                                    panel.startError = panel.controller.error_message
                            }
                        }
                        Button {
                            text: qsTr("Stop")
                            visible: (panel.controller !== null) && panel.controller.candidate_analysis_busy
                            onClicked: panel.controller.pauseWholeGame()
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        visible: panel.deeperRequested
                        text: panel.reviewStatus
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        visible: panel.previewActive
                        text: panel.showEngineLine
                            ? qsTr("Move %1 of %2%3 · source position unchanged")
                                .arg(panel.previewStep).arg(panel.continuationLength)
                                .arg(panel.previewStep > 0 && panel.chosenCandidate
                                     && panel.chosenCandidate.principal_variation[panel.previewStep - 1] === "Pass"
                                     ? qsTr(" (pass)") : "")
                            : qsTr("Trying candidate %1 · source position unchanged").arg(panel.chosenCandidate ? panel.vertexName(panel.chosenCandidate.vertex) : "")
                    }
                    CheckBox {
                        text: qsTr("Explore KataGo’s reply")
                        checked: panel.showEngineLine
                        enabled: panel.chosenCandidate !== null && panel.matchesLoaded
                        onToggled: {
                            panel.showEngineLine = checked
                            panel.previewCandidate(checked ? panel.continuationLength : 1)
                        }
                    }
                    ColumnLayout {
                        visible: panel.showEngineLine && panel.chosenCandidate !== null
                        Layout.fillWidth: true
                        Label {
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            text: qsTr("Use Next or the slider to explore a possible reply. This line helps test your idea; it does not by itself prove the move is bad.")
                        }
                        Slider {
                            Layout.fillWidth: true
                            from: 0
                            to: panel.continuationLength
                            stepSize: 1
                            snapMode: Slider.SnapAlways
                            value: panel.previewStep
                            enabled: panel.matchesLoaded
                            Accessible.name: qsTr("Engine continuation move")
                            onMoved: panel.previewCandidate(Math.round(value))
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: 4
                            Button {
                                text: qsTr("Previous")
                                enabled: panel.previewStep > 0
                                onClicked: panel.previewCandidate(panel.previewStep - 1)
                            }
                            Button {
                                text: qsTr("Next")
                                enabled: panel.chosenCandidate !== null && panel.matchesLoaded
                                         && panel.previewStep < panel.continuationLength
                                onClicked: panel.previewCandidate(panel.previewStep + 1)
                            }
                            Button {
                                text: qsTr("Save engine line to study")
                                enabled: panel.chosenCandidate !== null && panel.matchesLoaded
                                         && (panel.controller !== null) && !panel.controller.whole_game_busy
                                onClicked: panel.saveCandidate(true)
                            }
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        visible: (panel.controller !== null) && panel.controller.whole_game_busy
                        text: qsTr("Pause analysis before saving a continuation to a study.")
                    }
                }
                GridLayout {
                    visible: tabs.currentIndex === 2
                    columns: 3
                    Layout.fillWidth: true
                    Label { text: qsTr("Estimated loss"); Layout.fillWidth: true }
                    Label { text: qsTr("Black"); Layout.preferredWidth: 50; horizontalAlignment: Text.AlignRight }
                    Label { text: qsTr("White"); Layout.preferredWidth: 50; horizontalAlignment: Text.AlignRight }
                    Repeater {
                        model: ["Under 1 pt", "1–3 pts", "3–6 pts", "6+ pts"]
                        delegate: RowLayout {
                            required property string modelData
                            required property int index
                            Layout.columnSpan: 3
                            Layout.fillWidth: true
                            Label { text: modelData; Layout.fillWidth: true }
                            Label { text: panel.countBand("Black", [0,1,3,6][index], [1,3,6,Infinity][index]); Layout.preferredWidth: 50; horizontalAlignment: Text.AlignRight }
                            Label { text: panel.countBand("White", [0,1,3,6][index], [1,3,6,Infinity][index]); Layout.preferredWidth: 50; horizontalAlignment: Text.AlignRight }
                        }
                    }
                }
                Label { text: qsTr("These are estimates to investigate, especially at low visits."); wrapMode: Text.Wrap; Layout.fillWidth: true; opacity: 0.8 }
                Label { visible: panel.currentResult !== null; text: panel.currentResult ? qsTr("Position %1 · %2 root visits").arg(panel.selectedTurn).arg(Visits.count(panel.currentResult.visits)) : ""; wrapMode: Text.Wrap; Layout.fillWidth: true }
                Label { visible: text.length > 0; text: panel.currentResult ? (panel.currentResult.warnings || []).join("\n") : ""; wrapMode: Text.Wrap; Layout.fillWidth: true }
                Label { id: navigationNotice; Layout.fillWidth: true; wrapMode: Text.Wrap; text: "" }
            }
        }
    }
}
