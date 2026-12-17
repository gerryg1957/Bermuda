import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQml
import org.kde.kirigami as Kirigami
import org.bermuda.app

Kirigami.AbstractCard {
    id: root
    property Item searchResultsHost: null
    property bool searchSequenceInProgress: false

    property bool libraryNavigation: false
    onLibraryNavigationChanged: {
        if (!libraryNavigation) { gameView.contentX = 0; searchView.contentX = 0 }
        else Qt.callLater(function() { root.ensureTrialCounts() })
    }
    function ensureTrialCounts() {
        if (!libraryNavigation || !componentReadyForProjectLoad) return
        if (myGamesProjectPath.length > 0 && !myGamesProjectLoaded && !myGamesGameModel.loading)
            reloadMyGamesProject()
        if (databaseProjectPath.length > 0 && !databaseProjectLoaded && !databaseGameModel.loading)
            reloadDatabaseProject()
    }
    signal libraryTabRequested(int index)
    signal gameSelected(var game)
    signal analysisRequested(var game, string action)
    property var activeAnalysisGameId: -1
    property bool analysisBusy: false
    property var activeAnalysisReport: ({})
    readonly property var analysisStates: {
        try { return JSON.parse(myGamesGameModel.analysis_status_json || "{}") }
        catch (error) { return ({}) }
    }
    readonly property string analysisStatusError: myGamesGameModel.analysis_error
    function refreshAnalysisStatus() {
        if (visible && libraryNavigation && showingMyGames && myGamesProjectLoaded)
            myGamesGameModel.refreshAnalysis()
    }
    onVisibleChanged: if (visible) Qt.callLater(refreshAnalysisStatus)
    onAnalysisBusyChanged: Qt.callLater(refreshAnalysisStatus)
    Timer {
        interval: 2000; repeat: true
        running: root.visible && root.libraryNavigation && root.showingMyGames && root.analysisBusy
        onTriggered: root.refreshAnalysisStatus()
    }

    signal removeSelectedMyGameRequested()
    signal removeMyGameRequested(var game)
    signal continuationCandidateSelected(int boardX, int coreY, int count)
    signal continuationFilterCleared()
    signal sourceContinuationMapReady(var points)

    readonly property string databaseName: databaseGameModel.database_name
    readonly property real databaseGameCount: databaseGameModel.database_game_count
    readonly property real personalGameCount: myGamesGameModel.database_game_count
    readonly property bool databaseLoading: databaseGameModel.loading
    readonly property string databaseError: databaseGameModel.error_message

    property string databaseProjectPath: ""
    signal manageMyNamesRequested()
    signal personalReportRequested()
    signal addMyGamesRequested()
    signal addOgsGamesRequested()
    property bool importEnabled: true
    property var importedGameIds: []
    function showImportedGames(ids) {
        showCatalogue(true)
        importedGameIds = ids
        cataloguePlayer = ""; catalogueVersus = ""; catalogueColour = "either"
        catalogueEvent = ""; catalogueDateFrom = ""; catalogueDateTo = ""; catalogueResult = "any"
        personalResultIndex = 0
        sortColumn = "date"; sortAscending = false
        sortThenColumn = "none"; sortThirdColumn = "none"
        applyCatalogueSearch()
    }
    property string myGamesProjectPath: ""
    property bool showingMyGames: false
    property alias currentTabIndex: mainTabs.currentIndex
    property bool removeSelectedMyGameEnabled: false
    property string currentSearchProjectPath: ""
    property bool databaseSearchHasRun: false
    property bool myGamesSearchHasRun: false

    readonly property var searchModel:
        currentSearchProjectPath === myGamesProjectPath
        ? myGamesSearchModel
        : databaseSearchModel

    readonly property string projectPath:
        showingMyGames
        ? myGamesProjectPath
        : databaseProjectPath

    readonly property var gameModel:
        showingMyGames
        ? myGamesGameModel
        : databaseGameModel

    onGameModelChanged: Qt.callLater(refreshAnalysisStatus)

    property int selectedRow: -1
    property int databaseSelectedRow: -1
    property int myGamesSelectedRow: -1
    property var selectedMyGame: null
    property int selectedSearchRow: -1

    signal databaseLoadFailed()
    property bool databaseProjectLoaded: false
    property bool myGamesProjectLoaded: false

    readonly property bool projectLoaded:
        showingMyGames
        ? myGamesProjectLoaded
        : databaseProjectLoaded

    property var databaseCatalogueState: null
    property var myGamesCatalogueState: null
    readonly property bool searchHasRun:
        currentSearchProjectPath === myGamesProjectPath
        ? myGamesSearchHasRun
        : currentSearchProjectPath === databaseProjectPath
          ? databaseSearchHasRun
          : false

    readonly property bool searchInProgress:
        searchModel.search_in_progress
    readonly property int searchResultCount:
        searchView.count
    property int searchPatternWidth: 0
    property int searchPatternHeight: 0
    property int searchBoardSize: 0
    property int searchPatternLeft: 0
    property int searchPatternBottom: 0
    property var pendingSearchGame: null
    property bool continuationFilterActive: false
    property int continuationFilterAppearances: 0
    property int selectedContinuationX: -1
    property int selectedContinuationCoreY: -1
    property var continuationCandidates: []
    property var comparisonCandidateA: null
    property var comparisonCandidateB: null

    readonly property var nextMoveDistribution: {
        const json = searchModel.next_move_distribution_json

        if (json.length === 0 || json === "{}")
            return null

        try {
            return JSON.parse(json)
        } catch (error) {
            console.warn(
                        "Could not decode next-move distribution: "
                        + error)

            return null
        }
    }

    readonly property var searchOutcomeSummary: {
        const json = searchModel.outcome_summary_json

        if (json.length === 0 || json === "{}")
            return null

        try {
            return JSON.parse(json)
        } catch (error) {
            console.warn(
                        "Could not decode current search outcomes: "
                        + error)

            return null
        }
    }

    readonly property string searchOutcomeText: {
        const summary = searchOutcomeSummary

        if (summary === null)
            return ""

        const games = Number(summary.games)

        if (games === 0)
            return qsTr("No matching games")

        const blackWins = Number(summary.blackWins)
        const whiteWins = Number(summary.whiteWins)
        const decisiveGames = blackWins + whiteWins
        const gameText = games === 1
                         ? qsTr("1 game")
                         : qsTr("%1 games").arg(games)

        if (decisiveGames === 0)
            return qsTr("%1 · no recorded winner").arg(gameText)

        const blackPercent = 100.0 * blackWins / decisiveGames
        const whitePercent = 100.0 * whiteWins / decisiveGames

        return qsTr("%1 · B %2% · W %3%")
            .arg(gameText)
            .arg(blackPercent.toFixed(1))
            .arg(whitePercent.toFixed(1))
    }

    /*
     * Count only immediate next moves that actually fall inside the
     * rectangle selected by the user.  The continuation display also
     * contains a margin around that rectangle, so its complete point
     * list must not be treated as "local" evidence.
     */
    readonly property int nextMoveInPatternCount: {
        const distribution = nextMoveDistribution

        if (distribution === null
                || distribution.points === undefined
                || searchPatternWidth <= 0
                || searchPatternHeight <= 0) {
            return 0
        }

        let total = 0

        for (const point of distribution.points) {
            const x = Number(point.x)
            const y = Number(point.y)

            if (x >= 0
                    && y >= 0
                    && x < searchPatternWidth
                    && y < searchPatternHeight) {
                total += Number(point.count)
            }
        }

        return total
    }

    function showSourceContinuationMap() {
        const distribution = nextMoveDistribution

        if (distribution === null
                || distribution.points === undefined
                || searchBoardSize <= 0) {
            return
        }

        const points = []

        for (const point of distribution.points) {
            const boardX = searchPatternLeft + Number(point.x)
            const coreY = searchPatternBottom + Number(point.y)

            /*
             * Continuation statistics include a margin around the selected
             * pattern. At an edge or corner, some normalised margin points
             * can therefore lie outside this particular board occurrence.
             */
            if (boardX < 0 || coreY < 0
                    || boardX >= searchBoardSize
                    || coreY >= searchBoardSize) {
                continue
            }

            points.push({
                "x": boardX,
                "coreY": coreY,
                "count": Number(point.count)
            })
        }

        setContinuationCandidates(
                    points,
                    searchBoardSize,
                    searchPatternLeft,
                    searchPatternBottom,
                    "identity")

        sourceContinuationMapReady(points)
    }

    onSearchInProgressChanged: {
        if (searchInProgress)
            resetSearchResultFilters()

        if (!searchInProgress && !searchSequenceInProgress && nextMoveDistribution !== null)
            Qt.callLater(function() {
                if (!root.searchInProgress && !root.searchSequenceInProgress)
                    root.showSourceContinuationMap()
            })
    }

    readonly property bool searchResultsSelected:
    mainTabs.currentIndex === 2

    readonly property string searchErrorMessage:
        searchModel.error_message

    property string sortColumn: "none"
    property bool sortAscending: false
    property string sortThenColumn: "none"
    property bool sortThenAscending: true
    property string sortThirdColumn: "none"
    property bool sortThirdAscending: true

    property bool whiteColumnFirst: false
    readonly property real catalogueTableWidth: playerColumnWidth * 2 + 32 + dateColumnWidth + resultColumnWidth + komiColumnWidth + eventColumnWidth + (showingMyGames ? analysisColumnWidth : 0) + 24
    Label { id: analysisColumnFontProbe; visible: false }
    TextMetrics { id: analysisResumeWidth; font: analysisColumnFontProbe.font; text: qsTr("Resume · 999/999") }
    TextMetrics { id: analysisRunningWidth; font: analysisColumnFontProbe.font; text: qsTr("Analysing · 999/999") }
    readonly property int analysisColumnWidth: Math.ceil(Math.max(170,
        analysisResumeWidth.advanceWidth + 80,
        analysisRunningWidth.advanceWidth + 80))
    readonly property int playerColumnWidth: 135
    readonly property int dateColumnWidth: 95
    readonly property int resultColumnWidth: 60
    readonly property int komiColumnWidth: 42
    readonly property int eventColumnWidth: 240

    property string cataloguePlayer: ""
    property string catalogueVersus: ""
    property string catalogueColour: "either"
    property string catalogueEvent: ""
    property string catalogueDateFrom: ""
    property string catalogueDateTo: ""
    property int personalResultIndex: 0
    property string catalogueResult: "any"

    // These are the criteria that produced the rows currently displayed.
    // Editing or clearing the fields above does not alter the result set
    // until the user explicitly starts another catalogue search.
    property string appliedCataloguePlayer: ""
    property string appliedCatalogueVersus: ""
    property string appliedCatalogueColour: "either"
    property string appliedCatalogueEvent: ""
    property string appliedCatalogueDateFrom: ""
    property string appliedCatalogueDateTo: ""
    property string appliedCatalogueResult: "any"
    readonly property string catalogueSearchSummary: {
        const parts = []
        if (appliedCataloguePlayer.length) parts.push(qsTr("Player: %1").arg(appliedCataloguePlayer))
        if (appliedCatalogueVersus.length) parts.push(qsTr("Versus: %1").arg(appliedCatalogueVersus))
        if (appliedCatalogueColour !== "either") parts.push(qsTr("Colour: %1").arg(appliedCatalogueColour))
        if (appliedCatalogueEvent.length) parts.push(qsTr("Event: %1").arg(appliedCatalogueEvent))
        if (appliedCatalogueDateFrom.length) parts.push(qsTr("From: %1").arg(appliedCatalogueDateFrom))
        if (appliedCatalogueDateTo.length) parts.push(qsTr("To: %1").arg(appliedCatalogueDateTo))
        if (showingMyGames && personalResultIndex !== 0) parts.push(personalResultBox.currentText)
        if (appliedCatalogueResult !== "any") parts.push(qsTr("Result: %1").arg(appliedCatalogueResult))
        return parts.length ? qsTr("Current search — %1").arg(parts.join(" · ")) : ""
    }


    property string searchFilterPlayer: ""
    property string searchFilterVersus: ""
    property string searchFilterColour: "either"
    property string searchFilterEvent: ""
    property string searchFilterDateFrom: ""
    property string searchFilterDateTo: ""
    property string searchFilterResult: "any"

    property string searchSortColumn: "none"
    property bool searchSortAscending: false

    readonly property bool catalogueLoading: gameModel.loading

    padding: 0



    function captureCatalogueState() {
        return {
            cataloguePlayer: cataloguePlayer,
            catalogueVersus: catalogueVersus,
            catalogueColour: catalogueColour,
            catalogueEvent: catalogueEvent,
            catalogueDateFrom: catalogueDateFrom,
            catalogueDateTo: catalogueDateTo,
            catalogueResult: catalogueResult,

            appliedCataloguePlayer: appliedCataloguePlayer,
            appliedCatalogueVersus: appliedCatalogueVersus,
            appliedCatalogueColour: appliedCatalogueColour,
            appliedCatalogueEvent: appliedCatalogueEvent,
            appliedCatalogueDateFrom: appliedCatalogueDateFrom,
            appliedCatalogueDateTo: appliedCatalogueDateTo,
            appliedCatalogueResult: appliedCatalogueResult,

            sortColumn: sortColumn,
            sortAscending: sortAscending,
            sortThenColumn: sortThenColumn,
            sortThenAscending: sortThenAscending,
            sortThirdColumn: sortThirdColumn,
            sortThirdAscending: sortThirdAscending
        }
    }

    function applyCatalogueState(state) {
        if (state === null)
            return

        cataloguePlayer = state.cataloguePlayer
        catalogueVersus = state.catalogueVersus
        catalogueColour = state.catalogueColour
        catalogueEvent = state.catalogueEvent
        catalogueDateFrom = state.catalogueDateFrom
        catalogueDateTo = state.catalogueDateTo
        catalogueResult = state.catalogueResult

        appliedCataloguePlayer = state.appliedCataloguePlayer
        appliedCatalogueVersus = state.appliedCatalogueVersus
        appliedCatalogueColour = state.appliedCatalogueColour
        appliedCatalogueEvent = state.appliedCatalogueEvent
        appliedCatalogueDateFrom = state.appliedCatalogueDateFrom
        appliedCatalogueDateTo = state.appliedCatalogueDateTo
        appliedCatalogueResult = state.appliedCatalogueResult

        sortColumn = state.sortColumn
        sortAscending = state.sortAscending
        sortThenColumn = state.sortThenColumn
        sortThenAscending = state.sortThenAscending
        sortThirdColumn = state.sortThirdColumn
        sortThirdAscending = state.sortThirdAscending
    }

    function saveCurrentCatalogueState() {
        if (showingMyGames) {
            myGamesCatalogueState = captureCatalogueState()
            myGamesSelectedRow = selectedRow
        } else {
            databaseCatalogueState = captureCatalogueState()
            databaseSelectedRow = selectedRow
        }
    }

    function resetCatalogueSelection(myGames) {
        if (myGames) {
            myGamesSelectedRow = -1
            selectedMyGame = null

            if (showingMyGames)
                selectedRow = -1
        } else {
            databaseSelectedRow = -1

            if (!showingMyGames)
                selectedRow = -1
        }
    }

    function clearCurrentCatalogueSelection() {
        resetCatalogueSelection(showingMyGames)
    }

    function loadCatalogue(model, path, state, myGames) {
        resetCatalogueSelection(myGames)

        if (myGames)
            myGamesProjectLoaded = false
        else
            databaseProjectLoaded = false

        if (path.length === 0)
            return

        if (!model.loadFilteredProject(
                    path,
                    state.sortColumn,
                    state.sortAscending,
                    state.sortThenColumn,
                    state.sortThenAscending,
                    state.sortThirdColumn,
                    state.sortThirdAscending,
                    state.appliedCataloguePlayer,
                    state.appliedCatalogueVersus,
                    state.appliedCatalogueColour,
                    state.appliedCatalogueEvent,
                    state.appliedCatalogueDateFrom,
                    state.appliedCatalogueDateTo,
                    state.appliedCatalogueResult, myGames, myGames ? personalResultIndex : 0)) {
            if (myGames)
                myGamesProjectLoaded = false
            else
                root.databaseLoadFailed()
        }
    }

    function loadProject() {
        saveCurrentCatalogueState()

        if (showingMyGames) {
            loadCatalogue(
                myGamesGameModel,
                myGamesProjectPath,
                myGamesCatalogueState,
                true)
        } else {
            loadCatalogue(
                databaseGameModel,
                databaseProjectPath,
                databaseCatalogueState,
                false)
        }
    }

    function reloadDatabaseProject() {
        if (!componentReadyForProjectLoad) {
            databaseProjectLoaded = false
            return
        }

        if (!showingMyGames)
            databaseCatalogueState = captureCatalogueState()

        loadCatalogue(
            databaseGameModel,
            databaseProjectPath,
            databaseCatalogueState,
            false)
    }

    function reloadMyGamesProject() {
        if (!componentReadyForProjectLoad) {
            myGamesProjectLoaded = false
            return
        }

        if (showingMyGames)
            myGamesCatalogueState = captureCatalogueState()

        loadCatalogue(
            myGamesGameModel,
            myGamesProjectPath,
            myGamesCatalogueState,
            true)
    }

    function ensureCurrentProjectLoaded() {
        if (showingMyGames) {
            if (!myGamesProjectLoaded) {
                loadCatalogue(
                    myGamesGameModel,
                    myGamesProjectPath,
                    myGamesCatalogueState,
                    true)
            }
        } else {
            if (!databaseProjectLoaded) {
                loadCatalogue(
                    databaseGameModel,
                    databaseProjectPath,
                    databaseCatalogueState,
                    false)
            }
        }
    }

    function showCatalogue(myGames) {
        if (showingMyGames !== myGames)
            selectCatalogue(myGames)

        mainTabs.currentIndex = myGames ? 1 : 0
    }

    function selectCatalogue(myGames) {
        if (showingMyGames === myGames)
            return

        saveCurrentCatalogueState()
        clearSearchResults()

        showingMyGames = myGames

        if (showingMyGames) {
            applyCatalogueState(myGamesCatalogueState)
            selectedRow = myGamesSelectedRow
        } else {
            applyCatalogueState(databaseCatalogueState)
            selectedRow = databaseSelectedRow
        }

        ensureCurrentProjectLoaded()
    }

    function showAllGames() {
        if (showingMyGames) personalResultIndex = 0
        cataloguePlayer = ""
        catalogueVersus = ""
        catalogueColour = "either"
        catalogueEvent = ""
        catalogueDateFrom = ""
        catalogueDateTo = ""
        catalogueResult = "any"
        cataloguePlayerField.text = ""
        catalogueVersusField.text = ""
        catalogueColourBox.currentIndex = 0
        applyCatalogueSearch()
    }

    function applyCatalogueSearch() {
        appliedCataloguePlayer = cataloguePlayer
        appliedCatalogueVersus = catalogueVersus
        appliedCatalogueColour = catalogueColour
        appliedCatalogueEvent = catalogueEvent
        appliedCatalogueDateFrom = catalogueDateFrom
        appliedCatalogueDateTo = catalogueDateTo
        appliedCatalogueResult = catalogueResult

        loadProject()
    }

    function filterSearchResults() {
        appliedSearchExtraFilterCount = extraFilterCount(
            searchFilterEvent, searchFilterDateFrom, searchFilterDateTo, searchFilterResult)
        selectedSearchRow = -1

        searchModel.filterResults(
                    searchFilterPlayer,
                    searchFilterVersus,
                    searchFilterColour,
                    searchFilterEvent,
                    searchFilterDateFrom,
                    searchFilterDateTo,
                    searchFilterResult)
    }

    function resetSearchResultFilters() {
        appliedSearchExtraFilterCount = 0
        searchFilterPlayer = ""
        searchFilterVersus = ""
        searchFilterColour = "either"
        searchFilterEvent = ""
        searchFilterDateFrom = ""
        searchFilterDateTo = ""
        searchFilterResult = "any"

        searchFilterPlayerField.text = ""
        searchFilterVersusField.text = ""

        searchFilterColourBox.currentIndex = 0
    }

    function clearSearchResultFilters() {
        resetSearchResultFilters()
        filterSearchResults()
    }

    function resetSearchResultSort() {
        searchSortColumn = "none"
        searchSortAscending = false
    }

    function searchSortHeaderText(column, title) {
        if (searchSortColumn !== column)
            return title + " ↕"

        return title + (searchSortAscending ? " ▲" : " ▼")
    }

    function sortSearchResults(column, firstAscending) {
        if (!searchHasRun || searchModel.search_in_progress)
            return

        selectedSearchRow = -1
        pendingSearchGame = null

        if (searchSortColumn === column) {
            searchSortAscending = !searchSortAscending
        } else {
            searchSortColumn = column
            searchSortAscending = firstAscending
        }

        if (!searchModel.sortResults(
                    column,
                    searchSortAscending)) {
            console.warn(searchModel.error_message)
        }
    }

    function catalogueSortDirectionLabels(column) {
        if (column === "none")
            return [qsTr("Direction")]

        if (column === "date")
            return [qsTr("Oldest first"), qsTr("Newest first")]

        return [qsTr("A → Z"), qsTr("Z → A")]
    }

    function normaliseCatalogueSort() {
        if (sortColumn === "none") {
            sortThenColumn = "none"
            sortThirdColumn = "none"
            return
        }

        if (sortThenColumn === sortColumn)
            sortThenColumn = "none"

        if (sortThenColumn === "none") {
            sortThirdColumn = "none"
            return
        }

        if (sortThirdColumn === sortColumn
                || sortThirdColumn === sortThenColumn) {
            sortThirdColumn = "none"
        }
    }

    function setCatalogueSortColumn(level, column) {
        const firstAscending = column === "date" ? false : true

        if (level === 0) {
            sortColumn = column
            sortAscending = firstAscending
        } else if (level === 1) {
            sortThenColumn = column

            if (column !== "none")
                sortThenAscending = firstAscending
        } else {
            sortThirdColumn = column

            if (column !== "none")
                sortThirdAscending = firstAscending
        }

        normaliseCatalogueSort()
        loadProject()
    }

    function setCatalogueSortDirection(level, ascending) {
        if (level === 0)
            sortAscending = ascending
        else if (level === 1)
            sortThenAscending = ascending
        else
            sortThirdAscending = ascending

        loadProject()
    }

    function sortBy(column, firstAscending) {
        if (sortColumn === column) {
            sortAscending = !sortAscending
        } else {
            sortColumn = column
            sortAscending = firstAscending
        }

        normaliseCatalogueSort()
        loadProject()
    }

    function sortHeaderText(column, title) {
    if (sortColumn !== column)
        return title + " ↕"

    return title + (sortAscending ? " ▲" : " ▼")
}

    Connections {
        target: databaseGameModel

        function onLoadFinished(success) {
            root.databaseProjectLoaded = success
            if (!success) root.databaseLoadFailed()
        }
    }

    Connections {
        target: myGamesGameModel
        function onLoading_moreChanged() {
            if (!myGamesGameModel.loading_more) root.refreshAnalysisStatus()
        }

        function onLoadFinished(success) {
            root.myGamesProjectLoaded = success
            if (success) root.refreshAnalysisStatus()
        }
    }

    // A compact indicator replaces the decorative pouring-stones overlay.
    Rectangle {
        anchors.fill: parent
        visible: root.catalogueLoading
        z: 1000
        color: Kirigami.Theme.backgroundColor
        MouseArea { anchors.fill: parent }
        ColumnLayout {
            anchors.centerIn: parent
            width: Math.min(280, parent.width - 32)
            Label { text: qsTr("Loading catalogue…"); Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter }
            ProgressBar { indeterminate: root.catalogueLoading; Layout.fillWidth: true }
        }
    }

    function searchHasRunFor(searchProjectPath) {
        if (searchProjectPath === databaseProjectPath)
            return databaseSearchHasRun

        if (searchProjectPath === myGamesProjectPath)
            return myGamesSearchHasRun

        return false
    }

    function showSearchResults(searchProjectPath) {
        if (!searchHasRunFor(searchProjectPath))
            return false

        selectedSearchRow = -1
        pendingSearchGame = null

        continuationFilterActive = false
        continuationFilterAppearances = 0
        selectedContinuationX = -1
        selectedContinuationCoreY = -1
        continuationCandidates = []
        comparisonCandidateA = null
        comparisonCandidateB = null

        currentSearchProjectPath = searchProjectPath
        mainTabs.currentIndex = 2

        /*
         * Search-result text filters are common UI controls. Apply the
         * currently visible filter to whichever retained result set becomes
         * active; this is an in-memory operation, not another corpus search.
         */
        filterSearchResults()

        if (searchSortColumn !== "none") {
            searchModel.sortResults(
                searchSortColumn,
                searchSortAscending)
        }

        Qt.callLater(showSourceContinuationMap)
        return true
    }

    function clearSearchResults() {
        selectedSearchRow = -1
        pendingSearchGame = null
        databaseSearchHasRun = false
        myGamesSearchHasRun = false
        currentSearchProjectPath = ""
        searchPatternWidth = 0
        searchPatternHeight = 0
        searchBoardSize = 0
        searchPatternLeft = 0
        searchPatternBottom = 0
        continuationFilterActive = false
        continuationFilterAppearances = 0
        selectedContinuationX = -1
        selectedContinuationCoreY = -1
        continuationCandidates = []
        comparisonCandidateA = null
        comparisonCandidateB = null
        resetSearchResultSort()
        databaseSearchModel.clearResults()
        myGamesSearchModel.clearResults()
    }

    function searchProject(searchProjectPath,
                           boardSize,
                           stonesJson,
                           left,
                           bottom,
                           width,
                           height,
                           includeHandicapGames) {
        selectedSearchRow = -1
        pendingSearchGame = null
        currentSearchProjectPath = searchProjectPath
        searchPatternWidth = width
        searchPatternHeight = height
        searchBoardSize = boardSize
        searchPatternLeft = left
        searchPatternBottom = bottom
        continuationFilterActive = false
        continuationFilterAppearances = 0
        selectedContinuationX = -1
        selectedContinuationCoreY = -1
        continuationCandidates = []
        comparisonCandidateA = null
        comparisonCandidateB = null

        resetSearchResultSort()

        const targetModel =
            searchProjectPath === myGamesProjectPath
            ? myGamesSearchModel
            : databaseSearchModel

        targetModel.clearResults()
        mainTabs.currentIndex = 2

        const started = targetModel.searchProject(
                            searchProjectPath,
                            boardSize,
                            stonesJson,
                            left,
                            bottom,
                            width,
                            height,
                            includeHandicapGames)

        if (started) {
            if (searchProjectPath === myGamesProjectPath)
                myGamesSearchHasRun = true
            else
                databaseSearchHasRun = true
        } else {
            console.warn(targetModel.error_message)
        }
        return started
    }

    function appearanceCountText(count) {
        return count === 1
               ? qsTr("1 appearance")
               : qsTr("%1 appearances").arg(count)
    }

    function gameCountText(count) {
        return count === 1
               ? qsTr("1 game")
               : qsTr("%1 games").arg(count)
    }

    function endedGameCountText(count) {
        return count === 1
               ? qsTr("1 game ended")
               : qsTr("%1 games ended").arg(count)
    }

    function goCoordinate(boardX, coreY) {
        const columns = "ABCDEFGHJKLMNOPQRST"

        if (boardX < 0 || boardX >= columns.length || coreY < 0)
            return "?"

        return columns.charAt(boardX) + (searchBoardSize - coreY)
    }

    function setContinuationCandidates(points,
                                       boardSize,
                                       left,
                                       bottom,
                                       transformation) {
        const candidates = []

        comparisonCandidateA = null
        comparisonCandidateB = null

        if (points === undefined || points === null) {
            continuationCandidates = candidates
            return
        }

        for (const point of points) {
            let outcomes = {
                "games": 0,
                "blackWins": 0,
                "whiteWins": 0,
                "draws": 0,
                "unknown": 0
            }

            try {
                const outcomeJson =
                    searchModel.continuationOutcomeSummaryAtOccurrence(
                        point.x,
                        point.coreY,
                        left,
                        bottom,
                        transformation)

                if (outcomeJson.length > 0 && outcomeJson !== "{}")
                    outcomes = JSON.parse(outcomeJson)
            } catch (error) {
                console.warn(
                            "Could not decode continuation outcomes: "
                            + error)
            }

            candidates.push({
                "x": point.x,
                "coreY": point.coreY,
                "count": Number(point.count),
                "gameCount": Number(outcomes.games),
                "coordinate": goCoordinate(point.x, point.coreY),
                "blackWins": Number(outcomes.blackWins),
                "whiteWins": Number(outcomes.whiteWins),
                "draws": Number(outcomes.draws),
                "unknown": Number(outcomes.unknown)
            })
        }

        candidates.sort(function(a, b) {
            if (a.count !== b.count)
                return b.count - a.count

            if (a.gameCount !== b.gameCount)
                return b.gameCount - a.gameCount

            if (a.coreY !== b.coreY)
                return a.coreY - b.coreY

            return a.x - b.x
        })

        continuationCandidates = candidates
    }

    function clearContinuationCandidates() {
        continuationCandidates = []
        comparisonCandidateA = null
        comparisonCandidateB = null
    }

    function sameContinuationCandidate(first, second) {
        return first !== null
               && second !== null
               && first.x === second.x
               && first.coreY === second.coreY
    }

    function selectComparisonCandidate(slot, candidate) {
        if (slot === "A") {
            comparisonCandidateA = candidate

            if (sameContinuationCandidate(
                        comparisonCandidateA,
                        comparisonCandidateB)) {
                comparisonCandidateB = null
            }

            return
        }

        comparisonCandidateB = candidate

        if (sameContinuationCandidate(
                    comparisonCandidateA,
                    comparisonCandidateB)) {
            comparisonCandidateA = null
        }
    }

    function showComparisonCandidate(candidate) {
        if (candidate === null)
            return

        continuationCandidateSelected(
                    candidate.x,
                    candidate.coreY,
                    candidate.count)
    }

    function continuationAtOccurrenceIsSelected(
            boardX, coreY, left, bottom, transformation) {
        return searchModel.continuationAtOccurrenceIsSelected(
                    boardX,
                    coreY,
                    left,
                    bottom,
                    transformation)
    }

    function filterContinuationAtOccurrence(boardX, coreY, left, bottom, transformation, appearanceCount) {
        selectedSearchRow = -1
        pendingSearchGame = null
        const filtered = searchModel.filterContinuationAtOccurrence(
                             boardX, coreY, left, bottom, transformation)
        if (!filtered)
            return false
        continuationFilterActive = true
        continuationFilterAppearances = appearanceCount
        selectedContinuationX = boardX
        selectedContinuationCoreY = coreY
        return true
    }

    function clearContinuationFilter() {
        selectedSearchRow = -1
        pendingSearchGame = null
        continuationFilterActive = false
        continuationFilterAppearances = 0
        selectedContinuationX = -1
        selectedContinuationCoreY = -1
        searchModel.clearContinuationFilter()
        continuationFilterCleared()
    }

    /*
     * A bound projectPath may change while this component is being
     * constructed.  Do not start a catalogue load at that point and then
     * start the same load again from Component.onCompleted.
     *
     * Besides doing duplicate work, two simultaneous database opens can
     * race when an older database needs a schema migration.
     */
    property bool componentReadyForProjectLoad: false

    onDatabaseProjectPathChanged: {
        databaseProjectLoaded = false
        Qt.callLater(function() { root.ensureTrialCounts() })

        if (componentReadyForProjectLoad && !showingMyGames)
            ensureCurrentProjectLoaded()
    }

    onMyGamesProjectPathChanged: {
        myGamesProjectLoaded = false
        Qt.callLater(function() { root.ensureTrialCounts() })

        if (componentReadyForProjectLoad && showingMyGames)
            ensureCurrentProjectLoaded()
    }

    Component.onCompleted: {
        databaseCatalogueState = captureCatalogueState()
        myGamesCatalogueState = captureCatalogueState()

        componentReadyForProjectLoad = true
        ensureCurrentProjectLoaded()
        Qt.callLater(function() { root.ensureTrialCounts() })
    }

    GameListModel {
        id: databaseGameModel
    }

    GameListModel {
        id: myGamesGameModel
        occurrence_mode: true
    }

    SearchResultModel {
        id: databaseSearchModel
    }

    SearchResultModel {
        id: myGamesSearchModel
    }

    Connections {
        target: root.searchModel

        function onOccurrencesLoaded(rowNumber,
                                     occurrencesJson,
                                     errorMessage) {
            if (rowNumber !== root.selectedSearchRow
                    || root.pendingSearchGame === null) {
                return
            }

            const game = root.pendingSearchGame
            root.pendingSearchGame = null

            if (errorMessage.length > 0) {
                console.warn(errorMessage)
                return
            }

            try {
                game.matchOccurrences = JSON.parse(occurrencesJson)
            } catch (error) {
                console.warn("Could not decode match occurrences: "
                             + error)
                return
            }

            game.preferredMatchIndex = 0

            if (root.continuationFilterActive) {
                for (let occurrenceIndex = 0;
                     occurrenceIndex < game.matchOccurrences.length;
                     ++occurrenceIndex) {
                    if (game.matchOccurrences[occurrenceIndex]
                            .selectedContinuationMatch === true) {
                        game.preferredMatchIndex = occurrenceIndex
                        break
                    }
                }
            }

            root.gameSelected(game)
        }
    }


    function extraFilterCount(event, from, to, result) {
        return (event.trim().length > 0 ? 1 : 0)
             + (from.trim().length > 0 || to.trim().length > 0 ? 1 : 0)
             + (result !== "any" ? 1 : 0)
    }

    property int appliedSearchExtraFilterCount: 0
    readonly property int appliedCatalogueExtraFilterCount:
        extraFilterCount(appliedCatalogueEvent, appliedCatalogueDateFrom,
                         appliedCatalogueDateTo, appliedCatalogueResult)

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: extraFiltersDialog
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        title: forResults ? qsTr("Filter pattern results") : qsTr("Filter games")
        width: Math.min(560, parent.width - 40)
        standardButtons: Dialog.Ok | Dialog.Cancel
        property bool forResults: false
        readonly property var resultValues: ["any", "black-win", "white-win", "jigo", "void"]

        function openFor(results) {
            forResults = results
            eventDraft.text = results ? root.searchFilterEvent : root.catalogueEvent
            fromDraft.text = results ? root.searchFilterDateFrom : root.catalogueDateFrom
            toDraft.text = results ? root.searchFilterDateTo : root.catalogueDateTo
            resultDraft.currentIndex = resultValues.indexOf(
                results ? root.searchFilterResult : root.catalogueResult)
            open()
        }

        onAccepted: {
            if (forResults) {
                root.searchFilterEvent = eventDraft.text
                root.searchFilterDateFrom = fromDraft.text
                root.searchFilterDateTo = toDraft.text
                root.searchFilterResult = resultValues[resultDraft.currentIndex]
                root.filterSearchResults()
            } else {
                root.catalogueEvent = eventDraft.text
                root.catalogueDateFrom = fromDraft.text
                root.catalogueDateTo = toDraft.text
                root.catalogueResult = resultValues[resultDraft.currentIndex]
                root.applyCatalogueSearch()
            }
        }

        contentItem: GridLayout {
            columns: 2
            columnSpacing: Kirigami.Units.smallSpacing
            rowSpacing: Kirigami.Units.smallSpacing
            Label { text: qsTr("Event") }
            TextField {
                id: eventDraft
                Layout.fillWidth: true
                placeholderText: qsTr("Tournament or event contains…")
            }
            Label { text: qsTr("From") }
            TextField {
                id: fromDraft
                Layout.fillWidth: true
                placeholderText: qsTr("YYYY-MM-DD")
            }
            Label { text: qsTr("To") }
            TextField {
                id: toDraft
                Layout.fillWidth: true
                placeholderText: qsTr("YYYY-MM-DD")
            }
            Label { text: qsTr("Result") }
            ComboBox {
                id: resultDraft
                Layout.fillWidth: true
                model: [qsTr("Any"), qsTr("Black win"), qsTr("White win"), qsTr("Jigo"), qsTr("Void")]
            }
        }
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: catalogueSortDialog
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        title: qsTr("Sort games")
        width: Math.min(560, parent.width - 40)
        standardButtons: Dialog.Close
        contentItem: GridLayout {
                    id: advancedSortRow
                    columns: 3

                    Layout.fillWidth: true
                    columnSpacing: Kirigami.Units.smallSpacing
                    rowSpacing: Kirigami.Units.smallSpacing

                    Label {
                        text: qsTr("Order")
                    }

                    ComboBox {
                        Layout.preferredWidth:
                            Kirigami.Units.gridUnit * 6

                        model: [
                            qsTr("None"),
                            qsTr("Date"),
                            qsTr("Black"),
                            qsTr("White")
                        ]

                        currentIndex:
                            root.sortColumn === "date"
                            ? 1
                            : root.sortColumn === "black"
                              ? 2
                              : root.sortColumn === "white"
                                ? 3
                                : 0

                        onActivated: function(index) {
                            root.setCatalogueSortColumn(
                                0,
                                index === 1
                                ? "date"
                                : index === 2
                                  ? "black"
                                  : index === 3
                                    ? "white"
                                    : "none")
                        }
                    }

                    ComboBox {
                        Layout.preferredWidth:
                            Kirigami.Units.gridUnit * 7
                        enabled: root.sortColumn !== "none"
                        model:
                            root.catalogueSortDirectionLabels(
                                root.sortColumn)
                        currentIndex:
                            root.sortColumn === "none"
                            ? 0
                            : root.sortAscending ? 0 : 1

                        onActivated: function(index) {
                            root.setCatalogueSortDirection(
                                0, index === 0)
                        }
                    }

                    Label {
                        text: qsTr("then")
                        enabled: root.sortColumn !== "none"
                    }

                    ComboBox {
                        Layout.preferredWidth:
                            Kirigami.Units.gridUnit * 6
                        enabled: root.sortColumn !== "none"

                        model: [
                            qsTr("None"),
                            qsTr("Date"),
                            qsTr("Black"),
                            qsTr("White")
                        ]

                        currentIndex:
                            root.sortThenColumn === "date"
                            ? 1
                            : root.sortThenColumn === "black"
                              ? 2
                              : root.sortThenColumn === "white"
                                ? 3
                                : 0

                        onActivated: function(index) {
                            root.setCatalogueSortColumn(
                                1,
                                index === 1
                                ? "date"
                                : index === 2
                                  ? "black"
                                  : index === 3
                                    ? "white"
                                    : "none")
                        }
                    }

                    ComboBox {
                        Layout.preferredWidth:
                            Kirigami.Units.gridUnit * 7
                        enabled: root.sortThenColumn !== "none"
                        model:
                            root.catalogueSortDirectionLabels(
                                root.sortThenColumn)
                        currentIndex:
                            root.sortThenColumn === "none"
                            ? 0
                            : root.sortThenAscending ? 0 : 1

                        onActivated: function(index) {
                            root.setCatalogueSortDirection(
                                1, index === 0)
                        }
                    }

                    Label {
                        text: qsTr("then")
                        enabled: root.sortThenColumn !== "none"
                    }

                    ComboBox {
                        Layout.preferredWidth:
                            Kirigami.Units.gridUnit * 6
                        enabled: root.sortThenColumn !== "none"

                        model: [
                            qsTr("None"),
                            qsTr("Date"),
                            qsTr("Black"),
                            qsTr("White")
                        ]

                        currentIndex:
                            root.sortThirdColumn === "date"
                            ? 1
                            : root.sortThirdColumn === "black"
                              ? 2
                              : root.sortThirdColumn === "white"
                                ? 3
                                : 0

                        onActivated: function(index) {
                            root.setCatalogueSortColumn(
                                2,
                                index === 1
                                ? "date"
                                : index === 2
                                  ? "black"
                                  : index === 3
                                    ? "white"
                                    : "none")
                        }
                    }

                    ComboBox {
                        Layout.preferredWidth:
                            Kirigami.Units.gridUnit * 7
                        enabled: root.sortThirdColumn !== "none"
                        model:
                            root.catalogueSortDirectionLabels(
                                root.sortThirdColumn)
                        currentIndex:
                            root.sortThirdColumn === "none"
                            ? 0
                            : root.sortThirdAscending ? 0 : 1

                        onActivated: function(index) {
                            root.setCatalogueSortDirection(
                                2, index === 0)
                        }
                    }

                }
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: resultSortDialog
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        title: qsTr("Sort pattern results")
        width: Math.min(480, parent.width - 40)
        standardButtons: Dialog.Ok | Dialog.Cancel
        readonly property var columns: ["black", "white", "date", "matches"]
        onAboutToShow: {
            resultSortField.currentIndex = Math.max(0, columns.indexOf(root.searchSortColumn))
            resultSortDirection.currentIndex = root.searchSortAscending ? 0 : 1
        }
        onAccepted: {
            const column = columns[resultSortField.currentIndex]
            const ascending = resultSortDirection.currentIndex === 0
            if (root.searchModel.sortResults(column, ascending)) {
                root.searchSortColumn = column
                root.searchSortAscending = ascending
                root.selectedSearchRow = -1
                root.pendingSearchGame = null
            } else {
                console.warn(root.searchModel.error_message)
            }
        }
        contentItem: GridLayout {
            columns: 2
            Label { text: qsTr("Order") }
            ComboBox {
                id: resultSortField
                Layout.fillWidth: true
                model: [qsTr("Black"), qsTr("White"), qsTr("Date"), qsTr("Matches")]
            }
            Label { text: qsTr("Direction") }
            ComboBox {
                id: resultSortDirection
                Layout.fillWidth: true
                model: resultSortField.currentIndex === 2
                       ? [qsTr("Oldest first"), qsTr("Newest first")]
                       : resultSortField.currentIndex === 3
                         ? [qsTr("Fewest first"), qsTr("Most first")]
                         : [qsTr("A → Z"), qsTr("Z → A")]
            }
        }
    }

   contentItem: ColumnLayout {
    id: catalogueContent
    anchors.fill: parent
    spacing: 0
    Label { visible: root.libraryNavigation && mainTabs.currentIndex !== 2; text: qsTr("Library"); font.bold: true; font.pixelSize: 20; padding: 12 }
    RowLayout {
        visible: root.libraryNavigation && mainTabs.currentIndex !== 2
        Layout.fillWidth: true
        Button { text: qsTr("Professional games"); checkable: true; checked: mainTabs.currentIndex === 0; onClicked: root.libraryTabRequested(0) }
        Button { text: qsTr("My games"); checkable: true; checked: mainTabs.currentIndex === 1; onClicked: root.libraryTabRequested(1) }
    }
    Label {
        visible: root.showingMyGames && root.myGamesProjectLoaded && text.length > 0
        Layout.fillWidth: true
        text: myGamesGameModel.error_message
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
    }
    Flow {
        visible: root.libraryNavigation && mainTabs.currentIndex === 1
        Layout.fillWidth: true
        spacing: 8
        Button {
            text: qsTr("Add games ▾")
            enabled: root.importEnabled && !root.catalogueLoading
            onClicked: addGamesMenu.open()
            Menu {
                id: addGamesMenu
                y: parent.height
                MenuItem { text: qsTr("From files…"); onTriggered: root.addMyGamesRequested() }
                MenuItem { text: qsTr("From OGS…"); onTriggered: root.addOgsGamesRequested() }
            }
        }
        Button {
            text: qsTr("Report card")
            visible: mainTabs.currentIndex === 1
            enabled: root.myGamesProjectLoaded && !root.catalogueLoading
            onClicked: root.personalReportRequested()
        }
        Button {
            text: qsTr("Options ▾")
            enabled: root.myGamesProjectLoaded && !root.catalogueLoading
            onClicked: myGamesOptions.open()
            Menu {
                id: myGamesOptions
                y: parent.height
                MenuItem { text: qsTr("Manage names…"); onTriggered: root.manageMyNamesRequested() }
            }
        }
    }
    Label {
        visible: root.libraryNavigation && mainTabs.currentIndex !== 2
        Layout.fillWidth: true
        padding: 8
        wrapMode: Text.Wrap
        text: qsTr("Professional games: %1 · My games: %2")
            .arg(root.databaseProjectLoaded ? Number(root.databaseGameCount).toLocaleString(Qt.locale(), "f", 0) : "—")
            .arg(root.myGamesProjectLoaded ? Number(root.personalGameCount).toLocaleString(Qt.locale(), "f", 0) : "—")
    }
    Label { visible: root.libraryNavigation && mainTabs.currentIndex === 2; text: qsTr("Matching games"); font.bold: true; padding: 12 }


    /*
     * The application owns the permanently visible browser tabs.
     * Keep this existing TabBar as the state/controller for the
     * catalogue and search-result bodies, but do not duplicate it.
     */
    RowLayout {
        visible: false
        Layout.fillWidth: true
        spacing: 0

        TabBar {
            id: mainTabs

            onCurrentIndexChanged: {
                if (currentIndex === 0)
                    root.selectCatalogue(false)
                else if (currentIndex === 1)
                    root.selectCatalogue(true)
            }

            TabButton {
                text: qsTr("Professional games")
            }

            TabButton {
                text: qsTr("My games")
            }

            TabButton {
                text: qsTr("Pattern results")
            }
        }

        Item {
            Layout.fillWidth: true
        }

    }





        Frame {
            Layout.fillWidth: true
            visible: mainTabs.currentIndex !== 2
            enabled: !root.catalogueLoading
            padding: Kirigami.Units.smallSpacing
            contentItem: ColumnLayout {
                spacing: Kirigami.Units.smallSpacing
                GridLayout {
                    id: cataloguePrimaryGrid
                    Layout.fillWidth: true
                    columns: wide ? 5 : 3
                    readonly property bool wide: width >= Kirigami.Units.gridUnit * 34
                    columnSpacing: Kirigami.Units.smallSpacing
                    rowSpacing: Kirigami.Units.smallSpacing
                    Label { text: qsTr("Player"); Layout.row: 0; Layout.column: 0 }
                    TextField {
                        id: cataloguePlayerField
                        Layout.row: 0
                        Layout.column: 1
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        placeholderText: root.showingMyGames ? qsTr("Player name or part of name") : qsTr("Exact player name")
                        text: root.cataloguePlayer
                        onTextChanged: root.cataloguePlayer = text
                        onAccepted: root.applyCatalogueSearch()
                    }
                    ComboBox {
                        id: catalogueColourBox
                        Layout.row: 0
                        Layout.column: 2
                        model: [qsTr("Either colour"), qsTr("Black"), qsTr("White")]
                        currentIndex: root.catalogueColour === "black" ? 1 : root.catalogueColour === "white" ? 2 : 0
                        onActivated: function(index) {
                            root.catalogueColour = index === 1 ? "black" : index === 2 ? "white" : "either"
                        }
                    }
                    Label {
                        text: qsTr("Versus")
                        Layout.row: cataloguePrimaryGrid.wide ? 0 : 1
                        Layout.column: cataloguePrimaryGrid.wide ? 3 : 0
                    }
                    TextField {
                        id: catalogueVersusField
                        Layout.row: cataloguePrimaryGrid.wide ? 0 : 1
                        Layout.column: cataloguePrimaryGrid.wide ? 4 : 1
                        Layout.columnSpan: cataloguePrimaryGrid.wide ? 1 : 2
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        placeholderText: root.showingMyGames ? qsTr("Opponent name or part of name") : qsTr("Exact opponent name or blank")
                        text: root.catalogueVersus
                        onTextChanged: root.catalogueVersus = text
                        onAccepted: root.applyCatalogueSearch()
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing
                    ComboBox {
                        visible: root.showingMyGames
                        id: personalResultBox
                        Accessible.name: qsTr("Result")
                        model: [qsTr("All results"), qsTr("My wins"), qsTr("My losses"),
                                qsTr("Draws"), qsTr("Unknown or unfinished")]
                        implicitContentWidthPolicy: ComboBox.WidestText
                        currentIndex: root.personalResultIndex
                        onActivated: function(index) {
                            root.personalResultIndex = index
                            root.applyCatalogueSearch()
                        }
                    }
                    Button { text: qsTr("Search"); onClicked: root.applyCatalogueSearch() }
                    Button {
                        text: qsTr("Show all games")
                        onClicked: root.showAllGames()
                    }
                    Button {
                        text: root.appliedCatalogueExtraFilterCount > 0
                              ? qsTr("Filters (%1)…").arg(root.appliedCatalogueExtraFilterCount) : qsTr("Filters…")
                        onClicked: extraFiltersDialog.openFor(false)
                    }
                    Button {
                        text: qsTr("Sort…")
                        onClicked: catalogueSortDialog.open()
                        ToolTip.visible: hovered
                        ToolTip.text: qsTr("Sort by several fields in sequence")
                    }
                    Label {
                        visible: root.showingMyGames && root.myGamesProjectLoaded
                        text: root.gameCountText(myGamesGameModel.matching_count)
                    }
                }
                Label {
                    Layout.fillWidth: true
                    visible: root.catalogueSearchSummary.length > 0
                    text: root.catalogueSearchSummary
                    wrapMode: Text.WordWrap
                }
                Label {
                    Layout.fillWidth: true
                    visible: root.catalogueVersus.trim().length > 0 && root.cataloguePlayer.trim().length === 0
                    text: qsTr("Enter a Player as well as Versus to search a match-up.")
                    color: Kirigami.Theme.neutralTextColor
                    wrapMode: Text.WordWrap
                }
            }
        }

        Frame {
            Layout.fillWidth: true
            visible: mainTabs.currentIndex === 2
            enabled: root.searchHasRun && !root.searchInProgress
            padding: Kirigami.Units.smallSpacing
            contentItem: ColumnLayout {
                spacing: Kirigami.Units.smallSpacing
                GridLayout {
                    id: resultPrimaryGrid
                    Layout.fillWidth: true
                    columns: wide ? 5 : 3
                    readonly property bool wide: width >= Kirigami.Units.gridUnit * 34
                    columnSpacing: Kirigami.Units.smallSpacing
                    rowSpacing: Kirigami.Units.smallSpacing
                    Label { text: qsTr("Player"); Layout.row: 0; Layout.column: 0 }
                    TextField {
                        id: searchFilterPlayerField
                        Layout.row: 0
                        Layout.column: 1
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        placeholderText: qsTr("Exact player name")
                        text: root.searchFilterPlayer
                        onTextChanged: root.searchFilterPlayer = text
                        onAccepted: root.filterSearchResults()
                    }
                    ComboBox {
                        id: searchFilterColourBox
                        Layout.row: 0
                        Layout.column: 2
                        model: [qsTr("Either colour"), qsTr("Black"), qsTr("White")]
                        currentIndex: root.searchFilterColour === "black" ? 1 : root.searchFilterColour === "white" ? 2 : 0
                        onActivated: function(index) {
                            root.searchFilterColour = index === 1 ? "black" : index === 2 ? "white" : "either"
                        }
                    }
                    Label {
                        text: qsTr("Versus")
                        Layout.row: resultPrimaryGrid.wide ? 0 : 1
                        Layout.column: resultPrimaryGrid.wide ? 3 : 0
                    }
                    TextField {
                        id: searchFilterVersusField
                        Layout.row: resultPrimaryGrid.wide ? 0 : 1
                        Layout.column: resultPrimaryGrid.wide ? 4 : 1
                        Layout.columnSpan: resultPrimaryGrid.wide ? 1 : 2
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        placeholderText: qsTr("Exact opponent name or blank")
                        text: root.searchFilterVersus
                        onTextChanged: root.searchFilterVersus = text
                        onAccepted: root.filterSearchResults()
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing
                    Button { text: qsTr("Filter"); onClicked: root.filterSearchResults() }
                    Button {
                        text: qsTr("Clear")
                        onClicked: {
                            root.clearSearchResultFilters()
                        }
                    }
                    Button {
                        text: root.appliedSearchExtraFilterCount > 0
                              ? qsTr("Filters (%1)…").arg(root.appliedSearchExtraFilterCount) : qsTr("Filters…")
                        onClicked: extraFiltersDialog.openFor(true)
                    }
                    Button {
                        text: qsTr("Sort…")
                        onClicked: resultSortDialog.open()
                        ToolTip.visible: hovered
                        ToolTip.text: qsTr("Sort the matching games")
                    }
                }
                Label {
                    Layout.fillWidth: true
                    visible: root.searchFilterVersus.trim().length > 0 && root.searchFilterPlayer.trim().length === 0
                    text: qsTr("Enter a Player as well as Versus to search a match-up.")
                    color: Kirigami.Theme.neutralTextColor
                    wrapMode: Text.WordWrap
                }
            }
        }

        Flow {
            Layout.fillWidth: true
            visible: mainTabs.currentIndex === 1 && root.importedGameIds.length > 0
            spacing: Kirigami.Units.smallSpacing

            Button {
                text: qsTr("Clear import highlights")
                visible: root.importedGameIds.length > 0
                onClicked: root.importedGameIds = []
                ToolTip.visible: hovered
                ToolTip.text: qsTr("Clear the recent-import markers; keep all games and the current selection")
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: headerRow.implicitHeight
            clip: true
            visible: mainTabs.currentIndex !== 2
            color: Kirigami.Theme.alternateBackgroundColor

          RowLayout {
    id: headerRow

    x: root.libraryNavigation ? -gameView.contentX : 0
    width: root.libraryNavigation ? Math.max(parent.width, root.catalogueTableWidth) : parent.width
    height: parent.height
    spacing: 0

    Label {
        id: blackHeader

        text: root.sortHeaderText(
                  root.whiteColumnFirst ? "white" : "black",
                  root.whiteColumnFirst
                      ? qsTr("White")
                      : qsTr("Black"))

        Layout.preferredWidth: root.playerColumnWidth
        Layout.maximumWidth: root.playerColumnWidth
        padding: Kirigami.Units.smallSpacing
        font.bold: true

        color: blackSortArea.containsMouse
               ? Kirigami.Theme.highlightColor
               : Kirigami.Theme.textColor

        MouseArea {
            id: blackSortArea

            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor

            onClicked: root.sortBy(
                           root.whiteColumnFirst ? "white" : "black",
                           true)
        }
    }

    ToolButton {
        text: qsTr("⇄")
        Layout.preferredWidth: 32
        Layout.maximumWidth: 32

        ToolTip.visible: hovered
        ToolTip.text: qsTr("Swap Black and White columns")

        onClicked:
            root.whiteColumnFirst = !root.whiteColumnFirst
    }

    Label {
        id: whiteHeader

        text: root.sortHeaderText(
                  root.whiteColumnFirst ? "black" : "white",
                  root.whiteColumnFirst
                      ? qsTr("Black")
                      : qsTr("White"))

        Layout.preferredWidth: root.playerColumnWidth
        Layout.maximumWidth: root.playerColumnWidth
        padding: Kirigami.Units.smallSpacing
        font.bold: true

        color: whiteSortArea.containsMouse
               ? Kirigami.Theme.highlightColor
               : Kirigami.Theme.textColor

        MouseArea {
            id: whiteSortArea

            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor

            onClicked: root.sortBy(
                           root.whiteColumnFirst ? "black" : "white",
                           true)
        }
    }

    Label {
        id: dateHeader

        text: root.sortHeaderText(
                  "date",
                  qsTr("Date"))

        Layout.preferredWidth: root.dateColumnWidth
        Layout.maximumWidth: root.dateColumnWidth
        padding: Kirigami.Units.smallSpacing
        font.bold: true

        color: dateSortArea.containsMouse
               ? Kirigami.Theme.highlightColor
               : Kirigami.Theme.textColor

        MouseArea {
            id: dateSortArea

            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor

            onClicked: root.sortBy("date", false)
        }
    }

    Label {
        text: qsTr("Actions")
        visible: root.libraryNavigation && root.showingMyGames
        Layout.preferredWidth: root.analysisColumnWidth
        Layout.maximumWidth: root.analysisColumnWidth
        padding: Kirigami.Units.smallSpacing
        font.bold: true
    }

    Label {
        text: qsTr("Result")
        Layout.preferredWidth: root.resultColumnWidth
        Layout.maximumWidth: root.resultColumnWidth
        padding: Kirigami.Units.smallSpacing
        font.bold: true
    }

    Label {
        text: qsTr("Komi")

        Layout.preferredWidth: root.komiColumnWidth
        Layout.maximumWidth: root.komiColumnWidth
        padding: Kirigami.Units.smallSpacing
        horizontalAlignment: Text.AlignHCenter
        font.bold: true
    }

    Label {
        text: qsTr("Event")
        Layout.preferredWidth: root.eventColumnWidth
        Layout.maximumWidth: root.eventColumnWidth
        padding: Kirigami.Units.smallSpacing
        font.bold: true
    }
}



        }

        Kirigami.Separator {
            Layout.fillWidth: true
            visible: mainTabs.currentIndex !== 2
        }

        // Reuse the same table and search model in the study workspace.
        ColumnLayout {
            id: searchResultsTable
            enabled: !root.searchSequenceInProgress
            parent: root.searchResultsHost !== null ? root.searchResultsHost : catalogueContent
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0
            visible: root.searchResultsHost !== null || mainTabs.currentIndex === 2
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: searchHeaderRow.implicitHeight
                clip: true
                visible: root.searchResultsHost !== null || mainTabs.currentIndex === 2
                color: Kirigami.Theme.alternateBackgroundColor

                RowLayout {
                    id: searchHeaderRow

                    x: root.libraryNavigation ? -searchView.contentX : 0
                    width: root.libraryNavigation ? searchView.contentWidth : parent.width
                    height: parent.height
                    spacing: 0

                    Label {
                        id: searchFirstPlayerHeader

                        text: root.searchSortHeaderText(
                                  root.whiteColumnFirst
                                  ? "white"
                                  : "black",
                                  root.whiteColumnFirst
                                  ? qsTr("White")
                                  : qsTr("Black"))

                        Layout.preferredWidth: root.playerColumnWidth
                        Layout.maximumWidth: root.playerColumnWidth
                        padding: Kirigami.Units.smallSpacing
                        font.bold: true

                        color: searchFirstPlayerSortArea.containsMouse
                               ? Kirigami.Theme.highlightColor
                               : Kirigami.Theme.textColor

                        MouseArea {
                            id: searchFirstPlayerSortArea

                            anchors.fill: parent
                            hoverEnabled: true
                            enabled:
                                root.searchHasRun
                                && !searchModel.search_in_progress
                            cursorShape: Qt.PointingHandCursor

                            onClicked: root.sortSearchResults(
                                           root.whiteColumnFirst
                                           ? "white"
                                           : "black",
                                           true)
                        }
                    }

                    ToolButton {
                        text: qsTr("⇄")
                        Layout.preferredWidth: 32
                        Layout.maximumWidth: 32

                        ToolTip.visible: hovered
                        ToolTip.text: qsTr("Swap Black and White columns")

                        onClicked:
                            root.whiteColumnFirst = !root.whiteColumnFirst
                    }

                    Label {
                        id: searchSecondPlayerHeader

                        text: root.searchSortHeaderText(
                                  root.whiteColumnFirst
                                  ? "black"
                                  : "white",
                                  root.whiteColumnFirst
                                  ? qsTr("Black")
                                  : qsTr("White"))

                        Layout.preferredWidth: root.playerColumnWidth
                        Layout.maximumWidth: root.playerColumnWidth
                        padding: Kirigami.Units.smallSpacing
                        font.bold: true

                        color: searchSecondPlayerSortArea.containsMouse
                               ? Kirigami.Theme.highlightColor
                               : Kirigami.Theme.textColor

                        MouseArea {
                            id: searchSecondPlayerSortArea

                            anchors.fill: parent
                            hoverEnabled: true
                            enabled:
                                root.searchHasRun
                                && !searchModel.search_in_progress
                            cursorShape: Qt.PointingHandCursor

                            onClicked: root.sortSearchResults(
                                           root.whiteColumnFirst
                                           ? "black"
                                           : "white",
                                           true)
                        }
                    }

                    Label {
                        id: searchDateHeader

                        text: root.searchSortHeaderText(
                                  "date",
                                  qsTr("Date"))

                        Layout.preferredWidth: root.dateColumnWidth
                        Layout.maximumWidth: root.dateColumnWidth
                        padding: Kirigami.Units.smallSpacing
                        font.bold: true

                        color: searchDateSortArea.containsMouse
                               ? Kirigami.Theme.highlightColor
                               : Kirigami.Theme.textColor

                        MouseArea {
                            id: searchDateSortArea

                            anchors.fill: parent
                            hoverEnabled: true
                            enabled:
                                root.searchHasRun
                                && !searchModel.search_in_progress
                            cursorShape: Qt.PointingHandCursor

                            onClicked:
                                root.sortSearchResults("date", false)
                        }
                    }

                    Label {
                        text: qsTr("Result")
                        Layout.preferredWidth: root.resultColumnWidth
                        Layout.maximumWidth: root.resultColumnWidth
                        padding: Kirigami.Units.smallSpacing
                        font.bold: true
                    }

                    Label {
                        id: searchMatchesHeader

                        text: root.searchSortHeaderText(
                                  "matches",
                                  qsTr("Matches"))

                        Layout.preferredWidth: 80
                        padding: Kirigami.Units.smallSpacing
                        horizontalAlignment: Text.AlignHCenter
                        font.bold: true

                        color: searchMatchesSortArea.containsMouse
                               ? Kirigami.Theme.highlightColor
                               : Kirigami.Theme.textColor

                        MouseArea {
                            id: searchMatchesSortArea

                            anchors.fill: parent
                            hoverEnabled: true
                            enabled:
                                root.searchHasRun
                                && !searchModel.search_in_progress
                            cursorShape: Qt.PointingHandCursor

                            onClicked:
                                root.sortSearchResults("matches", false)
                        }
                    }

                    Label {
                        text: qsTr("Event")
                        Layout.preferredWidth: root.eventColumnWidth
                        Layout.maximumWidth: root.eventColumnWidth
                        padding: Kirigami.Units.smallSpacing
                        font.bold: true
                    }
                }
            }

            Kirigami.Separator {
                Layout.fillWidth: true
                visible: root.searchResultsHost !== null || mainTabs.currentIndex === 2
            }

            ListView {
                id: searchView
                contentWidth: root.libraryNavigation ? Math.max(width, root.catalogueTableWidth + 60) : width
                flickableDirection: root.libraryNavigation ? Flickable.AutoFlickDirection : Flickable.VerticalFlick
                ScrollBar.horizontal: ScrollBar { policy: root.libraryNavigation && searchView.contentWidth > searchView.width ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }

                Layout.fillWidth: true
                Layout.fillHeight: true

                visible: root.searchResultsHost !== null || mainTabs.currentIndex === 2

                clip: true
                model: searchModel
                currentIndex: root.selectedSearchRow

                ScrollBar.vertical: ScrollBar {
                    id: searchVerticalScrollBar
                }

                delegate: ItemDelegate {
                    id: searchRowDelegate

                    required property int index
                    required property var gameId
                    required property string blackPlayer
                    required property string whitePlayer
                    required property string playedDate
                    required property string result
                    required property string event
                    required property string komi
                    required property int matchCount
                    required property int firstMatchMove
                    required property int firstMatchLeft
                    required property int firstMatchBottom

                    width: root.libraryNavigation ? searchView.contentWidth : searchView.width
                    height: Math.max(Math.round(Kirigami.Units.gridUnit * 1.75), implicitHeight)
                    rightPadding: searchVerticalScrollBar.width + 4
                    clip: true

                    highlighted: root.selectedSearchRow === index
                    enabled: !searchModel.occurrence_load_in_progress

                    background: Rectangle {
                        anchors {
                            left: parent.left
                            right: parent.right
                            verticalCenter: parent.verticalCenter
                            leftMargin: 4
                            rightMargin: searchVerticalScrollBar.width + 4
                        }

                        height: parent.height - 4
                        radius: 4

                        color: searchRowDelegate.highlighted
                            ? searchRowDelegate.palette.highlight
                            : searchRowDelegate.hovered
                                ? searchRowDelegate.palette.alternateBase
                                : "transparent"
                    }

                    onClicked: {
                        root.selectedSearchRow = index

                        root.pendingSearchGame = {
                            gameId: gameId,
                            black: blackPlayer,
                            white: whitePlayer,
                            gameDate: playedDate,
                            result: result,
                            eventName: event,
                            komi: searchRowDelegate.komi,
                            matchMove: firstMatchMove,
                            matchLeft: firstMatchLeft,
                            matchBottom: firstMatchBottom,
                            matchOccurrences: [],
                            matchWidth: root.searchPatternWidth,
                            matchHeight: root.searchPatternHeight,
                            fromSearchResults: true
                        }

                        if (!searchModel.loadOccurrences(index)) {
                            root.pendingSearchGame = null
                            console.warn(
                                "Could not start loading match occurrences")
                        }
                    }

                    contentItem: RowLayout {
                        spacing: 0

                        Label {
                            text: root.whiteColumnFirst
                                  ? searchRowDelegate.whitePlayer
                                  : searchRowDelegate.blackPlayer
                            Layout.preferredWidth: root.playerColumnWidth
                            Layout.maximumWidth: root.playerColumnWidth
                            elide: Text.ElideRight
                            leftPadding: Kirigami.Units.smallSpacing
                        }

                        Item {
                            Layout.preferredWidth: 32
                        }

                        Label {
                            text: root.whiteColumnFirst
                                  ? searchRowDelegate.blackPlayer
                                  : searchRowDelegate.whitePlayer
                            Layout.preferredWidth: root.playerColumnWidth
                            Layout.maximumWidth: root.playerColumnWidth
                            elide: Text.ElideRight
                            leftPadding: Kirigami.Units.smallSpacing
                        }

                        Label {
                            text: searchRowDelegate.playedDate
                            Layout.preferredWidth: root.dateColumnWidth
                            Layout.maximumWidth: root.dateColumnWidth
                            elide: Text.ElideRight
                            clip: true
                            leftPadding: Kirigami.Units.smallSpacing
                        }

                        Label {
                            text: searchRowDelegate.result
                            Layout.preferredWidth: root.resultColumnWidth
                            Layout.maximumWidth: root.resultColumnWidth
                            elide: Text.ElideRight
                            clip: true
                            leftPadding: Kirigami.Units.smallSpacing
                        }

                        Label {
                            text: searchRowDelegate.matchCount
                            Layout.preferredWidth: 80
                            horizontalAlignment: Text.AlignHCenter
                        }

                        Label {
                            text: searchRowDelegate.event
                            Layout.preferredWidth: root.eventColumnWidth
                            Layout.maximumWidth: root.eventColumnWidth
                            Layout.minimumWidth: 0
                            elide: Text.ElideRight
                            clip: true
                            leftPadding: Kirigami.Units.smallSpacing
                            rightPadding: Kirigami.Units.smallSpacing

                            HoverHandler {
                                id: searchEventHover
                            }

                            ToolTip.visible:
                                searchEventHover.hovered
                                && searchRowDelegate.event.length > 0
                            ToolTip.text: searchRowDelegate.event
                        }
                    }
                }

                ColumnLayout {
                    anchors.centerIn: parent
                    spacing: Kirigami.Units.largeSpacing
                    visible:
                        searchView.count === 0

                    Kirigami.PlaceholderMessage {
                        Layout.alignment: Qt.AlignHCenter

                        text: {
                            if (root.searchInProgress) {
                                if (searchModel.cancel_requested)
                                    return qsTr("Cancelling…")

                                if (searchModel.total_games > 0
                                        && searchModel.games_examined
                                        >= searchModel.total_games) {
                                    return qsTr("Preparing results…")
                                }

                                return qsTr("Searching…")
                            }

                            if (searchModel.search_cancelled)
                                return qsTr("Search cancelled")

                            if (searchModel.error_message.length > 0)
                                return qsTr("Search failed")

                            if (!root.searchHasRun)
                                return qsTr("No search has been run")

                            return qsTr("No matching games")
                        }

                        explanation: {
                            if (root.searchInProgress) {
                                if (searchModel.total_games <= 0)
                                    return qsTr(
                                        "Preparing the project database")

                                if (searchModel.games_examined
                                        >= searchModel.total_games) {
                                    return qsTr(
                                        "The game scan is complete\n"
                                        + "Preparing %1 matching games "
                                        + "for display")
                                        .arg(
                                            searchModel.matching_games)
                                }

                                const matchingText =
                                    searchModel.matching_games === 1
                                    ? qsTr("1 matching game")
                                    : qsTr("%1 matching games")
                                        .arg(searchModel.matching_games)

                                const occurrenceText =
                                    searchModel.matches_found === 1
                                    ? qsTr("1 occurrence")
                                    : qsTr("%1 occurrences")
                                        .arg(searchModel.matches_found)

                                return qsTr(
                                    "%1 of %2 games searched\n"
                                    + "%3 · %4 found so far")
                                    .arg(searchModel.games_examined)
                                    .arg(searchModel.total_games)
                                    .arg(matchingText)
                                    .arg(occurrenceText)
                            }

                            if (searchModel.search_cancelled) {
                                return qsTr(
                                    "Cancelled after %1 of %2 games\n"
                                    + "Partial results were discarded")
                                    .arg(searchModel.games_examined)
                                    .arg(searchModel.total_games)
                            }

                            return searchModel.error_message
                        }
                    }

                    Button {
                        Layout.alignment: Qt.AlignHCenter
                        visible: root.searchInProgress && !root.searchSequenceInProgress

                        text: searchModel.cancel_requested
                            ? qsTr("Cancelling…")
                            : qsTr("Cancel")

                        enabled: !searchModel.cancel_requested

                        onClicked: searchModel.cancelSearch()
                    }
                }
            }

        }

        ListView {
            id: gameView
            contentWidth: root.libraryNavigation ? Math.max(width, root.catalogueTableWidth) : width
            flickableDirection: root.libraryNavigation ? Flickable.AutoFlickDirection : Flickable.VerticalFlick
            ScrollBar.horizontal: ScrollBar { policy: root.libraryNavigation && gameView.contentWidth > gameView.width ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }

            Layout.fillWidth: true
            Layout.fillHeight: true

            visible: mainTabs.currentIndex !== 2

            clip: true
            model: gameModel
            currentIndex: root.selectedRow

            onAtYEndChanged: {
                if (atYEnd
                        && root.gameModel.has_more
                        && !root.gameModel.loading_more) {
                    root.gameModel.loadMore()
                }
            }

            ScrollBar.vertical: ScrollBar {
                id: verticalScrollBar
            }

            delegate: ItemDelegate {
                id: rowDelegate

                required property string winner
                readonly property bool personal: root.showingMyGames

                function escaped(value) {
                    return value.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
                }

                function playerText(white) {
                    const name = white ? whitePlayer : blackPlayer
                    const rank = white ? whiteRank : blackRank
                    const suffix = rank ? " · " + rank : ""
                    if (!personal)
                        return name + suffix
                    const won = winner === (white ? "white" : "black")
                    return (won ? "<b>" + escaped(name) + "</b>" : escaped(name)) + escaped(suffix)
                }

                required property int index
                required property var gameId
                required property var gameSourceId
                required property bool pairedSources
                required property string removalKey
                required property string blackRank
                required property string whiteRank
                required property string blackPlayer
                required property string whitePlayer
                required property string playedDate
                required property string result
                required property string event
                required property string komi

                width: root.libraryNavigation ? gameView.contentWidth : gameView.width
                // Match Saved studies' 38px rows. Grow only when the actual
                // text or native controls need more room, not with gridUnit.
                topPadding: 0
                bottomPadding: 0
                height: Math.max(38, Math.ceil(contentItem.implicitHeight))
                rightPadding: verticalScrollBar.width + 4
                clip: true

                readonly property bool recentlyImported: personal && root.importedGameIds.indexOf(gameId) >= 0
                property var menuGame: null
                highlighted: root.selectedRow === index

                background: Rectangle {
                    anchors {
                        left: parent.left
                        right: parent.right
                        verticalCenter: parent.verticalCenter
                        leftMargin: 4
                        rightMargin: verticalScrollBar.width + 4
                    }

                    height: parent.height

                    radius: 0

                    // Selection stays solid; recent imports use a quiet tint and outline.
                    border.width: rowDelegate.recentlyImported && !rowDelegate.highlighted ? 1 : 0
                    border.color: rowDelegate.palette.highlight
                    color: rowDelegate.highlighted
                        ? rowDelegate.palette.highlight
                        : rowDelegate.recentlyImported
                            ? Qt.rgba(rowDelegate.palette.highlight.r,
                                      rowDelegate.palette.highlight.g,
                                      rowDelegate.palette.highlight.b, 0.12)
                            : rowDelegate.hovered
                                ? rowDelegate.palette.alternateBase
                                : "transparent"
                }

                function gameDetails() {
                    return {
                        gameId: gameId,
                        gameSourceId: gameSourceId,
                        pairedSources: pairedSources,
                        removalKey: removalKey,
                        black: blackPlayer,
                        blackRank: blackRank, whiteRank: whiteRank,
                        white: whitePlayer,
                        gameDate: playedDate,
                        result: result,
                        eventName: event,
                        komi: rowDelegate.komi,
                        fromSearchResults: false
                    }
                }

                onClicked: {
                    root.selectedRow = index
                    const game = gameDetails()
                    if (root.showingMyGames)
                        root.selectedMyGame = game
                    root.gameSelected(game)
                }

                // Right-click manages the row without opening or replacing Study.
                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.RightButton
                    enabled: root.libraryNavigation && root.showingMyGames
                    onClicked: rowActions.openMenu()
                }

                contentItem: RowLayout {
                    spacing: 0

                    Label {
                        textFormat: rowDelegate.personal ? Text.StyledText : Text.AutoText
                        text: rowDelegate.playerText(root.whiteColumnFirst)
                        Layout.preferredWidth: root.playerColumnWidth
                        Layout.maximumWidth: root.playerColumnWidth
                        elide: Text.ElideRight
                        leftPadding: Kirigami.Units.smallSpacing
                    }

                    Item {
                        Layout.preferredWidth: 32
                    }

                    Label {
                        textFormat: rowDelegate.personal ? Text.StyledText : Text.AutoText
                        text: rowDelegate.playerText(!root.whiteColumnFirst)
                        Layout.preferredWidth: root.playerColumnWidth
                        Layout.maximumWidth: root.playerColumnWidth
                        elide: Text.ElideRight
                        leftPadding: Kirigami.Units.smallSpacing
                    }

                    Label {
                        text: rowDelegate.playedDate
                        Layout.preferredWidth: root.dateColumnWidth
                        Layout.maximumWidth: root.dateColumnWidth
                        elide: Text.ElideRight
                        clip: true
                        leftPadding: Kirigami.Units.smallSpacing
                    }

                    GameAnalysisCell {
                        id: rowActions
                        visible: root.libraryNavigation && root.showingMyGames
                        Layout.preferredWidth: root.analysisColumnWidth - 8
                        Layout.maximumWidth: root.analysisColumnWidth - 8
                        Layout.leftMargin: 4
                        Layout.rightMargin: 4
                        active: root.analysisBusy && root.activeAnalysisGameId === rowDelegate.gameId
                        analysisBusy: root.analysisBusy
                        coverage: active && root.activeAnalysisReport.total
                            ? root.activeAnalysisReport : root.analysisStates[String(rowDelegate.gameId)] || null
                        errorText: myGamesGameModel.analysis_error
                        canRemove: root.showingMyGames && rowDelegate.gameSourceId >= 0
                        gameLabel: rowDelegate.blackPlayer + " — " + rowDelegate.whitePlayer
                        onMenuOpened: {
                            root.selectedRow = rowDelegate.index
                            // Keep the menu's target independent of any later selection.
                            rowDelegate.menuGame = rowDelegate.gameDetails()
                            root.selectedMyGame = rowDelegate.menuGame
                        }
                        onRemovalRequested: root.removeMyGameRequested(rowDelegate.menuGame)
                        onStudyRequested: {
                            root.selectedRow = rowDelegate.index
                            const game = rowDelegate.menuGame || rowDelegate.gameDetails()
                            root.selectedMyGame = game
                            root.gameSelected(game)
                        }
                        onRequested: function(action) {
                            if (action === "retry") { root.refreshAnalysisStatus(); return }
                            root.selectedRow = rowDelegate.index
                            const game = rowDelegate.gameDetails()
                            root.selectedMyGame = game
                            root.analysisRequested(game, action)
                        }
                    }

                    Label {
                        text: rowDelegate.result
                        Layout.preferredWidth: root.resultColumnWidth
                        Layout.maximumWidth: root.resultColumnWidth
                        elide: Text.ElideRight
                        clip: true
                        leftPadding: Kirigami.Units.smallSpacing
                    }

                    Label {
                        text: rowDelegate.komi
                        Layout.preferredWidth: root.komiColumnWidth
                        Layout.maximumWidth: root.komiColumnWidth
                        horizontalAlignment: Text.AlignHCenter
                    }

                   Label {
                        text: rowDelegate.event
                        Layout.preferredWidth: root.eventColumnWidth
                        Layout.maximumWidth: root.eventColumnWidth
                        Layout.minimumWidth: 0
                        elide: Text.ElideRight
                        clip: true
                        leftPadding: Kirigami.Units.smallSpacing
                        rightPadding: Kirigami.Units.smallSpacing

                        HoverHandler {
                            id: catalogueEventHover
                        }

                        ToolTip.visible:
                            catalogueEventHover.hovered
                            && rowDelegate.event.length > 0
                        ToolTip.text: rowDelegate.event
                    }
                }
            }

            Kirigami.PlaceholderMessage {
                anchors.centerIn: parent
                visible: gameView.count === 0
                helpfulAction: Kirigami.Action {
                    text: root.showingMyGames ? qsTr("Show all my games") : qsTr("Show all games")
                    enabled: root.projectLoaded && root.catalogueSearchSummary.length > 0
                    onTriggered: root.showAllGames()
                }

                text: {
                                     if (root.projectPath.length === 0) {
                        return qsTr("No project selected")
                    }

                    if (!root.projectLoaded
                            && gameModel.error_message.length > 0) {
                        return qsTr("Could not load project")
                    }

                    return qsTr("No games found")
                }

                explanation: {
                                       if (!root.projectLoaded) {
                        return gameModel.error_message
                    }

                    return ""
                }
            }
        }

    }
}
