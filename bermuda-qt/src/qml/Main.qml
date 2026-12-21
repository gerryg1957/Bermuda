import QtCore
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import org.kde.kirigami as Kirigami
import org.bermuda.app
import "FilePaths.js" as FilePaths
import "PreviousMatch.js" as PreviousMatch
import "KataGoEngine.js" as KataGoEngine

ApplicationWindow {
    id: root

    readonly property bool patternSearchBusy:
        gameList.searchInProgress || boardPane.previousMatchActive

    visible: true
    title: qsTr("Bermuda")

    // Initial size only. The user can resize or maximize normally.
       width: 1500
    height: 850

    minimumWidth: 900
    minimumHeight: 600
    function localPathFromUrl(url) {
        return FilePaths.localPathFromUrl(url, Qt.platform.os)
    }

    function managedProjectPathForDirectory(directoryName) {
        const location =
            StandardPaths.writableLocation(
                StandardPaths.GenericDataLocation)

        const basePath = localPathFromUrl(location)

        if (basePath.length === 0)
            return ""

        return basePath.replace(/\/+$/, "")
                + "/" + directoryName + "/games-database"
    }

    /*
     * New installations use the Bermuda application-data directory.
     * The former MoyoDB location remains recognised so existing managed
     * databases continue to open without an implicit filesystem move.
     */
    readonly property string managedProjectPath:
        managedProjectPathForDirectory("Bermuda")

    readonly property string legacyManagedProjectPath:
        managedProjectPathForDirectory("MoyoDB")

    function isManagedProjectPath(path) {
        return path === root.managedProjectPath
                || path === root.legacyManagedProjectPath
    }

    readonly property bool startupSmokeTest:
        Qt.application.arguments.indexOf("--smoke-test") !== -1

    property string projectPath: !startupSmokeTest && Qt.application.arguments.length > 1
        ? Qt.application.arguments[1]
        : ""

    /*
     * Startup presentation has four user-visible phases:
     *   welcome  - no professional-game database is available yet;
     *   loading  - an existing database is opening;
     *   failed   - choose another database or continue without one;
     *   ready    - show the normal Bermuda workspace.
     */
    property string startupMode: "detecting"
    property bool startupMinimumElapsed: false

    function finishStartupIfReady() {
        if (startupMode === "loading" && gameList.databaseProjectLoaded
                && startupMinimumElapsed)
            startupMode = "ready"
    }

    Timer {
        id: startupDisplayTimer
        interval: 1800
        onTriggered: {
            root.startupMinimumElapsed = true
            root.finishStartupIfReady()
        }
    }

    onProjectPathChanged: {
        Qt.callLater(root.refreshDatabaseContinuation)
        if (root.projectPath.length > 0
                && root.startupMode !== "ready")
            root.startupMode = "loading"
    }

    BermudaApp {
        id: workspaceGameController
    }

    // Collection removal must not replace a retained Study document.
    BermudaApp {
        id: collectionManagementController
    }

    // Joseki searches must not replace either retained workspace document.
    BermudaApp {
        id: josekiSearchController
    }

    // Independent controller: setup tests cannot replace the current study.
    BermudaApp { id: katagoSetupController }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: katagoSetupDialog
        title: qsTr("Set up KataGo")
        parent: Overlay.overlay
        anchors.centerIn: parent
        width: Math.min(root.width - 40, 760)
        height: Math.min(root.height - 60, 700)
        modal: true
        closePolicy: Popup.NoAutoClose

        property var environment: ({})
        property bool guided: true
        // Remote engine: a program that runs KataGo elsewhere (not guided).
        property bool remote: false
        property bool showInstallOptions: false
        property string hardwareReport: ""
        property bool showHardwareReport: false
        property int benchmarkStep: -1
        property var benchmarkRows: []
        property int testGeneration: 0
        readonly property bool savedRemote: KataGoEngine.isRemote(katagoSettings.engine)
        // Your own installation, for Guided setup, kept while a remote engine is in use.
        readonly property bool hasSavedSetup: KataGoEngine.hasLocalSetup(katagoSettings.model, environment)
        readonly property bool benchmarking: benchmarkStep >= 0
        property bool guidedTest: false
        property bool guidedSaved: false
        property bool guidedDownloaded: false
        readonly property bool selectedAppImage: !guided && !remote
            && katagoSetupController.isKataGoAppImage(katagoExecutableField.text)
        property var installPlan: ({"available": false, "description": ""})
        property string testedSelection: ""
        property string statusText: ""
        property bool testPending: false
        property double testStartedAt: 0
        property string testElapsed: ""
        readonly property bool readyToTest: remote
            ? katagoRemoteProgramField.text.trim().length > 0
              && katagoRemoteNameField.text.trim().length > 0
            : !selectedAppImage && katagoModelField.text.trim().length > 0
        readonly property bool busy: katagoSetupController.katago_analysis_in_progress
                                     || katagoSetupController.katago_installing || benchmarking

        function saveSelection() {
            // Saving one kind keeps the other's settings for switching back.
            KataGoEngine.save(katagoSettings, environment, remote, {
                executable: katagoExecutableField.text, model: katagoModelField.text,
                config: katagoConfigField.text, remoteExecutable: katagoRemoteProgramField.text,
                remoteName: katagoRemoteNameField.text })
            workspaceGameController.releaseKataGo()
            josekiSearchController.releaseKataGo()
        }
        function loadSavedSelection() {
            guidedDownloaded = false
            guidedSaved = false
            guidedTest = false
            const saved = KataGoEngine.load(katagoSettings, environment)
            katagoExecutableField.text = saved.executable
            katagoModelField.text = saved.model
            katagoConfigField.text = saved.config
            katagoRemoteProgramField.text = saved.remoteExecutable
            katagoRemoteNameField.text = saved.remoteName
        }
        // The engine choice passed with each analysis request.
        function engineSetting() { return remote ? "remote" : "local" }
        function programPath() { return remote ? katagoRemoteProgramField.text : katagoExecutableField.text }
        function refreshHardware() {
            showHardwareReport = true
            hardwareReport = katagoSetupController.kataGoHardwareReport()
            installPlan = JSON.parse(katagoSetupController.kataGoInstallPlan(katagoSpeed.currentIndex === 1))
        }
        function startBenchmark() {
            guidedTest = false
            // A speed sample does not invalidate a successful setup test.
            invalidate(true)
            if (!remote && !prepareConfig()) return
            workspaceGameController.releaseKataGo()
            josekiSearchController.releaseKataGo()
            katagoSetupController.releaseKataGo()
            benchmarkRows = []
            benchmarkStep = 0
            runBenchmarkPosition()
        }
        function runBenchmarkPosition() {
            // Separate synthetic positions, all Black to play; never edit the user's game.
            const positions = [[], [[3,3,"black"],[15,15,"white"]],
                [[3,3,"black"],[15,15,"white"],[15,3,"black"],[3,15,"white"]],
                [[3,3,"black"],[5,3,"white"],[4,5,"black"],[3,5,"white"],
                 [15,15,"black"],[15,3,"white"],[3,15,"black"],[15,5,"white"]]]
            if (!katagoSetupController.newPosition(19)) {
                stopTest(katagoSetupController.error_message)
                return
            }
            for (const stone of positions[benchmarkStep]) {
                if (!katagoSetupController.editPositionPoint(stone[0], stone[1], stone[2])) {
                    stopTest(katagoSetupController.error_message)
                    return
                }
            }
            testPending = true
            testStartedAt = Date.now()
            statusText = benchmarkStep === 0 ? qsTr("Preparing the engine (not timed in the speed results)…")
                : qsTr("Speed test: position %1 of 3, up to 100 visits…").arg(benchmarkStep)
            if (katagoSetupController.analyseCurrentPosition(benchmarkStep === 0 ? 10 : 100, "6.5",
                    programPath(), katagoModelField.text, katagoConfigField.text,
                    engineSetting(), katagoRemoteNameField.text)) {
                katagoSetupTimer.restart()
            } else stopTest(katagoSetupController.error_message)
        }
        function finishBenchmarkPosition() {
            if (!benchmarking || !testPending) return
            testPending = false
            katagoSetupTimer.stop()
            if (benchmarkStep > 0) {
                const seconds = Math.max(0.001, (Date.now() - testStartedAt) / 1000)
                const visits = katagoSetupController.katago_analysis_visits
                benchmarkRows = benchmarkRows.concat([{seconds: seconds, visits: visits}])
            }
            benchmarkStep++
            if (benchmarkStep < 4) {
                const generation = testGeneration
                Qt.callLater(function() {
                    if (katagoSetupDialog.opened && benchmarking && generation === testGeneration)
                        runBenchmarkPosition()
                })
                return
            }
            benchmarkStep = -1
            let seconds = 0
            let visits = 0
            let lines = []
            for (let i = 0; i < benchmarkRows.length; i++) {
                const row = benchmarkRows[i]
                seconds += row.seconds
                visits += row.visits
                lines.push(qsTr("Position %1: %2 root visits in %3 s (%4 visits/s)")
                    .arg(i + 1).arg(row.visits).arg(row.seconds.toFixed(2))
                    .arg((row.visits / row.seconds).toFixed(1)))
            }
            statusText = lines.join("\n") + "\n\n"
                + qsTr("Overall: %1 visits/s. Engine startup excluded; request and display overhead included.\nCompare repeated runs with the same network and configuration. This is a small speed sample, not a playing-strength rating. Settings have not changed.")
                    .arg((visits / seconds).toFixed(1))
        }
        function prepareConfig() {
            if (katagoConfigField.text.trim().length === 0 && !fromEnvironment("config")) {
                katagoConfigField.text = katagoSetupController.defaultKataGoConfig()
                if (katagoConfigField.text.length === 0) {
                    statusText = katagoSetupController.error_message
                    return false
                }
            }
            return true
        }
        function beginGuidedInstall() {
            invalidate()
            guidedSaved = false
            guidedTest = true
            guidedDownloaded = false
            katagoSetupController.installKataGo(katagoSpeed.currentIndex === 1)
        }

        function selectionKey() {
            return KataGoEngine.selectionKey(remote, programPath(), katagoModelField.text,
                                             katagoConfigField.text, katagoRemoteNameField.text)
        }
        function invalidate(keepTestedSelection) {
            testGeneration++
            if (keepTestedSelection !== true) testedSelection = ""
            statusText = ""
            testElapsed = ""
        }
        function fromEnvironment(key) {
            return Object.prototype.hasOwnProperty.call(environment, key)
        }
        // What the tested engine reported for KataGo's version query, if anything.
        function engineReport() {
            const reported = KataGoEngine.reported(katagoSetupController.katago_engine_json)
            const version = reported.version ? qsTr("KataGo %1").arg(reported.version)
                                             : qsTr("KataGo version not reported")
            if (!remote) return reported.version ? "\n" + version : ""
            return "\n" + (reported.network
                ? qsTr("%1 · network %2 (reported by the engine)").arg(version).arg(reported.network)
                : qsTr("%1 · network not reported").arg(version))
        }
        function startTest() {
            invalidate()
            if (!remote && !prepareConfig()) return
            katagoSetupController.newPosition(19)
            testPending = true
            testStartedAt = Date.now()
            statusText = remote
                ? qsTr("Testing the remote engine with a 10-visit analysis. Starting it may take a while.")
                : qsTr("Testing a 10-visit analysis. First startup may take several minutes while the engine prepares your hardware.")
            if (katagoSetupController.analyseCurrentPosition(10, "6.5",
                    programPath(), katagoModelField.text, katagoConfigField.text,
                    engineSetting(), katagoRemoteNameField.text)) {
                katagoSetupTimer.restart()
            } else {
                testPending = false
                statusText = katagoSetupController.error_message
            }
        }
        function stopTest(message) {
            testGeneration++
            benchmarkStep = -1
            testPending = false
            katagoSetupTimer.stop()
            katagoSetupController.releaseKataGo()
            testedSelection = ""
            statusText = message
        }

        onOpened: {
            guidedSaved = false
            guidedTest = false
            guidedDownloaded = false
            environment = JSON.parse(katagoSetupController.kataGoEnvironmentJson())
            // A saved remote engine opens as Remote engine, with its program and name.
            remote = savedRemote
            guided = !remote
            showInstallOptions = !hasSavedSetup
            benchmarkStep = -1
            katagoSpeed.currentIndex = 0
            refreshHardware()
            showHardwareReport = false
            loadSavedSelection()
            katagoAdvanced.checked = katagoConfigField.text.length > 0
            katagoGetHelp.checked = katagoModelField.text.length === 0
            invalidate()
        }
        onClosed: {
            testGeneration++
            benchmarkStep = -1
            katagoSetupController.cancelKataGoInstall()
            guidedTest = false
            testPending = false
            katagoSetupTimer.stop()
            katagoSetupController.releaseKataGo()
        }

        Connections {
            target: katagoSetupController
            function onKatago_install_paths_jsonChanged() {
                if (!katagoSetupDialog.opened
                        || katagoSetupController.katago_install_paths_json.length === 0)
                    return
                const paths = JSON.parse(katagoSetupController.katago_install_paths_json)
                if (paths.custom_appimage) {
                    katagoExecutableField.text = paths.executable
                    return // Keep model/config; require an explicit test and Save.
                }
                if (!katagoSetupDialog.guidedTest) return
                katagoExecutableField.text = paths.executable
                katagoModelField.text = paths.model
                katagoConfigField.text = paths.config
                katagoSetupDialog.guidedDownloaded = true
                katagoSetupDialog.startTest()
            }
            function onKatago_analysis_succeededChanged() {
                if (!katagoSetupDialog.testPending || !katagoSetupController.katago_analysis_succeeded)
                    return
                if (katagoSetupDialog.benchmarking) {
                    katagoSetupDialog.finishBenchmarkPosition()
                    return
                }
                katagoSetupTimer.stop()
                katagoSetupDialog.testPending = false
                katagoSetupDialog.testElapsed =
                    ((Date.now() - katagoSetupDialog.testStartedAt) / 1000).toFixed(1)
                katagoSetupDialog.testedSelection = katagoSetupDialog.selectionKey()
                if (katagoSetupDialog.guidedTest) {
                    katagoSetupDialog.saveSelection()
                    katagoSetupDialog.guidedSaved = true
                    katagoSetupDialog.statusText = qsTr("KataGo is installed, tested and ready to use. Your settings have been saved.")
                        + katagoSetupDialog.engineReport()
                } else {
                    katagoSetupDialog.statusText = (katagoSetupDialog.guided
                        ? qsTr("Your saved setup works: KataGo completed an analysis. Settings have not changed.")
                        : katagoSetupDialog.remote
                        ? qsTr("The remote engine works: it completed an analysis. Choose Save to use it.")
                        : qsTr("Setup works: KataGo completed an analysis. Choose Save to use these settings."))
                        + katagoSetupDialog.engineReport()
                }
            }
            function onKatago_analysis_textChanged() {
                if (katagoSetupDialog.testPending && !katagoSetupController.katago_analysis_in_progress
                        && katagoSetupController.error_message.length > 0) {
                    katagoSetupTimer.stop()
                    katagoSetupDialog.stopTest(katagoSetupController.error_message)
                }
            }
        }

        contentItem: ScrollView {
            id: katagoSetupScroll
            clip: true
            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
            contentWidth: availableWidth
            ColumnLayout {
                width: katagoSetupScroll.availableWidth
                spacing: 10
                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: qsTr("KataGo adds AI analysis to Bermuda. Database search and study work without it.")
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 8
                    RadioButton {
                        text: qsTr("Guided setup")
                        checked: katagoSetupDialog.guided
                        enabled: !katagoSetupDialog.busy
                        onClicked: {
                            katagoSetupDialog.guided = true
                            katagoSetupDialog.remote = false
                            katagoSetupDialog.guidedTest = false
                            katagoSetupDialog.guidedSaved = false
                            katagoSetupDialog.guidedDownloaded = false
                            katagoSetupDialog.invalidate()
                        }
                    }
                    RadioButton {
                        text: qsTr("Advanced: my own installation")
                        checked: !katagoSetupDialog.guided && !katagoSetupDialog.remote
                        enabled: !katagoSetupDialog.busy
                        onClicked: {
                            katagoSetupDialog.guided = false
                            katagoSetupDialog.remote = false
                            katagoSetupDialog.guidedTest = false
                            katagoSetupDialog.invalidate()
                        }
                    }
                    RadioButton {
                        text: qsTr("Remote engine")
                        checked: katagoSetupDialog.remote
                        enabled: !katagoSetupDialog.busy
                        onClicked: {
                            katagoSetupDialog.guided = false
                            katagoSetupDialog.remote = true
                            katagoSetupDialog.guidedTest = false
                            katagoSetupDialog.invalidate()
                        }
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    visible: katagoSetupDialog.guided
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        visible: katagoSetupDialog.savedRemote
                        text: (katagoSetupDialog.hasSavedSetup
                            ? qsTr("Bermuda is using the remote engine \"%1\". Your own installation is kept: test it here, or choose Advanced and Save to use it again.")
                            : qsTr("Bermuda is using the remote engine \"%1\". Installing KataGo here switches analysis back to this computer."))
                            .arg(katagoSettings.remote_name)
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: katagoSetupDialog.hasSavedSetup
                            ? qsTr("Your saved KataGo setup is available. Test it, check changed hardware, or set up a replacement below.")
                            : qsTr("Bermuda can install and configure CPU analysis for you. No file paths are needed.")
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WrapAnywhere
                        visible: katagoSetupDialog.hasSavedSetup
                        text: qsTr("Saved network: %1").arg(String(katagoSetupDialog.fromEnvironment("model")
                            ? katagoSetupDialog.environment.model : katagoSettings.model).split(/[\\/]/).pop())
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: qsTr("Use Check hardware after adding or replacing a graphics card. GPU engines and custom networks are available through Advanced; guided installation currently provides CPU analysis.")
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 8
                        Button {
                            text: qsTr("Test saved setup")
                            visible: katagoSetupDialog.hasSavedSetup
                            enabled: !katagoSetupDialog.busy
                            onClicked: {
                                katagoSetupDialog.loadSavedSelection()
                                katagoSetupDialog.guidedTest = false
                                katagoSetupDialog.startTest()
                            }
                        }
                        Button {
                            text: qsTr("Test performance")
                            visible: katagoSetupDialog.hasSavedSetup
                            enabled: !katagoSetupDialog.busy
                            onClicked: {
                                katagoSetupDialog.loadSavedSelection()
                                katagoSetupDialog.startBenchmark()
                            }
                        }
                        Button {
                            text: qsTr("Check hardware")
                            enabled: !katagoSetupDialog.busy
                            onClicked: katagoSetupDialog.refreshHardware()
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WrapAnywhere
                        visible: katagoSetupDialog.showHardwareReport
                        text: katagoSetupDialog.hardwareReport
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        visible: katagoSetupDialog.showHardwareReport
                        text: qsTr("Adding or replacing a graphics card needs a compatible GPU engine and runtime. Hardware detection alone does not establish that KataGo can use it. Automatic GPU installation and measured network recommendations are not available yet; custom GPU setups can be tested under Advanced.")
                    }
                    Button {
                        text: qsTr("Help me replace my CPU setup")
                        visible: katagoSetupDialog.hasSavedSetup && !katagoSetupDialog.showInstallOptions
                        enabled: !katagoSetupDialog.busy
                        onClicked: katagoSetupDialog.showInstallOptions = true
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    visible: katagoSetupDialog.guided && katagoSetupDialog.showInstallOptions
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: qsTr("How would you like analysis to use your computer?")
                    }
                    ComboBox {
                        id: katagoSpeed
                        Layout.fillWidth: true
                        enabled: !katagoSetupDialog.busy
                        model: [qsTr("Keep my computer responsive (recommended)"),
                                qsTr("Faster analysis — use more CPU")]
                        onActivated: {
                            katagoSetupDialog.guidedSaved = false
                            katagoSetupDialog.guidedDownloaded = false
                            katagoSetupDialog.invalidate()
                            katagoSetupDialog.installPlan = JSON.parse(katagoSetupController.kataGoInstallPlan(currentIndex === 1))
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: katagoSetupDialog.installPlan.description || ""
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: qsTr("This installs the same compact network with your chosen CPU settings. These choices control CPU use, not network strength. Your saved setup changes only after the new installation passes its test.")
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        textFormat: Text.RichText
                        text: qsTr("Downloads come from <a href='https://github.com/lightvector/KataGo/releases'>official KataGo releases</a>. No administrator access is needed.")
                        onLinkActivated: link => Qt.openUrlExternally(link)
                    }
                    Label {
                        Layout.fillWidth: true
                        visible: Object.keys(katagoSetupDialog.environment).length > 0
                        wrapMode: Text.WordWrap
                        text: qsTr("Your launch environment already selects a KataGo installation. Open Advanced to view it, or test the saved setup above.")
                    }
                    Button {
                        text: katagoSetupDialog.guidedSaved ? qsTr("Installed")
                            : katagoSetupDialog.guidedDownloaded ? qsTr("Retry analysis test") : qsTr("Install and set up")
                        enabled: !katagoSetupDialog.busy && !katagoSetupDialog.guidedSaved
                                 && katagoSetupDialog.installPlan.available === true
                                 && Object.keys(katagoSetupDialog.environment).length === 0
                        onClicked: {
                            if (katagoSetupDialog.guidedDownloaded) {
                                katagoSetupDialog.guidedTest = true
                                katagoSetupDialog.startTest()
                            } else katagoSetupDialog.beginGuidedInstall()
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        visible: katagoSetupController.katago_install_status.length > 0
                                 && !katagoSetupDialog.guidedDownloaded
                        text: katagoSetupController.katago_install_status
                        wrapMode: Text.WordWrap
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    visible: !katagoSetupDialog.guided
                Label {
                    visible: !katagoSetupDialog.remote
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: qsTr("Choose your own executable, network and analysis configuration. Bermuda will test them before saving your choices.")
                }
                Label {
                    visible: katagoSetupDialog.remote
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: qsTr("A remote engine is a program on this computer that runs KataGo somewhere else and passes Bermuda's analysis requests to it: for example, a script that runs KataGo on another machine over SSH, or katago-remote for a cloud GPU (Linux only for now). The network and its settings are chosen where KataGo runs, not here.")
                }
                CheckBox { id: katagoGetHelp; visible: !katagoSetupDialog.remote; text: qsTr("Getting KataGo for the first time") }
                Label {
                    visible: katagoGetHelp.checked && !katagoSetupDialog.remote
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    textFormat: Text.RichText
                    text: qsTr("1. Download and extract an engine from the <a href='https://github.com/lightvector/KataGo/releases'>official KataGo releases</a>.<br><br>CPU only: choose Eigen (AVX2 if your CPU supports it). NVIDIA: TensorRT or CUDA with the required runtimes. AMD/Intel graphics: OpenCL where supported; Eigen is the CPU fallback. On Mac, see the <a href='https://github.com/lightvector/KataGo#macos'>Homebrew instructions</a>.<br><br>2. Download a compatible model from <a href='https://katagotraining.org/networks/'>KataGo networks</a>. For CPU use, start with a smaller conventional 18- or 20-block network. Check the model's minimum engine version. Keep the network file compressed.<br><br>3. Browse to the files below. Bermuda can create a starting analysis configuration. Test setup before saving. See the <a href='https://github.com/lightvector/KataGo#setting-up-and-running-katago'>official setup guide</a> for driver requirements and tuning.")
                    onLinkActivated: link => Qt.openUrlExternally(link)
                }
                Label { visible: !katagoSetupDialog.remote; text: qsTr("KataGo executable") }
                RowLayout {
                    visible: !katagoSetupDialog.remote
                    Layout.fillWidth: true
                    TextField {
                        id: katagoExecutableField
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        Layout.preferredWidth: 240
                        placeholderText: qsTr("Leave blank to find katago on PATH")
                        enabled: !katagoSetupDialog.busy && !katagoSetupDialog.fromEnvironment("executable")
                        onTextChanged: katagoSetupDialog.invalidate()
                    }
                    Button {
                        text: qsTr("Browse…")
                        enabled: katagoExecutableField.enabled
                        onClicked: katagoPathPicker.choose("executable")
                    }
                }
                Label { visible: katagoSetupDialog.remote; text: qsTr("Program") }
                RowLayout {
                    visible: katagoSetupDialog.remote
                    Layout.fillWidth: true
                    TextField {
                        id: katagoRemoteProgramField
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        Layout.preferredWidth: 240
                        placeholderText: qsTr("The program that runs KataGo elsewhere")
                        enabled: !katagoSetupDialog.busy
                        onTextChanged: katagoSetupDialog.invalidate()
                    }
                    Button {
                        text: qsTr("Browse…")
                        enabled: katagoRemoteProgramField.enabled
                        onClicked: katagoPathPicker.choose("remote")
                    }
                }
                Label { visible: katagoSetupDialog.remote; text: qsTr("Name") }
                TextField {
                    id: katagoRemoteNameField
                    visible: katagoSetupDialog.remote
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    placeholderText: qsTr("For example: b18 on the desktop")
                    enabled: !katagoSetupDialog.busy
                    onTextChanged: katagoSetupDialog.invalidate()
                }
                Label {
                    visible: katagoSetupDialog.remote
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: qsTr("This name is for your convenience. To resume or deepen an analysis, Bermuda must be able to identify the engine and its settings.")
                }
                Label {
                    visible: katagoSetupDialog.selectedAppImage
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: qsTr("This executable is an AppImage. Prepare it before testing: Bermuda will copy and extract it into its own data folder, avoiding the FUSE mounting required by AppImages inside Flatpak. Preparation runs the selected program; use an AppImage you trust. Your original file, network and configuration are kept unchanged.")
                }
                Button {
                    visible: katagoSetupDialog.selectedAppImage
                    text: qsTr("Prepare AppImage…")
                    enabled: !katagoSetupDialog.busy && !katagoSetupDialog.fromEnvironment("executable")
                    onClicked: {
                        katagoSetupDialog.invalidate()
                        katagoSetupController.prepareKataGoAppImage(katagoExecutableField.text)
                    }
                }
                Label {
                    visible: !katagoSetupDialog.guided && !katagoSetupDialog.remote && katagoSetupController.katago_install_status.length > 0
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: katagoSetupController.katago_install_status
                }
                Button {
                    visible: !katagoSetupDialog.guided && katagoSetupController.katago_installing
                    text: qsTr("Cancel preparation")
                    onClicked: katagoSetupController.cancelKataGoInstall()
                }
                Label {
                    visible: !katagoSetupDialog.remote
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: qsTr("Neural-network file (including a custom network)")
                }
                RowLayout {
                    visible: !katagoSetupDialog.remote
                    Layout.fillWidth: true
                    TextField {
                        id: katagoModelField
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        Layout.preferredWidth: 240
                        placeholderText: qsTr("Choose a compatible model file")
                        enabled: !katagoSetupDialog.busy && !katagoSetupDialog.fromEnvironment("model")
                        onTextChanged: katagoSetupDialog.invalidate()
                    }
                    Button {
                        text: qsTr("Browse…")
                        enabled: katagoModelField.enabled
                        onClicked: katagoPathPicker.choose("model")
                    }
                }
                CheckBox { id: katagoAdvanced; visible: !katagoSetupDialog.remote; text: qsTr("Advanced: analysis configuration") }
                ColumnLayout {
                    visible: katagoAdvanced.checked && !katagoSetupDialog.remote
                    Layout.fillWidth: true
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: qsTr("Choose your own analysis configuration, or leave blank for Bermuda's conservative defaults. Existing files are never overwritten. Use an analysis configuration, not a GTP configuration.")
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        TextField {
                            id: katagoConfigField
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            Layout.preferredWidth: 240
                            placeholderText: qsTr("Bermuda starting configuration")
                            enabled: !katagoSetupDialog.busy && !katagoSetupDialog.fromEnvironment("config")
                            onTextChanged: katagoSetupDialog.invalidate()
                        }
                        Button {
                            text: qsTr("Browse…")
                            enabled: katagoConfigField.enabled
                            onClicked: katagoPathPicker.choose("config")
                        }
                    }
                }
                Label {
                    visible: Object.keys(katagoSetupDialog.environment).length > 0 && !katagoSetupDialog.remote
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: qsTr("Environment overrides are active for: %1. Those fields show the effective values and are read-only. Remove the corresponding BERMUDA_KATAGO_* variables from your launch environment and restart Bermuda to change them here.")
                        .arg(Object.keys(katagoSetupDialog.environment).join(", "))
                }
                }
                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.WrapAnywhere
                    text: katagoSetupDialog.statusText
                    visible: text.length > 0
                }
                Label {
                    // What the engine is saying while the test waits for it.
                    Layout.fillWidth: true
                    wrapMode: Text.WrapAnywhere
                    text: katagoSetupController.katago_engine_status
                    visible: katagoSetupDialog.testPending && text.length > 0
                }
                Label {
                    Layout.fillWidth: true
                    visible: katagoSetupDialog.testedSelection.length > 0
                             && katagoSetupDialog.testedSelection === katagoSetupDialog.selectionKey()
                    wrapMode: Text.WordWrap
                    text: qsTr("Test position: empty 19×19 board, Black to play, Japanese rules, komi 6.5.\n%1\nCompleted in %2 seconds, including engine startup.\nThis short 10-visit test checks that analysis works; it is not a strength or speed benchmark.")
                        .arg(katagoSetupController.katago_analysis_text)
                        .arg(katagoSetupDialog.testElapsed)
                }
            }
        }
        footer: Flow {
            padding: 12
            leftPadding: katagoSetupDialog.leftPadding
            rightPadding: katagoSetupDialog.rightPadding
            spacing: 8
            Button {
                text: qsTr("Test setup")
                visible: !katagoSetupDialog.guided
                enabled: !katagoSetupDialog.busy && katagoSetupDialog.readyToTest
                onClicked: katagoSetupDialog.startTest()
            }
            Button {
                text: qsTr("Test performance")
                visible: !katagoSetupDialog.guided
                enabled: !katagoSetupDialog.busy && katagoSetupDialog.readyToTest
                onClicked: katagoSetupDialog.startBenchmark()
            }
            Button {
                text: qsTr("Stop test")
                visible: katagoSetupController.katago_analysis_in_progress || katagoSetupDialog.benchmarking
                onClicked: katagoSetupDialog.stopTest(qsTr("Test cancelled. Settings have not been saved."))
            }
            Button {
                text: qsTr("Save")
                visible: !katagoSetupDialog.guided
                enabled: !katagoSetupDialog.busy && katagoSetupDialog.testedSelection.length > 0
                         && katagoSetupDialog.testedSelection === katagoSetupDialog.selectionKey()
                onClicked: {
                    katagoSetupDialog.saveSelection()
                    katagoSetupDialog.close()
                }
            }
            Button {
                text: katagoSetupDialog.guidedSaved ? qsTr("Done") : qsTr("Cancel")
                onClicked: katagoSetupDialog.close()
            }
        }
    }
    Timer {
        id: katagoSetupTimer
        interval: 300000
        onTriggered: katagoSetupDialog.stopTest(qsTr("No result after five minutes. Check the engine, network and graphics runtime. First-time hardware tuning can be slow; you can retry the test."))
    }
    FileDialog {
        id: katagoPathPicker
        property string destination: ""
        fileMode: FileDialog.OpenFile
        function choose(field) {
            destination = field
            title = field === "model" ? qsTr("Choose a KataGo network")
                  : field === "config" ? qsTr("Choose an analysis configuration")
                  : field === "remote" ? qsTr("Choose the remote engine's program")
                  : qsTr("Choose the KataGo executable")
            nameFilters = field === "model" ? [qsTr("Networks (*.gz *.bin *.txt)"), qsTr("All files (*)")]
                        : field === "config" ? [qsTr("Configurations (*.cfg)"), qsTr("All files (*)")]
                        : [qsTr("All files (*)")]
            open()
        }
        onAccepted: {
            const path = root.localPathFromUrl(selectedFile)
            if (destination === "executable") katagoExecutableField.text = path
            else if (destination === "remote") {
                katagoRemoteProgramField.text = path
                // A remote engine's name starts as its program's file name.
                if (katagoRemoteNameField.text.trim().length === 0)
                    katagoRemoteNameField.text = KataGoEngine.defaultName(path)
            }
            else if (destination === "model") katagoModelField.text = path
            else katagoConfigField.text = path
        }
    }

    property var josekiSearchUi: null
    property string josekiQueryStones: ""
    property var josekiResizeSession: null

    readonly property bool showingJosekiQuery:
        root.josekiSearchUi !== null
        && boardPane.selectedGame !== null
        && boardPane.selectedGame.fromSearchResults !== true
        && gameController.stones_json === root.josekiQueryStones

    function beginJosekiResize() {
        if (!root.showingJosekiQuery || gameList.searchInProgress)
            return
        const session = {
            project: gameList.searchHasRun
                ? gameList.currentSearchProjectPath : gameList.databaseProjectPath,
            left: boardPane.patternLeft, top: boardPane.patternTop,
            right: boardPane.patternRight, bottom: boardPane.patternBottom
        }
        if (boardPane.investigatingSearch && !boardPane.adjustSearchArea())
            return
        root.josekiResizeSession = session
    }

    function finishJosekiResize(cancelled) {
        const session = root.josekiResizeSession
        root.josekiResizeSession = null
        if (session === null)
            return
        if (cancelled) {
            boardPane.patternLeft = session.left
            boardPane.patternTop = session.top
            boardPane.patternRight = session.right
            boardPane.patternBottom = session.bottom
            goBoard.setPatternSelection(
                session.left, session.top, session.right, session.bottom)
        }
        boardPane.searchSelectedPattern(session.project)
    }
    readonly property var gameController:
        root.josekiSearchUi !== null
        ? josekiSearchController : workspaceGameController

    function localJosekiText(value, keepLinks) {
        // Retain the explanation, replacing only the obsolete destination.
        const text = String(value).replace(
            /\[([^\]\n]*)\]\((?:https?:)?\/\/(?:www\.|ps\.)?waltheri\.net(?:[/?#][^\s)]*)?\)/gi,
            function(match, label) {
                const localLabel = /\b(?:waltheri|walthieri)\b/i.test(label)
                    ? qsTr("Professional games involving this position") : label
                return keepLinks
                    ? "[" + localLabel + "](bermuda://joseki-search)"
                    : localLabel
            })
        return text.split("\n")
            .filter(function(line) {
                return !/\b(?:waltheri|walthieri)\b/i.test(line)
            })
            .join("\n")
            .replace(/\n[ \t]*\n(?:[ \t]*\n)+/g, "\n\n")
            .trim()
    }

    function adjustJosekiSearchArea() {
        if (!boardPane.adjustSearchArea())
            return false
        root.showStudy()
        studyToolsTabs.currentIndex = 1
        boardPane.investigationMode = "pattern"
        return true
    }

    function josekiSearchRectangle(stones, size) {
        if (!Array.isArray(stones) || stones.length === 0)
            return null

        let minX = size - 1
        let minY = size - 1
        let maxX = 0
        let maxY = 0
        for (const stone of stones) {
            const x = Number(stone.x)
            const y = Number(stone.y)
            if (!Number.isInteger(x) || !Number.isInteger(y)
                    || x < 0 || y < 0 || x >= size || y >= size)
                return null
            minX = Math.min(minX, x)
            minY = Math.min(minY, y)
            maxX = Math.max(maxX, x)
            maxY = Math.max(maxY, y)
        }

        // Choose the corner giving the smallest enclosing rectangle.
        // A tie does not identify a unique corner; ask for a manual area.
        if (minX + maxX === size - 1 || minY + maxY === size - 1)
            return null
        const onLeft = minX + maxX < size - 1
        const onTop = minY + maxY < size - 1
        return {
            left: onLeft ? 0 : Math.max(0, minX - 2),
            right: onLeft ? Math.min(size - 1, maxX + 2) : size - 1,
            top: onTop ? 0 : Math.max(0, minY - 2),
            bottom: onTop ? Math.min(size - 1, maxY + 2) : size - 1
        }
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: josekiSearchNotice
        title: qsTr("Joseki search")
        modal: true
        standardButtons: Dialog.Ok
        anchors.centerIn: parent
        width: Math.min(root.width - 40, 480)
        property string message: ""
        contentItem: Label {
            text: josekiSearchNotice.message
            wrapMode: Text.WordWrap
        }
    }

    function beginJosekiPatternSearch(analysisOnly) {
        if (!root.studyWorkspaceActive
                || root.playingGame
                || gameList.searchInProgress
                || josekiModel.loading
                || josekiModel.node_id.length === 0
                || josekiModel.study_sgf_path.length === 0) {
            return false
        }

        if (root.josekiSearchUi !== null)
            return false

        if (!analysisOnly && gameList.databaseProjectPath.length === 0) {
            josekiSearchNotice.message = qsTr(
                "Open a professional-game database before searching this Joseki.")
            josekiSearchNotice.open()
            return false
        }

        // Load into the separate controller before changing any visible state.
        if (!josekiSearchController.loadJosekiStudy(
                josekiModel.study_sgf_path,
                josekiModel.node_id,
                josekiModel.move_count)) {
            josekiSearchNotice.message = josekiSearchController.error_message
            josekiSearchNotice.open()
            return false
        }

        let rectangle = null
        try {
            rectangle = root.josekiSearchRectangle(
                JSON.parse(josekiSearchController.stones_json),
                josekiSearchController.board_size)
        } catch (error) {
            console.warn("Could not determine Joseki search area:", error)
        }

        root.josekiQueryStones = josekiSearchController.stones_json
        const previousUi = root.captureWorkspaceUi()
        previousUi.browserExpanded = root.browserExpanded
        previousUi.studyToolsTabIndex = studyToolsTabs.currentIndex
        previousUi.annotationTool = boardPane.annotationTool
        previousUi.sgfEditTool = boardPane.sgfEditTool
        previousUi.patternResultsWorkspaceIsStudy =
            root.patternResultsWorkspaceIsStudy
        root.josekiSearchUi = previousUi
        root.studyPaneMode = "document"
        root.browserExpanded = false
        gameList.clearSearchResults()
        boardPane.clearMatchNavigation()
        boardPane.resetPatternSelection()
        boardPane.editingPosition = false
        boardPane.searchSourceGame = null
        boardPane.searchSourceEditingPosition = false
        boardPane.searchSourceViewTransform = null
        boardPane.previousSearchProjectPath = ""
        boardPane.selectedGame = {
            gameId: -1,
            black: qsTr("OGS Joseki Explorer"),
            white: qsTr("Position %1").arg(josekiModel.node_id),
            blackRank: "", whiteRank: "", gameDate: "", result: "",
            eventName: qsTr("Joseki pattern search"),
            komi: "", handicap: "", fromSearchResults: false
        }
        boardPane.applyLoadedPosition()
        goBoard.setViewTransform(previousUi.viewTransform)
        studyToolsTabs.currentIndex = 1
        boardPane.annotationTool = ""
        boardPane.sgfEditTool = ""
        boardPane.investigationMode = analysisOnly ? "katago" : "pattern"
        boardPane.selectingPattern = false
        goBoard.hoverValid = false

        if (analysisOnly) return true

        if (rectangle === null) {
            boardPane.selectingPattern = true
            josekiSearchNotice.message = qsTr(
                "This position does not identify a unique occupied corner. "
                + "Select a search area manually, then choose Search Database.")
            josekiSearchNotice.open()
            return true
        }

        boardPane.patternLeft = rectangle.left
        boardPane.patternTop = rectangle.top
        boardPane.patternRight = rectangle.right
        boardPane.patternBottom = rectangle.bottom
        goBoard.setPatternSelection(
            rectangle.left, rectangle.top, rectangle.right, rectangle.bottom)

        return boardPane.searchSelectedPattern(gameList.databaseProjectPath)
    }

    function endJosekiPatternSearch() {
        if (root.josekiSearchUi === null)
            return true
        if (gameList.searchInProgress)
            return false

        const previousUi = root.josekiSearchUi
        root.josekiSearchUi = null
        root.josekiResizeSession = null
        root.josekiQueryStones = ""
        root.studyPaneMode = "joseki"
        gameList.clearSearchResults()
        root.applyWorkspaceUi(previousUi)
        // The shared result list now belongs to the new search, so discard
        // its navigation state when returning to the retained document.
        boardPane.clearMatchNavigation()
        boardPane.resetPatternSelection()
        boardPane.searchSourceGame = null
        boardPane.searchSourceEditingPosition = false
        boardPane.searchSourceViewTransform = null
        boardPane.previousSearchProjectPath = ""
        boardPane.investigationMode = ""
        root.browserExpanded = previousUi.browserExpanded
        root.patternResultsWorkspaceIsStudy =
            previousUi.patternResultsWorkspaceIsStudy
        studyToolsTabs.currentIndex = previousUi.studyToolsTabIndex
        boardPane.annotationTool = previousUi.annotationTool
        boardPane.sgfEditTool = previousUi.sgfEditTool
        boardPane.applyJosekiPosition()
        return true
    }

    function openJosekiDescriptionLink(link) {
        if (String(link) === "bermuda://joseki-search") {
            root.beginJosekiPatternSearch()
            return
        }
        // Only exact Waltheri hosts enter the local search flow.
        const match = /^(?:https?:)?\/\/([^/?#]+)(?:[/?#]|$)/i.exec(String(link))
        const host = match === null ? "" : match[1].toLowerCase()
        if (host === "waltheri.net"
                || host === "www.waltheri.net"
                || host === "ps.waltheri.net") {
            root.beginJosekiPatternSearch()
            return
        }
        Qt.openUrlExternally(link)
    }

    readonly property string personalProjectPath:
        gameController.personalProjectPath()

    function clearProjectSelection() {
        if (!root.endJosekiPatternSearch())
            return false

        gameList.clearSearchResults()
        boardPane.clearMatchNavigation()
        boardPane.resetPatternSelection()

        boardPane.editingPosition = false
        root.playingGame = false
        boardPane.selectedGame = null

        goBoard.stones = []
        goBoard.lastMoveX = -1
        goBoard.lastMoveY = -1
        goBoard.lastMoveNumber = 0
    }

    function rememberDatabase(path) {
        if (!path || path.length === 0)
            return
        let paths = []
        try { paths = JSON.parse(uiSettings.knownDatabasePathsJson) } catch (error) {}
        if (!Array.isArray(paths)) paths = []
        paths = paths.filter(function(p) { return typeof p === "string" && p !== path })
        paths.unshift(path)
        uiSettings.knownDatabasePathsJson = JSON.stringify(paths.slice(0, 30))
    }

    function openDatabasePath(path) {
        if (!gameController.projectExists(path)) {
            databaseChooser.open()
            databaseChooser.formError = qsTr("This database is no longer available: %1").arg(path)
            return false
        }
        if (root.clearProjectSelection() === false)
            return false
        if (root.startupMode === "failed")
            root.startupMode = "loading"
        if (root.projectPath === path)
            gameList.reloadDatabaseProject()
        else
            root.projectPath = path
        root.showBrowserTab(0)
        return true
    }

    function defaultDatabasePath() {
        if (root.managedProjectPath.length > 0
                && gameController.projectExists(root.managedProjectPath))
            return root.managedProjectPath
        if (root.legacyManagedProjectPath.length > 0
                && gameController.projectExists(root.legacyManagedProjectPath))
            return root.legacyManagedProjectPath
        return ""
    }

    function startupDatabasePath() {
        const available = defaultDatabasePath()
        if (available) return available

        // Let the catalogue report the actual error for a damaged or
        // previously opened default. Never auto-open a recent alternative.
        let known = []
        try { known = JSON.parse(uiSettings.knownDatabasePathsJson) } catch (error) {}
        for (const path of [managedProjectPath, legacyManagedProjectPath]) {
            if (path && (gameController.projectPathPresent(path)
                         || (Array.isArray(known) && known.includes(path))))
                return path
        }
        return ""
    }

    function comparableDatabasePath(path) {
        let value = path.replace(/\\/g, "/").replace(/^\/\/\?\//, "").replace(/\/+$/, "")
        return Qt.platform.os === "windows" ? value.toLowerCase() : value
    }

    NavigationHome {
        id: navigationHome
        visible: root.navigationHomeVisible && root.startupMode === "ready"
        x: mainSplitView.x + boardPane.x
        y: mainSplitView.y + boardPane.y
        width: boardPane.width
        height: boardPane.height
        z: 900
        studies: studyLibraryDialog.entries
        canContinue: root.studyWorkspaceAvailable || boardPane.selectedGame !== null
        currentTitle: root.navigationCurrentGame
            ? [root.navigationCurrentGame.black, root.navigationCurrentGame.white].filter(function(v) { return v && v.length }).join(" — ")
            : root.studyPaneMode === "joseki" ? qsTr("Joseki exploration") : qsTr("Current work")
        onOpenFile: openSgfDialog.open()
        onNewPosition: newPatternAction.trigger()
        onExploreJoseki: { root.showStudy(); root.showStudyPaneMode("joseki") }
        onContinueWork: root.showStudy()
        onOpenStudy: function(index) { studyLibraryDialog.selectedIndex = index; studyLibraryDialog.openSelected() }
        onOpenCollection: function(index) { root.showBrowserTab(index); gameList.forceActiveFocus() }
        onDeleteStudy: function(index) {
            studyLibraryDialog.pendingDeleteEntry = studyLibraryDialog.entries[index]
            studyLibraryDeleteDialog.open()
        }
        onRefreshStudies: studyLibraryDialog.refreshEntries()
    }

    property bool reviewFromMoveMap: false
    MoveMapDialog {
        id: moveMapDialog
        parent: Overlay.overlay
        projectPath: root.personalProjectPath
        onInvestigate: function(entry) {
            if (gameController.whole_game_busy || gameController.katago_analysis_in_progress) {
                navigationError = qsTr("Finish or pause the current analysis before investigating another game.")
                return
            }
            if (root.openPersonalReportGame(entry)) {
                root.reviewFromMoveMap = true
                root.reviewFromPersonalReport = false
                close()
            } else navigationError = personalReport.openError
        }
    }
    property bool reviewFromHorrors: false
    HorrorsDialog {
        id: horrorsDialog
        onClosed: if (personalReport.report.minimum_loss !== undefined && personalReport.report.minimum_loss !== threshold)
                      personalReport.refresh()
        parent: Overlay.overlay
        projectPath: root.personalProjectPath
        onInvestigate: function(entry) {
            if (gameController.whole_game_busy || gameController.katago_analysis_in_progress) {
                horrorsDialog.navigationError = qsTr("Finish or pause the current analysis before investigating another game.")
                return
            }
            if (root.openPersonalReportGame(entry)) {
                root.reviewFromHorrors = true
                root.reviewFromPersonalReport = false
                close()
            } else {
                horrorsDialog.navigationError = personalReport.openError
            }
        }
    }
    property bool personalReportActive: false
    property bool reviewFromPersonalReport: false
    property int lastReportGameId: -1
    property int lastReportMove: 0
    property string lastReportProject: ""
    function openPersonalReport(importedIds, fromImport) {
        personalReport.importedIds = importedIds || []
        personalReport.batchSelectionIds = importedIds || []
        personalReport.postImportChoices = fromImport === true
        root.wholeGameReviewActive = false
        root.personalReportActive = true
        personalReport.refresh()
    }
    function openPersonalReportGame(entry, keepOverview) {
        if (gameController.whole_game_busy || gameController.katago_analysis_in_progress) {
            personalReport.openError = qsTr("Stop the current analysis before opening another game.")
            return false
        }
        if (!root.prepareStudyReplacement()) return false
        if (!gameController.loadGame(root.personalProjectPath, entry.game_id)) {
            personalReport.openError = gameController.error_message
            root.cancelStudyReplacement()
            root.personalReportActive = true
            return false
        }
        boardPane.clearMatchNavigation()
        boardPane.resetPatternSelection()
        boardPane.editingPosition = false
        root.playingGame = false
        boardPane.selectedGame = {gameId: entry.game_id, black: gameController.black_player,
            white: gameController.white_player, reportTitle: entry.title || "", reportDate: entry.date || "",
            myColour: entry.colour || "", recordedResult: entry.result || "", fromMyGames: true, fromSearchResults: false}
        boardPane.applyLoadedPosition()
        root.finishStudyReplacement()
        if (entry.run_id && !gameController.openSavedAnalysisRun(entry.run_id)) {
            personalReport.openError = gameController.error_message
            root.personalReportActive = true
            return false
        }
        root.personalReportActive = false
        root.openWholeGameReview(true)
        root.reviewFromPersonalReport = true
        root.lastReportGameId = entry.game_id
        root.lastReportProject = root.personalProjectPath
        if (entry.move) wholeGameReview.showReportDecision(entry.move)
        root.lastReportMove = gameController.move_number
        if (keepOverview) {
            root.wholeGameReviewActive = false
            root.personalReportActive = true
        }
        return true
    }

    PersonalReportPanel {
        id: personalReport
        minimumLoss: horrorsDialog.threshold
        visible: root.personalReportActive
        x: mainSplitView.x; y: mainSplitView.y
        width: mainSplitView.width; height: mainSplitView.height
        z: 1001
        projectPath: root.personalProjectPath
        executable: KataGoEngine.program(katagoSettings.engine, katagoSettings.executable,
                                         katagoSettings.remote_executable)
        network: katagoSettings.model
        configuration: katagoSettings.config
        engine: katagoSettings.engine
        remoteName: katagoSettings.remote_name
        visitBudget: uiSettings.standardVisits || uiSettings.katagoVisitBudget
        standardRules: uiSettings.standardRules
        hasReference: uiSettings.standardReference.length > 0
        strictReports: uiSettings.strictReports
        onChangeStrict: function(value) {
            uiSettings.strictReports = value
            root.applyStandardAnalysis()
            personalReport.refresh()
        }
        standardKomi: uiSettings.standardKomi
        onSaveStandard: function(visits, rules, komi) {
            uiSettings.standardVisits = visits
            uiSettings.standardRules = rules
            uiSettings.standardKomi = komi
            root.applyStandardAnalysis()
            personalReport.refresh()
        }
        reviewTitle: root.reviewFromPersonalReport && !root.navigationHomeVisible
            && wholeGameReview.controller === gameController && wholeGameReview.matchesLoaded
            ? wholeGameReview.gameTitle + (boardPane.selectedGame && boardPane.selectedGame.myColour
                ? qsTr(" · You: %1").arg(boardPane.selectedGame.myColour) : "") : ""
        reviewMove: gameController.move_number
        onContinueReview: {
            wholeGameReview.returnToGamePosition()
            root.personalReportActive = false
            root.wholeGameReviewActive = true
        }
        onOpenHorrors: function(ids) { horrorsDialog.showCollection(ids) }
        onOpenMoveMap: moveMapDialog.open()
        onCloseReport: { root.personalReportActive = false; root.showBrowserTab(1) }
        onBatchRequested: function(resume) {
            if (root.playingGame || katagoSetupDialog.busy
                    || workspaceGameController.whole_game_busy || workspaceGameController.katago_analysis_in_progress
                    || josekiSearchController.whole_game_busy || josekiSearchController.katago_analysis_in_progress) {
                personalReport.openError = qsTr("Finish or pause the current game or analysis before starting a batch.")
                return
            }
            workspaceGameController.releaseKataGo()
            josekiSearchController.releaseKataGo()
            katagoSetupController.releaseKataGo()
            personalReport.openError = ""
            personalReport.startBatch(resume)
        }
        onManageNames: playerIdentityDialog.openForProject(root.personalProjectPath, true)
        onOpenDecision: function(entry) { root.openPersonalReportGame(entry) }
        onOpenGame: function(entry) { root.openPersonalReportGame(entry) }
    }

    property bool wholeGameReviewActive: false
    readonly property bool gameWorkspace: wholeGameReviewActive ||
        (studyWorkspaceActive && !browserExpanded && studyPaneMode === "document"
         && !playingGame && !boardPane.editingPosition && boardPane.selectedGame !== null)

    function reviewToStudy() {
        root.trialTool("notes")
        if (root.reviewFromMoveMap || root.reviewFromHorrors || root.reviewFromPersonalReport) {
            root.studyReturnGame = boardPane.selectedGame
            root.studyReturnOrigin = root.reviewFromMoveMap ? "map"
                : root.reviewFromHorrors ? "horrors" : "report"
            if (root.reviewFromPersonalReport) root.lastReportMove = gameController.move_number
        }
    }

    function selectTreeNode(nodeId) {
        boardPane.clearContinuationMap()
        if (root.wholeGameReviewActive) {
            wholeGameReview.returnToGamePosition()
            if (nodeId === gameController.sgf_tree_current_node) return
            if (!wholeGameReview.positionOnly && gameController.showReviewNode(nodeId)) {
                wholeGameReview.selectedTurn = gameController.move_number
                boardPane.applyLoadedPosition()
                return
            }
            root.reviewToStudy()
        }
        if (gameController.showStudyStructureNode(nodeId))
            boardPane.applyLoadedPosition()
        else
            console.warn(gameController.error_message)
    }

    readonly property Item wholeGameReviewTarget: root.browserExpanded ? gameList : studyPane
    onBrowserExpandedChanged: { wholeGameReviewActive = false; personalReportActive = false }
    onGameControllerChanged: { wholeGameReviewActive = false; personalReportActive = false }

    function openWholeGameReview(keepSavedRun) {
        root.reviewFromMoveMap = false
        root.reviewFromHorrors = false
        root.reviewFromPersonalReport = false
        wholeGameReview.positionOnly = false
        wholeGameReview.controller = gameController
        wholeGameReview.komi = gameController.komi.length ? gameController.komi : String(uiSettings.standardKomi)
        wholeGameReview.beginReview()
        // Viewing saved work does not depend on the currently selected engine.
        // Leave an active run alone; Start/resume retains strict compatibility.
        if (keepSavedRun !== true && !gameController.whole_game_busy && !gameController.katago_analysis_in_progress)
            wholeGameReview.openSavedAnalysis(true)
        root.wholeGameReviewActive = true
    }

    function openPositionReview(openSaved) {
        root.reviewFromMoveMap = false
        root.reviewFromHorrors = false
        root.reviewFromPersonalReport = false
        wholeGameReview.controller = gameController
        wholeGameReview.positionOnly = true
        wholeGameReview.komi = katagoKomiField.text
        wholeGameReview.beginReview()
        root.wholeGameReviewActive = true
        if (openSaved) wholeGameReview.openSavedAnalysis(false)
        else wholeGameReview.preparePosition(uiSettings.katagoVisitBudget, katagoKomiField.text)
    }

    ScrollView {
        id: reviewViewport
        visible: root.wholeGameReviewActive && root.wholeGameReviewTarget.visible
        enabled: visible
        x: mainSplitView.x + root.wholeGameReviewTarget.x
        y: mainSplitView.y + root.wholeGameReviewTarget.y
        width: root.wholeGameReviewTarget.width
        height: root.wholeGameReviewTarget.height
        z: 1000
        clip: true
        contentWidth: wholeGameReview.width
        contentHeight: wholeGameReview.height
        onVisibleChanged: if (visible) { contentItem.contentX = 0; contentItem.contentY = 0 }

        WholeGameReviewPanel {
            id: wholeGameReview
            visible: reviewViewport.visible
            width: reviewViewport.availableWidth - reviewViewport.ScrollBar.vertical.implicitWidth
            height: Math.max(reviewViewport.height, implicitHeight)
            onAnalysisStarted: {
                gameList.analysingGameId = !positionOnly && boardPane.selectedGame && boardPane.selectedGame.fromMyGames
                    ? boardPane.selectedGame.gameId : -1
            }
            gameIdentity: boardPane.selectedGame
            gameTitle: boardPane.selectedGame
                ? (boardPane.selectedGame.reportTitle || [boardPane.selectedGame.black, boardPane.selectedGame.white].filter(function(name) { return name && name.length }).join(" — "))
                    + (boardPane.selectedGame.reportDate ? " · " + boardPane.selectedGame.reportDate : "")
                : ""
            property string backDestination: root.reviewFromMoveMap ? qsTr("Return to Move map") : root.reviewFromHorrors ? qsTr("Return to Chamber of Horrors") : root.reviewFromPersonalReport ? qsTr("Return to report card") : root.browserExpanded ? qsTr("Return to database") : qsTr("Return to Study")
            onPreviewPosition: function(position) {
                goBoard.previewMarkup = position === null ? null : (position.markup || [])
                if (position === null) { boardPane.applyLoadedPosition(); return }
                goBoard.stones = position.stones
                goBoard.lastMoveX = position.lastX
                goBoard.lastMoveY = position.lastY
                goBoard.lastMoveNumber = 0
            }
            onSavedContinuation: {
                boardPane.applyLoadedPosition()
                root.reviewToStudy()
            }
            onLeaveReview: {
                if (root.reviewFromPersonalReport) root.lastReportMove = gameController.move_number
                root.wholeGameReviewActive = false
                if (root.reviewFromMoveMap) { root.reviewFromMoveMap = false; root.personalReportActive = true; moveMapDialog.returnToCollection() }
                else if (root.reviewFromHorrors) { root.reviewFromHorrors = false; root.personalReportActive = true; horrorsDialog.returnToCollection() }
                else if (root.reviewFromPersonalReport) root.personalReportActive = true
            }
            executable: KataGoEngine.program(katagoSettings.engine, katagoSettings.executable,
                                             katagoSettings.remote_executable)
            network: katagoSettings.model
            configuration: katagoSettings.config
            engine: katagoSettings.engine
            remoteName: katagoSettings.remote_name
            visitBudget: uiSettings.standardVisits || uiSettings.katagoVisitBudget
            standardRules: uiSettings.standardRules
            onUseReference: function(reference, visits, rules) {
                uiSettings.standardReference = reference
                uiSettings.standardVisits = visits
                uiSettings.standardRules = rules
                root.applyStandardAnalysis()
            }
            onNavigate: function(moveNumber) {
                if (controller === gameController && controller.wholeGameMatchesLoaded())
                    boardPane.showMove(moveNumber)
                else
                    navigationUnavailable()
            }
        }
    } // reviewViewport

    function refreshDatabaseContinuation() {
        databaseOperation.refreshContinuation(root.projectPath)
    }

    function continueDatabaseSetup() {
        databaseOperation.refreshContinuation(root.projectPath)
        databaseOperation.continueSetup()
        databaseProgressDialog.open()
    }

    function applyFinishedDatabaseOperation() {
        const operation = databaseOperation.operation_name
        const resultPath =
            databaseOperation.result_project_path

        if (operation === "create-database"
                && resultPath.length > 0) {
            clearProjectSelection()
            root.projectPath = resultPath
            return
        }

        if (operation === "add-games") {
            clearProjectSelection()
            gameList.reloadDatabaseProject()
        }
    }

    DatabaseOperationModel {
        id: databaseOperation

        onIn_progressChanged: {
            if (!in_progress)
                Qt.callLater(root.refreshDatabaseContinuation)
        }

        onStageChanged: {
            if (stage === "complete"
                    || stage === "cancelled") {
                root.applyFinishedDatabaseOperation()
            }
        }
    }

    JosekiModel {
        id: josekiModel
    }

    Connections {
        target: josekiModel

        function onLoadingChanged() {
            if (!josekiModel.loading
                    && root.studyPaneMode === "joseki"
                    && josekiModel.node_id.length > 0) {
                boardPane.applyJosekiPosition()
            }
        }
    }

    DatabaseImportDialog {
        id: databaseImportDialog

        operationModel: databaseOperation
        defaultParentFolder: root.managedProjectPath.substring(
                                 0, root.managedProjectPath.lastIndexOf("/"))
        currentProjectPath: root.projectPath

        onOperationStarted:
            databaseProgressDialog.open()
    }

    DatabaseProgressDialog {
        id: databaseProgressDialog
        operationModel: databaseOperation
    }

    PlayerIdentityDialog {
        id: playerIdentityDialog

        onIdentitiesChanged: {
            root.studyIdentityRevision++
            /*
             * Existing catalogue/search rows contain presentation metadata
             * captured before the identity edit. Refresh the catalogue and
             * discard stale pattern-result presentation rows.
             */
            gameList.clearSearchResults()
            if (playerIdentityDialog.personalMode) {
                gameList.reloadMyGamesProject()
                if (root.personalReportActive) personalReport.refresh()
            }
            else gameList.reloadDatabaseProject()
        }
    }

    AboutDialog {
        id: aboutDialog
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: professionalRecordsHelp
        parent: Overlay.overlay
        anchors.centerIn: parent
        title: qsTr("Professional game records")
        modal: true
        standardButtons: Dialog.Close
        width: Math.min(700, root.width - 40)
        height: Math.min(620, root.height - 40)

        contentItem: ScrollView {
            id: professionalRecordsScroll
            clip: true
            contentWidth: availableWidth

            Label {
                width: professionalRecordsScroll.availableWidth
                padding: 8
                textFormat: Text.RichText
                wrapMode: Text.WordWrap
                text: qsTr("<p>Bermuda does not include professional game records. These two sources are useful starting points for building your own collection.</p>")
                    + qsTr("<h3>Free: CWI collection</h3><p><a href=\"https://homepages.cwi.nl/~aeb/go/games/index.html\">Database of Go Games at CWI</a> offers an extensive free SGF collection, including downloadable archives and individual collections. Coverage and update dates vary between collections.</p>")
                    + qsTr("<h3>Paid: GoGoD</h3><p><a href=\"https://gogodonline.co.uk/\">GoGoD — Games of Go on Download</a> offers a collection of historical and modern professional games as downloadable SGF files. See the website for the current edition and price.</p>")
                    + qsTr("<h3>Importing your games</h3><ol><li>Download an SGF collection and extract the archive into a folder.</li><li>Close this help and choose <b>Create database…</b> on the welcome screen. From the main window, use <b>Database → Create Another Database…</b>.</li><li>Select the <b>SGF source folder</b>. Enter a <b>Source name</b> such as CWI or GoGoD and a <b>Source version</b> identifying the release, or the download date if no release is stated.</li><li>Start the import and wait for import and indexing to finish.</li></ol>")
                    + qsTr("<p>Start with the professional 19×19 games. You can add further collections as your interests develop.</p>")
                    + qsTr("<p>This help is available offline from the <b>Help</b> menu. The source links open in your web browser and require an internet connection.</p>")
                onLinkActivated: function(link) {
                    Qt.openUrlExternally(link)
                }
            }
        }
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: databaseChooser
        title: qsTr("Switch database")
        modal: true
        width: Math.min(760, root.width - 48)
        height: Math.min(560, root.height - 48)
        property string defaultPath: ""
        property var choices: []
        property string formError: ""
        onAboutToShow: {
            formError = ""
            defaultPath = root.defaultDatabasePath()
            let remembered = []
            try { remembered = JSON.parse(uiSettings.knownDatabasePathsJson) } catch (error) {}
            if (!Array.isArray(remembered)) remembered = []
            if (root.projectPath.length > 0) remembered.push(root.projectPath)
            choices = JSON.parse(databaseOperation.databaseChoices(
                root.managedProjectPath, root.legacyManagedProjectPath,
                JSON.stringify(remembered))).filter(function(choice) {
                    function comparablePath(path) {
                        return path.replace(/\\/g, "/").replace(/^\/\/\?\//, "")
                    }
                    return comparablePath(choice.path) !== comparablePath(root.personalProjectPath)
                })
        }
        contentItem: ColumnLayout {
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: qsTr("Choose a database. Bermuda lists databases in its usual locations and remembers others you open with Browse.")
            }
            Label {
                Layout.fillWidth: true
                visible: databaseChooser.formError.length > 0
                text: databaseChooser.formError
                wrapMode: Text.WrapAnywhere
            }
            ListView {
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                model: databaseChooser.choices
                ScrollBar.vertical: ScrollBar {}
                delegate: ItemDelegate {
                    required property var modelData
                    width: ListView.view.width
                    contentItem: ColumnLayout {
                        Label {
                            text: (modelData.is_default === true
                                   || (databaseChooser.defaultPath.length > 0
                                       && root.comparableDatabasePath(modelData.path)
                                          === root.comparableDatabasePath(databaseChooser.defaultPath)))
                                ? qsTr("%1 — Default").arg(modelData.name)
                                : modelData.name
                            font.bold: true
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                        }
                        Label {
                            Layout.fillWidth: true
                            text: modelData.recovery_error || (modelData.unfinished ? qsTr("Setup incomplete") : qsTr("Available"))
                            wrapMode: Text.Wrap
                        }
                        Label { text: modelData.path; Layout.fillWidth: true; elide: Text.ElideMiddle; opacity: 0.7 }
                    }
                    ToolTip.visible: hovered
                    ToolTip.text: modelData.path
                    onClicked: {
                        if (root.openDatabasePath(modelData.path))
                            databaseChooser.close()
                    }
                }
                Label {
                    anchors.centerIn: parent
                    visible: databaseChooser.choices.length === 0
                    text: qsTr("No databases found. Use Browse to locate one.")
                }
            }
            RowLayout {
                Button { text: qsTr("Browse…"); onClicked: { databaseChooser.close(); openDatabaseDialog.open() } }
                Item { Layout.fillWidth: true }
                Button { text: qsTr("Close"); onClicked: databaseChooser.close() }
            }
        }
    }

  FolderDialog {
      id: openDatabaseDialog

      title: qsTr("Open Database")

      onAccepted: {
          const folderPath =
              root.localPathFromUrl(selectedFolder)

          root.openDatabasePath(folderPath)
      }
  }

  function showStudyOpenError(message) {
      studyOpenError.message = message || qsTr("The SGF could not be opened.")
      studyOpenError.open()
  }

  Dialog {
      leftPadding: 16
      rightPadding: 16
      id: studyOpenError
      property string message: ""
      parent: Overlay.overlay
      anchors.centerIn: parent
      width: Math.min(640, parent.width - 40)
      title: qsTr("Could not open study")
      modal: true
      standardButtons: Dialog.Ok
      contentItem: Label {
          text: studyOpenError.message
          textFormat: Text.PlainText
          wrapMode: Text.Wrap
      }
  }

  function openStudySgfPath(filePath, displayName, sourceName) {
      if (!root.prepareStudyReplacement()) {
          root.showStudyOpenError(gameController.error_message)
          return false
      }

      root.playingGame = false

      if (gameController.loadSgf(filePath)) {
          root.finishStudyReplacement()
          boardPane.clearMatchNavigation()
          boardPane.resetPatternSelection()
          boardPane.editingPosition = false

          const blackPlayer = gameController.black_player
          const whitePlayer = gameController.white_player
          const hasPlayerData = blackPlayer.length > 0
                                || whitePlayer.length > 0
          const fallbackSource =
              sourceName !== undefined && sourceName.length > 0
              ? sourceName
              : qsTr("External SGF")

          boardPane.selectedGame = {
              gameId: -1,
              black: hasPlayerData
                     ? qsTr("(B) %1").arg(
                           blackPlayer.length > 0
                           ? blackPlayer
                           : qsTr("Black"))
                     : fallbackSource,
              white: hasPlayerData
                     ? qsTr("(W) %1").arg(
                           whitePlayer.length > 0
                           ? whitePlayer
                           : qsTr("White"))
                     : displayName,
              gameDate: "",
              result: "",
              eventName: "",
              komi: gameController.komi
          }

          boardPane.applyLoadedPosition()
          return true
      }

      const error = gameController.error_message
      const rolledBack = root.cancelStudyReplacement()

      if (!rolledBack) {
          boardPane.selectedGame = null
          goBoard.stones = []
          goBoard.lastMoveX = -1
          goBoard.lastMoveY = -1
          goBoard.lastMoveNumber = 0
      }

      root.showStudyOpenError(error)
      return false
  }


  function studyCurrentJosekiPosition() {
      if (josekiModel.loading
              || josekiModel.study_sgf_path.length === 0
              || josekiModel.node_id.length === 0) {
          return false
      }

      if (!root.prepareStudyReplacement()) {
          console.warn(gameController.error_message)
          return false
      }

      root.playingGame = false

      if (!gameController.loadJosekiStudy(
              josekiModel.study_sgf_path,
              josekiModel.node_id,
              josekiModel.move_count)) {
          const error = gameController.error_message
          root.cancelStudyReplacement()
          console.warn(error)
          return false
      }

      root.finishStudyReplacement()
      boardPane.clearMatchNavigation()
      boardPane.resetPatternSelection()
      boardPane.editingPosition = false

      boardPane.selectedGame = {
          gameId: -1,
          black: qsTr("OGS Joseki Explorer"),
          white: qsTr("Position %1").arg(josekiModel.node_id),
          blackRank: "",
          whiteRank: "",
          gameDate: "",
          result: "",
          eventName: qsTr("OGS Joseki Explorer"),
          komi: "",
          handicap: "",
          fromSearchResults: false
      }

      boardPane.applyLoadedPosition()
      return true
  }

    OgsImportModel {
        id: ogsImport
        onBusyChanged: {
            if (!busy && result_json)
                gameList.showImportedGames(ogsImportDialog.summary.game_ids || [])
        }
    }
    OgsImportDialog {
        id: ogsImportDialog
        model: ogsImport
        onAnalysisRequested: function(ids) { root.openPersonalReport(ids, true) }
    }
    PersonalImportModel {
        id: personalImport
        onBusyChanged: {
            if (busy) return
            const result = myGamesImportResult.importSummary
            gameList.showImportedGames(result.game_ids || [])
        }
    }
    FileDialog {
        id: addMyGamesDialog
        title: qsTr("Add games to My games")
        fileMode: FileDialog.OpenFiles
        nameFilters: [qsTr("SGF files (*.sgf)"), qsTr("All files (*)")]
        onAccepted: {
            const paths = []
            for (let i = 0; i < selectedFiles.length; ++i)
                paths.push(root.localPathFromUrl(selectedFiles[i]))
            if (!paths.length || personalImport.busy || ogsImport.busy || personalReport.batchBusy) return
            myGamesImportResult.stopRequested = false
            personalImport.importFiles(JSON.stringify(paths))
            myGamesImportResult.open()
        }
    }
    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: myGamesImportResult
        title: personalImport.busy ? qsTr("Adding games…") : qsTr("My games · Import result")
        modal: true
        closePolicy: Popup.NoAutoClose
        width: Math.min(root.width - 40, 660)
        x: Math.round((root.width - width) / 2)
        y: Math.round((root.height - height) / 2)
        property bool stopRequested: false
        readonly property var importSummary: {
            try { return JSON.parse(personalImport.result_json || "{}") }
            catch (error) { return ({}) }
        }
        contentItem: ColumnLayout {
            spacing: 12
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                text: personalImport.busy
                    ? qsTr("%1 of %2 files processed").arg(personalImport.processed).arg(personalImport.total)
                    : personalImport.error_message || qsTr("%1 games added · %2 already present · %3 issues%4")
                        .arg(myGamesImportResult.importSummary.added || 0)
                        .arg(myGamesImportResult.importSummary.existing || 0)
                        .arg((myGamesImportResult.importSummary.errors || []).length)
                        .arg(myGamesImportResult.importSummary.cancelled ? qsTr(" · Stopped early") : "")
            }
            ProgressBar { visible: personalImport.busy; Layout.fillWidth: true; from: 0; to: Math.max(1, personalImport.total); value: personalImport.processed }
            ScrollView {
                visible: !personalImport.busy && (myGamesImportResult.importSummary.errors || []).length > 0
                Layout.fillWidth: true; Layout.preferredHeight: 160
                TextArea { text: (myGamesImportResult.importSummary.errors || []).join("\n\n"); readOnly: true; wrapMode: TextEdit.Wrap; selectByMouse: true }
            }
            Label {
                visible: !personalImport.busy && (myGamesImportResult.importSummary.game_ids || []).length > 0
                Layout.fillWidth: true; wrapMode: Text.Wrap
                text: qsTr("The games are in My games and highlighted in the library. Your current study is unchanged. Analysis has not started. Analysis options checks your name mappings and any saved queue before you start.")
            }
            Label {
                visible: !personalImport.busy && myGamesImportResult.importSummary.unidentified > 0
                Layout.fillWidth: true; wrapMode: Text.Wrap
                text: qsTr("Your colour is unknown or ambiguous in %1 of these games. They are saved, but will be excluded from personal analysis until you resolve your names.").arg(myGamesImportResult.importSummary.unidentified || 0)
            }
            Flow {
                Layout.fillWidth: true; spacing: 8
                Button {
                    visible: !personalImport.busy && myGamesImportResult.importSummary.unidentified > 0
                    text: qsTr("Manage names…")
                    onClicked: { myGamesImportResult.close(); playerIdentityDialog.openForProject(root.personalProjectPath, true) }
                }
                Button {
                    visible: personalImport.busy
                    text: myGamesImportResult.stopRequested ? qsTr("Stopping…") : qsTr("Stop after this file")
                    enabled: !myGamesImportResult.stopRequested
                    onClicked: { myGamesImportResult.stopRequested = true; personalImport.stop() }
                }
                Button {
                    visible: !personalImport.busy && (myGamesImportResult.importSummary.game_ids || []).length > 0
                    text: qsTr("Analysis options…")
                    onClicked: {
                        myGamesImportResult.close()
                        root.openPersonalReport(myGamesImportResult.importSummary.game_ids, true)
                    }
                }
                Button {
                    visible: !personalImport.busy
                    text: qsTr("Done")
                    onClicked: myGamesImportResult.close()
                }
            }
        }
    }

  FileDialog {
    id: openSgfDialog

    title: qsTr("Open SGF")
    fileMode: FileDialog.OpenFile

    nameFilters: [
        qsTr("SGF files (*.sgf)"),
        qsTr("All files (*)")
    ]

    onAccepted: {
        const filePath = root.localPathFromUrl(selectedFile)
        const fileName = filePath.substring(
                           filePath.lastIndexOf("/") + 1)

        root.openStudySgfPath(
            filePath,
            fileName,
            qsTr("External SGF"))
    }
  }

  Dialog {
      leftPadding: 16
      rightPadding: 16
      id: studyLibraryDialog

      title: qsTr("Study Library")
      modal: true
      focus: true

      width: Math.min(
          root.width - Kirigami.Units.gridUnit * 4,
          Kirigami.Units.gridUnit * 48)
      height: Math.min(
          root.height - Kirigami.Units.gridUnit * 4,
          Kirigami.Units.gridUnit * 32)

      x: Math.round((root.width - width) / 2)
      y: Math.round((root.height - height) / 2)

      property var entries: []
      property int selectedIndex: -1
      property var pendingDeleteEntry: null

      function refreshEntries() {
          let parsed = []

          try {
              parsed = JSON.parse(
                  gameController.studyLibraryEntriesJson())
          } catch (error) {
              console.warn(
                  "Could not decode Study Library catalogue: "
                  + error)
          }

          entries = parsed
          selectedIndex = -1
          studyLibraryList.currentIndex = -1
      }

      function details(entry) {
          const parts = []

          if (entry.date.length > 0)
              parts.push(entry.date)

          if (entry.event.length > 0)
              parts.push(entry.event)

          if (entry.result.length > 0)
              parts.push(entry.result)

          if (entry.annotationCount === 1)
              parts.push(qsTr("1 annotation"))
          else if (entry.annotationCount > 1)
              parts.push(
                  qsTr("%1 annotations")
                      .arg(entry.annotationCount))

          if (entry.modifiedMillis > 0) {
              const saved = new Date(
                  Number(entry.modifiedMillis))

              parts.push(
                  qsTr("Saved %1")
                      .arg(Qt.formatDateTime(
                          saved,
                          "yyyy-MM-dd hh:mm")))
          }

          if (entry.origin.length > 0)
              parts.push(entry.origin)

          return parts.join(" · ")
      }

      function openSelected() {
          if (selectedIndex < 0
                  || selectedIndex >= entries.length) {
              return
          }

          const entry = entries[selectedIndex]

          if (root.openStudySgfPath(
                      entry.path,
                      entry.title,
                      qsTr("Study Library"))) {
              close()
          }
      }

      onOpened: refreshEntries()

      contentItem: ColumnLayout {
          spacing: Kirigami.Units.smallSpacing

          Label {
              Layout.fillWidth: true
              visible: studyLibraryDialog.entries.length === 0

              text: gameController.error_message.length > 0
                    ? gameController.error_message
                    : qsTr("No saved Study documents yet.")

              wrapMode: Text.WordWrap
              horizontalAlignment: Text.AlignHCenter
              verticalAlignment: Text.AlignVCenter
          }

          ListView {
              id: studyLibraryList

              Layout.fillWidth: true
              Layout.fillHeight: true

              visible: studyLibraryDialog.entries.length > 0
              clip: true
              spacing: 1
              model: studyLibraryDialog.entries
              currentIndex: -1

              onCurrentIndexChanged:
                  studyLibraryDialog.selectedIndex = currentIndex

              delegate: ItemDelegate {
                  required property int index
                  required property var modelData

                  width: ListView.view.width
                  highlighted:
                      studyLibraryList.currentIndex === index

                  onClicked:
                      studyLibraryList.currentIndex = index

                  contentItem: ColumnLayout {
                      spacing: 2

                      Label {
                          Layout.fillWidth: true
                          text: modelData.title
                          font.bold: true
                          elide: Text.ElideRight
                      }

                      Label {
                          Layout.fillWidth: true
                          text: studyLibraryDialog.details(modelData)
                          opacity: 0.72
                          elide: Text.ElideRight
                      }
                  }
              }

              ScrollBar.vertical: ScrollBar {}
          }

          RowLayout {
              Layout.fillWidth: true

              Button {
                  text: qsTr("Refresh")
                  onClicked: studyLibraryDialog.refreshEntries()
              }

              Button {
                  text: qsTr("Delete…")
                  enabled: studyLibraryDialog.selectedIndex >= 0

                  onClicked: {
                      const index =
                          studyLibraryDialog.selectedIndex

                      if (index < 0
                              || index
                                 >= studyLibraryDialog.entries.length) {
                          return
                      }

                      studyLibraryDialog.pendingDeleteEntry =
                          studyLibraryDialog.entries[index]
                      studyLibraryDeleteDialog.open()
                  }
              }

              Item {
                  Layout.fillWidth: true
              }

              Button {
                  text: qsTr("Cancel")
                  onClicked: studyLibraryDialog.close()
              }

              Button {
                  text: qsTr("Open")
                  highlighted: true
                  enabled: studyLibraryDialog.selectedIndex >= 0
                  onClicked: studyLibraryDialog.openSelected()
              }
          }
      }
  }


  Dialog {
      leftPadding: 16
      rightPadding: 16
      id: studyLibraryDeleteDialog

      title: qsTr("Delete saved study?")
      parent: Overlay.overlay
      modal: true
      focus: true
      standardButtons: Dialog.Yes | Dialog.No

      width: Math.min(
          root.width - Kirigami.Units.gridUnit * 4,
          Kirigami.Units.gridUnit * 28)

      x: Math.round((root.width - width) / 2)
      y: Math.round((root.height - height) / 2)

      onAccepted: {
          const entry = studyLibraryDialog.pendingDeleteEntry

          if (entry !== null) {
              if (gameController.deleteStudyLibraryDocument(
                          entry.path)) {
                  studyLibraryDialog.refreshEntries()
                  studyDeleteFeedback.title = qsTr("Saved study deleted")
                  studyDeleteFeedback.message = qsTr("The saved copy has been deleted. Any open work is still available as an unsaved study. Use Save study to keep it as a new saved copy.")
                  studyDeleteFeedback.open()
              } else {
                  studyDeleteFeedback.title = qsTr("Could not delete saved study")
                  studyDeleteFeedback.message = gameController.error_message
                  studyDeleteFeedback.open()
              }
          }

          studyLibraryDialog.pendingDeleteEntry = null
      }

      onRejected:
          studyLibraryDialog.pendingDeleteEntry = null

      contentItem: Label {
          width: parent !== null ? parent.width : implicitWidth
          wrapMode: Text.WordWrap
          textFormat: Text.PlainText

          text: {
              const entry =
                  studyLibraryDialog.pendingDeleteEntry

              if (entry === null)
                  return ""

              return qsTr(
                  "Delete “%1” from the Study Library?\n\n"
                  + "This deletes Bermuda's saved Study document. "
                  + "Any open board, notes and variations will remain as an unsaved study. "
                  + "Save study will create a new saved copy.\n\n"
                  + "The original SGF, My games entry and KataGo analysis are not changed.")
                  .arg(entry.title)
          }
      }
  }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: studyDeleteFeedback
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        standardButtons: Dialog.Ok
        width: Math.min(root.width - 32, 520)
        property string message: ""
        contentItem: Label {
            text: studyDeleteFeedback.message
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
    }

    function safeSgfFilenamePart(value, fallback) {
        let cleaned = value === undefined || value === null
                      ? ""
                      : value.toString().trim()

        const forbidden = [
            "<", ">", ":", "\"", "/", "\\", "|", "?", "*"
        ]

        for (let i = 0; i < forbidden.length; ++i)
            cleaned = cleaned.split(forbidden[i]).join(" ")

        while (cleaned.indexOf("  ") >= 0)
            cleaned = cleaned.split("  ").join(" ")

        cleaned = cleaned.trim()

        return cleaned.length > 0 ? cleaned : fallback
    }

    function twoDateDigits(value) {
        return value < 10 ? "0" + value : value.toString()
    }

    function playedGameSgfFilename() {
        const black =
            boardPane.selectedGame !== null
            ? safeSgfFilenamePart(
                  boardPane.selectedGame.black,
                  qsTr("Black"))
            : qsTr("Black")

        const white =
            boardPane.selectedGame !== null
            ? safeSgfFilenamePart(
                  boardPane.selectedGame.white,
                  qsTr("White"))
            : qsTr("White")

        const startedAt =
            root.localGameStartedAt !== null
            ? root.localGameStartedAt
            : new Date()

        const dateText =
            startedAt.getFullYear().toString()
            + twoDateDigits(startedAt.getMonth() + 1)
            + twoDateDigits(startedAt.getDate())

        const timeText =
            twoDateDigits(startedAt.getHours())
            + twoDateDigits(startedAt.getMinutes())
            + twoDateDigits(startedAt.getSeconds())

        return black
               + " v "
               + white
               + " "
               + dateText
               + " "
               + timeText
               + ".sgf"
    }

    function openSaveSgfDialog() {
        let folder =
            StandardPaths.writableLocation(
                StandardPaths.DownloadLocation).toString()

        /*
         * Downloads should normally exist, but Home is a harmless
         * fallback if the platform does not provide one.
         */
        if (folder.length === 0) {
            folder =
                StandardPaths.writableLocation(
                    StandardPaths.HomeLocation).toString()
        }

        if (folder.length > 0) {
            saveSgfDialog.currentFolder = folder

            let baseUrl = folder

            if (!baseUrl.endsWith("/"))
                baseUrl += "/"

            saveSgfDialog.selectedFile =
                new URL(
                    playedGameSgfFilename(),
                    baseUrl).toString()
        }

        saveSgfDialog.open()
    }

    FileDialog {
        id: saveSgfDialog

        title: qsTr("Save SGF")
        fileMode: FileDialog.SaveFile
        defaultSuffix: "sgf"

        nameFilters: [
            qsTr("SGF files (*.sgf)"),
            qsTr("All files (*)")
        ]

        onAccepted: {
            let filePath = root.localPathFromUrl(selectedFile)

            if (!filePath.toLowerCase().endsWith(".sgf"))
                filePath += ".sgf"

            if (!gameController.savePlayedGameSgf(
                        filePath)) {
                console.warn(
                    gameController.error_message)
                return
            }

            // Played-game SGF exports start in Downloads each time.
        }
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: newGameDialog

        title: qsTr("New Game")
        modal: true
        focus: true

        width: Math.min(
            root.width - Kirigami.Units.gridUnit * 4,
            Kirigami.Units.gridUnit * 24)

        x: Math.round((root.width - width) / 2)
        y: Math.round((root.height - height) / 2)

        function startGame() {
            errorLabel.text = ""

            const blackName = blackPlayerField.text.trim()
            const whiteName = whitePlayerField.text.trim()
            const komiText = komiField.text.trim()

            if (!root.prepareStudyReplacement()) {
                errorLabel.text = gameController.error_message
                return
            }

            if (!gameController.newGame(
                        19,
                        blackName,
                        whiteName,
                        komiText)) {
                const error = gameController.error_message
                root.cancelStudyReplacement()
                errorLabel.text = error
                return
            }

            boardPane.clearMatchNavigation()
            boardPane.resetPatternSelection()
            boardPane.editingPosition = false

            root.playingGame = true
            root.finishStudyReplacement()
            root.localGameSessionAvailable = true
            root.localGameStartedAt = new Date()
            root.localGameFinished = false
            root.localGameResult = ""
            root.localGameAddedToMyGames = false

            boardPane.selectedGame = {
                gameId: -1,
                black: blackName.length > 0
                       ? blackName
                       : qsTr("Black"),
                white: whiteName.length > 0
                       ? whiteName
                       : qsTr("White"),
                blackRank: "",
                whiteRank: "",
                gameDate: "",
                result: "",
                event: "",
                komi: gameController.komi,
                handicap: "",
                fromSearchResults: false
            }

            boardPane.applyLoadedPosition()
            close()
        }

        onOpened: {
            errorLabel.text = ""
            blackPlayerField.forceActiveFocus()
        }

        contentItem: ColumnLayout {
            spacing: Kirigami.Units.smallSpacing

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: Kirigami.Units.largeSpacing
                rowSpacing: Kirigami.Units.smallSpacing

                Label {
                    text: qsTr("Black:")
                }

                TextField {
                    id: blackPlayerField

                    Layout.fillWidth: true
                    placeholderText: qsTr("Black player")
                }

                Label {
                    text: qsTr("White:")
                }

                TextField {
                    id: whitePlayerField

                    Layout.fillWidth: true
                    placeholderText: qsTr("White player")
                }

                Label {
                    text: qsTr("Komi:")
                }

                TextField {
                    id: komiField

                    Layout.fillWidth: true
                    text: "6.5"
                    inputMethodHints: Qt.ImhFormattedNumbersOnly

                    onAccepted: newGameDialog.startGame()
                }

                Label {
                    text: qsTr("Board:")
                }

                Label {
                    text: qsTr("19 × 19")
                }
            }

            Label {
                id: errorLabel

                Layout.fillWidth: true

                visible: text.length > 0
                wrapMode: Text.WordWrap
            }

            Item {
                Layout.preferredHeight:
                    Kirigami.Units.smallSpacing
            }

            RowLayout {
                Layout.fillWidth: true

                Item {
                    Layout.fillWidth: true
                }

                Button {
                    text: qsTr("Cancel")
                    onClicked: newGameDialog.close()
                }

                Button {
                    text: qsTr("Start Game")
                    highlighted: true

                    onClicked: newGameDialog.startGame()
                }
            }
        }
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: finishGameDialog

        title: qsTr("Finish Game")
        modal: true
        focus: true

        width: Math.min(
            root.width - Kirigami.Units.gridUnit * 4,
            Kirigami.Units.gridUnit * 22)

        x: Math.round((root.width - width) / 2)
        y: Math.round((root.height - height) / 2)

        function finishGame() {
            finishGameErrorLabel.text = ""

            const result =
                finishGameResultField.text.trim()

            if (!gameController.finishGame(result)) {
                finishGameErrorLabel.text =
                    gameController.error_message
                return
            }

            root.localGameResult = result
            root.localGameFinished = true

            close()
        }

        onOpened: {
            finishGameErrorLabel.text = ""
            finishGameResultField.text = ""
            finishGameResultField.forceActiveFocus()
        }

        contentItem: ColumnLayout {
            spacing: Kirigami.Units.smallSpacing

            Label {
                Layout.fillWidth: true

                text: qsTr(
                    "Enter the result, for example B+3.5, W+0.5 or 0.")

                wrapMode: Text.WordWrap
            }

            TextField {
                id: finishGameResultField

                Layout.fillWidth: true
                placeholderText: qsTr("Result")

                onAccepted: finishGameDialog.finishGame()
            }

            Label {
                id: finishGameErrorLabel

                Layout.fillWidth: true
                visible: text.length > 0
                wrapMode: Text.WordWrap
            }

            RowLayout {
                Layout.fillWidth: true

                Item {
                    Layout.fillWidth: true
                }

                Button {
                    text: qsTr("Cancel")
                    onClicked: finishGameDialog.close()
                }

                Button {
                    text: qsTr("Finish Game")
                    highlighted: true
                    onClicked: finishGameDialog.finishGame()
                }
            }
        }
    }


    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: studyLabelDialog

        title: qsTr("Board label")
        modal: true
        standardButtons: Dialog.Ok | Dialog.Cancel

        onAccepted:
            boardPane.commitPendingStudyLabel(studyLabelField.text)

        onRejected:
            boardPane.cancelPendingStudyLabel()

        onOpened: {
            studyLabelField.selectAll()
            studyLabelField.forceActiveFocus()
        }

        contentItem: ColumnLayout {
            spacing: 6

            Label {
                text: qsTr("Label text:")
            }

            TextField {
                id: studyLabelField

                Layout.preferredWidth: Kirigami.Units.gridUnit * 14
                placeholderText: qsTr("Text")

                onAccepted: {
                    if (text.trim().length > 0)
                        studyLabelDialog.accept()
                }
            }
        }
    }


    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: studyCommentDialog

        title: qsTr("Edit SGF comment")
        modal: true

        property int moveNumber: -1

        function openForCurrentPosition() {
            moveNumber = gameController.move_number
            studyCommentField.text =
                gameController.selectedStudyComment()
            studyCommentError.text = ""
            open()
        }

        onOpened:
            studyCommentField.forceActiveFocus()

        contentItem: ColumnLayout {
            spacing: 8

            Label {
                Layout.preferredWidth:
                    Kirigami.Units.gridUnit * 28

                text: qsTr(
                    "This edits Bermuda's Study copy. "
                    + "The original game database or SGF "
                    + "is left untouched.")

                wrapMode: Text.WordWrap
            }

            ScrollView {
                id: studyCommentScroll

                Layout.preferredWidth:
                    Kirigami.Units.gridUnit * 28
                Layout.preferredHeight:
                    Kirigami.Units.gridUnit * 12

                clip: true
                contentWidth: availableWidth
                ScrollBar.horizontal.policy:
                    ScrollBar.AlwaysOff

                TextArea {
                    id: studyCommentField

                    width: studyCommentScroll.availableWidth
                    implicitWidth: 0

                    placeholderText: qsTr(
                        "Comment for this position")

                    wrapMode: TextEdit.WordWrap
                    selectByMouse: true
                }
            }

            Label {
                id: studyCommentError

                Layout.fillWidth: true
                visible: text.length > 0
                color: Kirigami.Theme.negativeTextColor
                wrapMode: Text.WordWrap
            }

            RowLayout {
                Layout.fillWidth: true

                Item {
                    Layout.fillWidth: true
                }

                Button {
                    text: qsTr("Cancel")
                    onClicked: studyCommentDialog.close()
                }

                Button {
                    text: qsTr("Save")
                    highlighted: true

                    onClicked: {
                        if (gameController.setStudyComment(
                                studyCommentDialog.moveNumber,
                                studyCommentField.text)) {
                            boardPane.applyLoadedPosition()
                            studyCommentDialog.close()
                        } else {
                            studyCommentError.text =
                                gameController.error_message
                        }
                    }
                }
            }
        }
    }

menuBar: MenuBar {
    enabled: !boardPane.previousMatchActive
    delegate: MenuBarItem {
        visible: menu === legacyGameMenu || menu === patternMenu ? !root.navigationTrial
                 : menu === trialPlayMenu ? root.navigationTrial : true
        width: visible ? implicitWidth : 0
    }
        visible: root.startupMode === "ready"
    Menu {
        id: legacyGameMenu
        title: qsTr("&Game")

        Action {
            id: playGameAction
            text: qsTr("&Play Game…")
            onTriggered: newGameDialog.open()
        }

        Menu {
            title: qsTr("&Open")

            Action {
                text: qsTr("&SGF File…")
                onTriggered: openSgfDialog.open()
            }

            Action {
                text: qsTr("From Study &Library…")

                onTriggered: {
                    if (root.studyWorkspaceActive
                            && !root.browserExpanded) {
                        root.showStudyPaneMode("library")
                    } else {
                        studyLibraryDialog.open()
                    }
                }
            }

            MenuSeparator {}

            Action {
                text: qsTr("From &Game Database")
                onTriggered: root.showBrowserTab(0)
            }

            Action {
                text: qsTr("From &My Games")
                onTriggered: root.showBrowserTab(1)
            }
        }

        MenuSeparator {}

        Action {
            id: returnPlayedAction
            text: root.localGameFinished
                  ? qsTr("Return to &Played Game")
                  : qsTr("Return to &Game")

            enabled: root.localGameSessionAvailable
                     && !root.playingGame

            onTriggered: root.returnToPlayedGame()
        }

        Action {
            id: closePlayedAction
            text: root.localGameFinished
                  ? qsTr("&Close Played Game…")
                  : qsTr("&Abandon Game…")

            enabled: root.localGameSessionAvailable

            onTriggered: discardPlayedGameDialog.open()
        }

        MenuSeparator {}

        Action {
            id: savePlayedAction
            text: qsTr("&Save SGF…")

            /*
             * At present this saves games created by Play Game.
             * It remains available after the game has finished.
             */
            enabled: root.playingGame

            onTriggered: root.openSaveSgfDialog()
        }
    }


    Menu {
        id: patternMenu
        title: qsTr("&Pattern")

        Action {
            id: newPatternAction
            text: qsTr("&New Pattern")

            onTriggered: {
                if (!root.prepareStudyReplacement()) {
                    console.warn(gameController.error_message)
                    return
                }

                root.playingGame = false

                if (gameController.newPosition(19)) {
                    root.finishStudyReplacement()

                    /*
                     * New Pattern is a genuinely fresh investigation.
                     * The previous manually-created position is discarded
                     * by newPosition(), and all evidence derived from its
                     * search must be discarded as well.
                     */
                    gameList.clearSearchResults()
                    boardPane.clearMatchNavigation()
                    boardPane.resetPatternSelection()

                    boardPane.previousSearchProjectPath = ""
                    boardPane.searchSourceGame = null
                    boardPane.searchSourceEditingPosition = false
                    boardPane.searchSourceViewTransform = null
                    boardPane.investigationMode = "pattern"

                    goBoard.influenceVisible = false

                    boardPane.editingPosition = true
                    boardPane.editTool = "black"

                    boardPane.selectedGame = {
                        gameId: -1,
                        black: qsTr("Manual pattern"),
                        white: "",
                        gameDate: "",
                        result: "",
                        eventName: "",
                        komi: ""
                    }

                    boardPane.applyLoadedPosition()
                } else {
                    const error = gameController.error_message
                    const rolledBack = root.cancelStudyReplacement()

                    if (!rolledBack) {
                        boardPane.editingPosition = false
                        boardPane.selectedGame = null
                        goBoard.stones = []
                        goBoard.lastMoveX = -1
                        goBoard.lastMoveY = -1
                        goBoard.lastMoveNumber = 0
                    }

                    console.warn(error)
                }
            }
        }

        MenuSeparator {}

        Action {
            id: selectAreaAction
            text: qsTr("Select Search &Area")

            enabled: !root.playingGame
                     && (boardPane.selectedGame !== null
                         || (root.studyPaneMode === "joseki"
                             && !josekiModel.loading
                             && josekiModel.study_sgf_path.length > 0))
                     && !root.patternSearchBusy
                     && !boardPane.investigatingSearch

            onTriggered: {
                root.showStudy()
                if (root.studyPaneMode === "joseki") {
                    root.beginJosekiPatternSearch()
                    return
                }

                boardPane.investigationMode = "pattern"
                boardPane.selectingPattern = true
                boardPane.clearMatchNavigation()
                gameList.clearSearchResults()
                goBoard.hoverValid = false
            }
        }

        Action {
            id: professionalMatchesAction
            text:
                gameList.searchHasRunFor(
                    gameList.databaseProjectPath)
                ? qsTr("Professional Games &Results")
                : qsTr("Find Matches in &Professional Games")

            enabled: !root.playingGame
                     && !root.patternSearchBusy
                     && gameList.databaseProjectPath.length > 0
                     && (gameList.searchHasRunFor(
                             gameList.databaseProjectPath)
                         || boardPane.investigatingSearch
                         || (goBoard.patternSelectionValid
                             && boardPane.selectedGame !== null))

            onTriggered: {
                if (gameList.searchHasRunFor(
                        gameList.databaseProjectPath)) {
                    boardPane.showSamePatternResults(
                        gameList.databaseProjectPath)
                } else if (boardPane.investigatingSearch) {
                    boardPane.searchSamePatternIn(
                        gameList.databaseProjectPath)
                } else {
                    boardPane.searchSelectedPattern(
                        gameList.databaseProjectPath)
                }
            }
        }

        Action {
            id: myMatchesAction
            text:
                gameList.searchHasRunFor(
                    gameList.myGamesProjectPath)
                ? qsTr("My Games &Results")
                : qsTr("Find Matches in &My Games")

            enabled: !root.playingGame
                     && !root.patternSearchBusy
                     && gameList.myGamesProjectPath.length > 0
                     && (gameList.searchHasRunFor(
                             gameList.myGamesProjectPath)
                         || boardPane.investigatingSearch
                         || (goBoard.patternSelectionValid
                             && boardPane.selectedGame !== null))

            onTriggered: {
                if (gameList.searchHasRunFor(
                        gameList.myGamesProjectPath)) {
                    boardPane.showSamePatternResults(
                        gameList.myGamesProjectPath)
                } else if (boardPane.investigatingSearch) {
                    boardPane.searchSamePatternIn(
                        gameList.myGamesProjectPath)
                } else {
                    boardPane.searchSelectedPattern(
                        gameList.myGamesProjectPath)
                }
            }
        }

        MenuSeparator {}

        Action {
            id: newSearchAction
            text: qsTr("New &Search")
            enabled: boardPane.investigatingSearch
            onTriggered: boardPane.beginNewSearch()
        }

        MenuSeparator {}

        Action {
            id: handicapAction
            text: qsTr("Include &handicap games")
            checkable: true
            checked: root.includeHandicapGames

            onToggled:
                root.includeHandicapGames = checked
        }
    }

    Menu {
        id: trialPlayMenu
        title: qsTr("&Play")
        MenuItem { action: playGameAction }
        MenuItem { action: returnPlayedAction }
        MenuItem { action: closePlayedAction }
        MenuSeparator {}
        MenuItem { action: savePlayedAction }
    }

    Menu {
        title: qsTr("&Database")

        Action {
            text: qsTr("Switch database…")
            enabled: !databaseOperation.in_progress
            onTriggered: databaseChooser.open()
        }

        Action {
            text: qsTr("Continue setup…")
            enabled: databaseOperation.can_continue && !databaseOperation.in_progress
            onTriggered: root.continueDatabaseSetup()
        }



        Action {
            text: qsTr("&Add Games…")

            enabled: root.projectPath.length > 0
                     && !databaseOperation.in_progress

            onTriggered: {
                if (root.isManagedProjectPath(root.projectPath)) {
                    databaseImportDialog.openManagedAdd(
                        root.projectPath)
                } else {
                    databaseImportDialog.openAdd(
                        root.projectPath)
                }
            }
        }

        Action {
            text: qsTr("Manage My Games Names…")
            enabled: root.personalProjectPath.length > 0 && gameController.projectExists(root.personalProjectPath)
                && !databaseOperation.in_progress && !gameController.whole_game_busy
            onTriggered: playerIdentityDialog.openForProject(root.personalProjectPath, true)
        }

        Action {
            text: qsTr("Manage Player &Names…")

            enabled: root.projectPath.length > 0
                     && !databaseOperation.in_progress

            onTriggered:
                playerIdentityDialog.openForProject(root.projectPath)
        }

        MenuSeparator {}

        Action {
            text: qsTr("Add Current Game to &My Games")

            enabled: (root.canAddOpenedGame && !root.openedIdentity.existing
                     && !!root.openedIdentity.side) || (root.playingGame
                     && root.localGameFinished
                     && !root.localGameAddedToMyGames)

            onTriggered: {
                if (root.playingGame) root.addCurrentPlayedGameToMyGames()
                else root.addCurrentOpenedGameToMyGames()
            }
        }

        Action {
            text: qsTr("Remove Selected Game from My &Games…")
            enabled: root.studyingMyGame
                || (root.browserExpanded && gameList.removeSelectedMyGameEnabled)

            onTriggered: {
                if (root.studyingMyGame)
                    root.requestMyGameRemoval(boardPane.selectedGame)
                else
                    gameList.removeSelectedMyGameRequested()
            }
        }

        MenuSeparator {}

        Menu {
            title: qsTr("&Maintenance")

            Action {
                text: qsTr("&Current Operation…")

                enabled: databaseOperation.in_progress
                         || databaseOperation.stage.length > 0

                onTriggered:
                    databaseProgressDialog.open()
            }

            Action {
                text: qsTr("&Cancel Current Operation")

                enabled: databaseOperation.in_progress
                         && !databaseOperation.cancel_requested

                onTriggered: {
                    databaseProgressDialog.open()
                    databaseOperation.cancelOperation()
                }
            }

            MenuSeparator {}

            Action {
                text: qsTr("&Open Another Database…")

                enabled: !databaseOperation.in_progress

                onTriggered: databaseChooser.open()
            }

            Action {
                text: qsTr("&Create Another Database…")

                enabled: !databaseOperation.in_progress

                onTriggered:
                    databaseImportDialog.openCreate()
            }

            Action {
                text: qsTr("&Update Position Index")

                enabled: root.projectPath.length > 0
                         && !databaseOperation.in_progress

                onTriggered: {
                    databaseOperation.clearStatus()

                    if (databaseOperation.updatePositionIndex(
                                root.projectPath)) {
                        databaseProgressDialog.open()
                    } else {
                        databaseProgressDialog.open()
                    }
                }
            }
        }
    }

    Menu {
        title: qsTr("&Help")
        Action {
            text: qsTr("&Professional game records…")
            onTriggered: professionalRecordsHelp.open()
        }

        Action {
            text: qsTr("Set up &KataGo…")
            onTriggered: katagoSetupDialog.open()
        }

        Action {
            text: qsTr("&About Bermuda")
            onTriggered: aboutDialog.open()
        }
    }
}

    // The unified navigation is permanent. Keep this internal routing flag
    // fixed while retaining the established workspace and action wiring.
    readonly property bool navigationTrial: true
    readonly property bool navigationHomeVisible: navigationTrial && browserExpanded && gameList.currentTabIndex !== 2
    readonly property var navigationCurrentGame: studyWorkspaceActive ? boardPane.selectedGame
        : parkedWorkspaceUi ? parkedWorkspaceUi.selectedGame : boardPane.selectedGame
    onNavigationHomeVisibleChanged: if (navigationHomeVisible) Qt.callLater(function() { studyLibraryDialog.refreshEntries() })

    function trialHome() {
        root.showBrowserTab(root.lastBrowserTabIndex)
    }
    property string studySaveMessage: ""
    Connections {
        target: root.gameController
        function onError_messageChanged() {
            const message = root.gameController.error_message
            if (message.startsWith("Study not saved:"))
                studyWriteNotice.show(message)
        }
        function onStudySyncWarning(message) { studyWriteNotice.show(message) }
    }
    Dialog {
        id: studyWriteNotice
        anchors.centerIn: parent
        modal: true
        width: Math.min(520, root.width - 32)
        leftPadding: 16
        rightPadding: 16
        title: qsTr("Study Library")
        standardButtons: Dialog.Ok
        function show(message) {
            root.studySaveMessage = ""
            studyWriteText.text = message
            open()
        }
        contentItem: Label {
            id: studyWriteText
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
    }
    function saveCurrentStudy() {
        if (!gameController.saveStudyToLibrary()) {
            studySaveMessage = gameController.error_message
            return
        }
        studyLibraryDialog.refreshEntries()
        if (!studyWriteNotice.visible)
            studySaveMessage = qsTr("Saved in Saved studies. Further edits save automatically.")
    }
    property var studyReturnGame: null
    property string studyReturnOrigin: ""
    function studyBack() {
        boardPane.sgfEditTool = ""
        boardPane.annotationTool = ""
        if (root.studyPaneMode === "document" && gameController.returnToStudyStart()) {
            boardPane.applyLoadedPosition()
            return
        }
        // Results stay available on the source itself. Restoring its old
        // snapshot again would replace edits made since returning there.
        const onMatch = boardPane.investigatingSearch && boardPane.searchSourceGame !== null
            && boardPane.selectedGame !== boardPane.searchSourceGame
            && boardPane.selectedGame && boardPane.selectedGame.fromSearchResults
        if (onMatch || root.josekiSearchUi !== null) {
            root.trialReturnToSource()
            return
        }
        if (root.studyReturnGame === boardPane.selectedGame && root.studyReturnOrigin) {
            root.personalReportActive = true
            if (root.studyReturnOrigin === "map") moveMapDialog.returnToCollection()
            if (root.studyReturnOrigin === "horrors") horrorsDialog.returnToCollection()
            root.studyReturnOrigin = ""
            return
        }
        root.trialHome()
    }
    function trialTool(mode) {
        root.wholeGameReviewActive = false
        root.showStudy()
        boardPane.annotationTool = ""
        boardPane.sgfEditTool = ""
        if (mode !== "pattern") boardPane.selectingPattern = false
        if (mode === "notes" || mode === "moves") {
            studyToolsTabs.currentIndex = 0
            boardPane.investigationMode = ""
            studyActionTabs.currentIndex = 0
            if (mode === "moves" && gameController.beginStudyVariation()) {
                studyNextColour.currentIndex = 0
                boardPane.sgfEditTool = "move"
            }
        } else if (mode === "influence") {
            studyToolsTabs.currentIndex = 2
            boardPane.investigationMode = ""
        } else {
            studyToolsTabs.currentIndex = 1
            boardPane.investigationMode = mode
        }
    }
    function trialReturnToSource() {
        if (root.josekiSearchUi !== null) {
            root.endJosekiPatternSearch()
            return
        }
        if (boardPane.investigatingSearch && boardPane.searchSourceGame !== null) {
            if (!boardPane.showSamePatternResults(gameList.currentSearchProjectPath)) return
        }
        root.trialTool("pattern")
    }

    property bool playingGame: false

    /*
     * Browser and Study are mutually exclusive workspace modes.
     *
     * Browsing may show a board preview once a game is selected.
     * Study gives the browser space to the board and Study inspector.
     */
    property bool browserExpanded: true
    property bool studyWorkspaceActive: false
    property bool patternResultsWorkspaceIsStudy: false
    property int lastBrowserTabIndex: 0

    property bool studyWorkspaceAvailable: false
    property var parkedWorkspaceUi: null
    property bool studyReplacementFromBrowser: false
    property bool replacementHadStudyWorkspace: false
    property string studyPaneMode: "document"

    function showStudyPaneMode(mode) {
        root.wholeGameReviewActive = false
        if (mode !== "document"
                && mode !== "library"
                && mode !== "joseki") {
            return
        }

        if (!root.endJosekiPatternSearch())
            return

        root.studyPaneMode = mode

        if (mode === "library") {
            studyLibraryDialog.refreshEntries()
            studyLibraryEmbeddedList.currentIndex = -1
        }

        if (mode === "joseki") {
            if (josekiModel.node_id.length === 0) {
                if (!josekiModel.loading)
                    josekiModel.loadPosition("root")
            } else if (!josekiModel.loading) {
                boardPane.applyJosekiPosition()
            }

            return
        }

        if (boardPane.selectedGame !== null) {
            boardPane.applyLoadedPosition()
        } else {
            goBoard.stones = []
            goBoard.markup = []
            goBoard.continuationPoints = []
            goBoard.lastMoveX = -1
            goBoard.lastMoveY = -1
            goBoard.lastMoveNumber = 0
        }
    }

    function captureWorkspaceUi() {
        return {
            selectedGame: boardPane.selectedGame,
            editingPosition: boardPane.editingPosition,
            editTool: boardPane.editTool,
            alternateEditColour: boardPane.alternateEditColour,
            selectingPattern: boardPane.selectingPattern,
            patternLeft: boardPane.patternLeft,
            patternTop: boardPane.patternTop,
            patternRight: boardPane.patternRight,
            patternBottom: boardPane.patternBottom,
            matchOccurrences:
                boardPane.matchOccurrences !== null
                ? boardPane.matchOccurrences.slice(0)
                : [],
            matchIndex: boardPane.matchIndex,
            matchWidth: boardPane.matchWidth,
            matchHeight: boardPane.matchHeight,
            showingMatchPosition: boardPane.showingMatchPosition,
            searchSourceGame: boardPane.searchSourceGame,
            searchSourceMoveNumber: boardPane.searchSourceMoveNumber,
            searchSourceStonesJson: boardPane.searchSourceStonesJson,
            searchSourceEditingPosition: boardPane.searchSourceEditingPosition,
            searchSourceViewTransform: boardPane.searchSourceViewTransform,
            previousSearchProjectPath: boardPane.previousSearchProjectPath,
            investigationMode: boardPane.investigationMode,
            comparingContinuations: boardPane.comparingContinuations,
            comparisonStep: boardPane.comparisonStep,
            playingGame: root.playingGame,
            viewTransform: goBoard.currentViewTransform(),
            continuationPoints:
                goBoard.continuationPoints !== null
                ? goBoard.continuationPoints.slice(0)
                : [],
            selectedContinuationX: goBoard.selectedContinuationX,
            selectedContinuationY: goBoard.selectedContinuationY
        }
    }

    function applyWorkspaceUi(state) {
        if (state === null)
            return

        root.playingGame = state.playingGame
        boardPane.selectedGame = state.selectedGame
        boardPane.editingPosition = state.editingPosition
        boardPane.editTool = state.editTool
        boardPane.alternateEditColour = state.alternateEditColour
        boardPane.patternLeft = state.patternLeft
        boardPane.patternTop = state.patternTop
        boardPane.patternRight = state.patternRight
        boardPane.patternBottom = state.patternBottom
        boardPane.matchOccurrences =
            state.matchOccurrences !== undefined
            ? state.matchOccurrences
            : []
        boardPane.matchIndex = state.matchIndex
        boardPane.matchWidth = state.matchWidth
        boardPane.matchHeight = state.matchHeight
        boardPane.showingMatchPosition = state.showingMatchPosition
        if (!boardPane.previousMatchActive)
            boardPane.forgetPreviousMatch()
        boardPane.searchSourceGame = state.searchSourceGame
        boardPane.searchSourceMoveNumber = state.searchSourceMoveNumber === undefined ? -1 : state.searchSourceMoveNumber
        boardPane.searchSourceStonesJson = state.searchSourceStonesJson || ""
        boardPane.searchSourceEditingPosition = state.searchSourceEditingPosition
        boardPane.searchSourceViewTransform = state.searchSourceViewTransform
        boardPane.previousSearchProjectPath = state.previousSearchProjectPath
        boardPane.comparingContinuations = state.comparingContinuations
        boardPane.comparisonStep = state.comparisonStep
        boardPane.investigationMode = state.investigationMode
        boardPane.selectingPattern = state.selectingPattern

        boardPane.applyLoadedPosition()

        if (state.viewTransform !== null)
            goBoard.setViewTransform(state.viewTransform)

        if (state.patternLeft >= 0
                && state.patternTop >= 0
                && state.patternRight >= state.patternLeft
                && state.patternBottom >= state.patternTop) {
            goBoard.setPatternSelection(
                state.patternLeft,
                state.patternTop,
                state.patternRight,
                state.patternBottom)
        } else {
            goBoard.clearPatternSelection()
        }

        goBoard.continuationPoints =
            state.continuationPoints !== undefined
            ? state.continuationPoints
            : []
        goBoard.selectedContinuationX = state.selectedContinuationX
        goBoard.selectedContinuationY = state.selectedContinuationY
        goBoard.hoverValid = false
    }

    function exchangeWorkspaceContexts() {
        if (!root.endJosekiPatternSearch())
            return false

        if (root.parkedWorkspaceUi === null)
            return false

        const activeUi = root.captureWorkspaceUi()
        const parkedUi = root.parkedWorkspaceUi

        if (!gameController.swapWorkspace()) {
            console.warn(gameController.error_message)
            return false
        }

        root.parkedWorkspaceUi = activeUi
        root.applyWorkspaceUi(parkedUi)
        return true
    }

    function saveBrowserSplitState() {
        if (root.navigationTrial) uiSettings.trialBrowserSplitState = mainSplitView.saveState()
        else uiSettings.browserSplitViewStateV3 = mainSplitView.saveState()
    }

    function saveStudySplitState() {
        if (!root.browserExpanded && studyPane.visible) {
            if (root.navigationTrial) uiSettings.trialStudySplitState = mainSplitView.saveState()
            else uiSettings.studySplitViewStateV1 = mainSplitView.saveState()
        }
    }

    function restoreStudySplitState() {
        Qt.callLater(function() {
            if (root.gameWorkspace) mainSplitView.fitTools()
            else if (root.navigationTrial ? uiSettings.trialStudySplitState : uiSettings.studySplitViewStateV1) {
                mainSplitView.restoreState(root.navigationTrial ? uiSettings.trialStudySplitState : uiSettings.studySplitViewStateV1)
            }
        })
    }

    function prepareStudyReplacement() {
        if (!root.endJosekiPatternSearch())
            return false

        root.studyReplacementFromBrowser = false
        root.replacementHadStudyWorkspace =
            root.studyWorkspaceAvailable

        /*
         * If Study is already the active workspace, simply hide any
         * results/browser pane before replacing the Study document.
         */
        if (root.studyWorkspaceActive) {
            root.browserExpanded = false
            return true
        }

        root.saveBrowserSplitState()

        if (root.studyWorkspaceAvailable) {
            if (!root.exchangeWorkspaceContexts())
                return false
        } else {
            if (!gameController.snapshotWorkspace()) {
                console.warn(gameController.error_message)
                return false
            }

            root.parkedWorkspaceUi =
                root.captureWorkspaceUi()
            root.studyWorkspaceAvailable = true
        }

        root.studyWorkspaceActive = true
        root.browserExpanded = false
        root.studyReplacementFromBrowser = true
        root.restoreStudySplitState()
        return true
    }

    function finishStudyReplacement() {
        root.studyReturnGame = null
        root.studyReturnOrigin = ""
        root.studyWorkspaceAvailable = true
        root.studyWorkspaceActive = true
        root.studyPaneMode = "document"
        root.studyReplacementFromBrowser = false
        root.replacementHadStudyWorkspace = false
        // Opening a game is not an implicit selection of Game / notes.
        // Every first tool click must make an explicit state transition.
        studyToolsTabs.currentIndex = -1
        studyActionTabs.currentIndex = 0
        boardPane.annotationTool = ""
        boardPane.sgfEditTool = ""
        boardPane.investigationMode = ""
        boardPane.selectingPattern = false
    }

    function cancelStudyReplacement() {
        if (!root.studyReplacementFromBrowser)
            return false

        if (!root.exchangeWorkspaceContexts()) {
            root.studyReplacementFromBrowser = false
            return false
        }

        const hadStudy =
            root.replacementHadStudyWorkspace

        root.studyWorkspaceActive = false
        root.browserExpanded = true
        root.studyWorkspaceAvailable = hadStudy

        if (!hadStudy)
            root.parkedWorkspaceUi = null

        root.studyReplacementFromBrowser = false
        root.replacementHadStudyWorkspace = false

        Qt.callLater(function() {
            if (root.navigationTrial ? uiSettings.trialBrowserSplitState : uiSettings.browserSplitViewStateV3) {
                mainSplitView.restoreState(root.navigationTrial ? uiSettings.trialBrowserSplitState : uiSettings.browserSplitViewStateV3)
            }
        })

        return true
    }

    function showStudy() {
        root.wholeGameReviewActive = false
        /*
         * Pattern results can be visible while the Study document remains
         * active. In that case Study just hides the results pane; no
         * workspace exchange is required.
         */
        if (root.studyWorkspaceActive) {
            root.browserExpanded = false
            return
        }

        root.saveBrowserSplitState()

        if (root.studyWorkspaceAvailable) {
            if (!root.exchangeWorkspaceContexts())
                return
        } else {
            if (!gameController.snapshotWorkspace()) {
                console.warn(gameController.error_message)
                return
            }

            root.parkedWorkspaceUi =
                root.captureWorkspaceUi()
            root.studyWorkspaceAvailable = true
        }

        root.studyWorkspaceActive = true
        root.browserExpanded = false
        root.restoreStudySplitState()

        if (boardPane.selectedGame === null
                && root.studyPaneMode === "document") {
            root.showStudyPaneMode("library")
        } else if (root.studyPaneMode === "joseki"
                   && josekiModel.node_id.length > 0
                   && !josekiModel.loading) {
            boardPane.applyJosekiPosition()
        }
    }

    function showPatternResults() {
        root.wholeGameReviewActive = false
        root.saveStudySplitState()

        /*
         * Pattern results are a pane, not a workspace.
         *
         * If existing results belong to the parked workspace, restore that
         * workspace first. Merely showing the results pane must never replace
         * the document that produced those results.
         */
        const haveSearchContext =
            gameList.searchHasRun
            || gameList.searchInProgress

        if (haveSearchContext
                && root.patternResultsWorkspaceIsStudy
                   !== root.studyWorkspaceActive
                && root.studyWorkspaceAvailable) {
            if (!root.exchangeWorkspaceContexts())
                return

            root.studyWorkspaceActive =
                !root.studyWorkspaceActive
        }

        gameList.currentTabIndex = 2
        if (root.navigationTrial) {
            root.trialTool("pattern")
        } else {
            root.browserExpanded = true
        }
    }

    function showBrowserTab(index) {
        root.wholeGameReviewActive = false
        if (index !== 2 && !root.endJosekiPatternSearch())
            return

        root.saveStudySplitState()

        if (index === 2) {
            root.showPatternResults()
            return
        }

        let restoreBrowserSplit =
            !root.browserExpanded

        /*
         * Professional games and My games are genuine Browser destinations.
         * Leaving a Study-owned results pane therefore swaps back to the
         * retained Browser document.
         */
        if (root.studyWorkspaceActive) {
            if (!root.exchangeWorkspaceContexts())
                return

            root.studyWorkspaceActive = false
            restoreBrowserSplit = true
        }

        root.browserExpanded = true
        root.lastBrowserTabIndex = index
        gameList.currentTabIndex = index

        if (restoreBrowserSplit) {
            Qt.callLater(function() {
                if (root.navigationTrial ? uiSettings.trialBrowserSplitState : uiSettings.browserSplitViewStateV3) {
                    mainSplitView.restoreState(root.navigationTrial ? uiSettings.trialBrowserSplitState : uiSettings.browserSplitViewStateV3)
                }
            })
        }
    }

    property bool localGameSessionAvailable: false
    property var localGameStartedAt: null
    property bool localGameFinished: false
    property string localGameResult: ""
    property bool localGameAddedToMyGames: false

    function returnToPlayedGame() {
        if (!root.endJosekiPatternSearch())
            return false

        if (!root.localGameSessionAvailable)
            return false

        if (!root.studyWorkspaceActive
                && root.studyWorkspaceAvailable
                && root.parkedWorkspaceUi !== null
                && root.parkedWorkspaceUi.playingGame === true) {
            root.showStudy()
            return root.studyWorkspaceActive && root.playingGame
        }

        if (!root.studyWorkspaceActive
                && !root.prepareStudyReplacement()) {
            return false
        }

        if (!gameController.restorePlayedGame()) {
            const error = gameController.error_message
            root.cancelStudyReplacement()
            console.warn(error)
            return false
        }

        boardPane.clearMatchNavigation()
        boardPane.resetPatternSelection()
        boardPane.editingPosition = false
        root.playingGame = true
        root.finishStudyReplacement()

        const blackName = gameController.black_player
        const whiteName = gameController.white_player

        boardPane.selectedGame = {
            gameId: -1,
            black: blackName.length > 0
                   ? blackName
                   : qsTr("Black"),
            white: whiteName.length > 0
                   ? whiteName
                   : qsTr("White"),
            blackRank: "",
            whiteRank: "",
            gameDate: "",
            result: root.localGameResult,
            event: "",
            komi: gameController.komi,
            handicap: "",
            fromSearchResults: false
        }

        boardPane.applyLoadedPosition()
        return true
    }

    function reviewPlayedGame() {
        if (!root.playingGame || !root.localGameFinished)
            return false

        gameList.clearSearchResults()
        gameList.clearCurrentCatalogueSelection()
        boardPane.clearMatchNavigation()
        boardPane.resetPatternSelection()
        boardPane.editingPosition = false

        /*
         * Do not replace the played-game document. The same loaded game is
         * simply being viewed through Bermuda's ordinary study controls, so
         * it remains available through Return to played game.
         */
        root.playingGame = false

        boardPane.applyLoadedPosition()
        return true
    }

    function discardPlayedGame() {
        if (!root.localGameSessionAvailable)
            return false

        const wasPlaying = root.playingGame

        if (!gameController.discardPlayedGame()) {
            console.warn(gameController.error_message)
            return false
        }

        root.localGameSessionAvailable = false
        root.playingGame = false
        root.localGameStartedAt = null
        root.localGameFinished = false
        root.localGameResult = ""
        root.localGameAddedToMyGames = false

        if (root.parkedWorkspaceUi !== null
                && root.parkedWorkspaceUi.playingGame === true) {
            root.parkedWorkspaceUi.playingGame = false
        }

        /*
         * Closing the retained session must not blank an unrelated game
         * currently being studied. If the played game itself is on screen,
         * simply leave it there as an ordinary study position.
         */
        if (wasPlaying) {
            boardPane.clearMatchNavigation()
            boardPane.resetPatternSelection()
            boardPane.editingPosition = false
            boardPane.applyLoadedPosition()
        }

        return true
    }

    readonly property bool canAddOpenedGame:
        root.studyWorkspaceActive && root.studyPaneMode === "document"
        && !root.playingGame && !boardPane.editingPosition
        && boardPane.selectedGame !== null && boardPane.selectedGame.gameId < 0
        && gameController.move_count > 0 && !gameController.whole_game_busy

    property int studyIdentityRevision: 0
    readonly property var openedIdentity: {
        // Read after document replacement and after edits to Manage my names.
        const selected = boardPane.selectedGame
        const revision = root.studyIdentityRevision
        if (!root.canAddOpenedGame || selected === null) return ({})
        try { return JSON.parse(gameController.openedGameIdentity()) }
        catch (error) { return ({error: qsTr("Could not check your player names.")}) }
    }

    function addCurrentOpenedGameToMyGames() {
        if (!root.canAddOpenedGame || root.openedIdentity.existing || !root.openedIdentity.side) return
        const added = gameController.addOpenedGameToMyGames()
        root.studyIdentityRevision++
        if (added) gameList.reloadMyGamesProject()
        myGamesAddResult.message = added
            ? qsTr("The game is now in My games. You can continue studying here, or find it under Home → My games.")
            : gameController.error_message
        myGamesAddResult.open()
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: identifyStudyPlayer
        parent: Overlay.overlay
        anchors.centerIn: parent
        title: qsTr("This is my game")
        modal: true
        width: Math.min(root.width - 32, 540)
        property string chosenSide: ""
        property string failure: ""
        onOpened: { chosenSide = ""; rememberStudyName.checked = false; failure = "" }
        contentItem: ColumnLayout {
            Label { text: qsTr("Which player are you?"); Layout.fillWidth: true; wrapMode: Text.Wrap }
            RadioButton {
                text: qsTr("Black: %1").arg(root.openedIdentity.black || qsTr("Unnamed player"))
                checked: identifyStudyPlayer.chosenSide === "black"
                onClicked: identifyStudyPlayer.chosenSide = "black"
            }
            RadioButton {
                text: qsTr("White: %1").arg(root.openedIdentity.white || qsTr("Unnamed player"))
                checked: identifyStudyPlayer.chosenSide === "white"
                onClicked: identifyStudyPlayer.chosenSide = "white"
            }
            CheckBox {
                id: rememberStudyName
                text: qsTr("Remember this name for future games")
                enabled: identifyStudyPlayer.chosenSide.length > 0
                    && String(root.openedIdentity[identifyStudyPlayer.chosenSide] || "").trim().length > 0
                onEnabledChanged: if (!enabled) checked = false
            }
            Label {
                text: rememberStudyName.checked
                    ? qsTr("This name will be added to Manage my names. Original SGF names stay unchanged.")
                    : qsTr("Just this game: other games with the same name will not be identified as yours.")
                Layout.fillWidth: true; wrapMode: Text.Wrap
            }
            Label {
                text: identifyStudyPlayer.failure; visible: text.length > 0
                Layout.fillWidth: true; wrapMode: Text.Wrap; textFormat: Text.PlainText
            }
        }
        footer: DialogButtonBox {
            Button {
                text: qsTr("Add to My games")
                enabled: identifyStudyPlayer.chosenSide.length > 0 && root.canAddOpenedGame
                onClicked: {
                    if (!gameController.identifyOpenedGame(identifyStudyPlayer.chosenSide, rememberStudyName.checked)) {
                        identifyStudyPlayer.failure = gameController.error_message
                        return
                    }
                    identifyStudyPlayer.close()
                    root.studyIdentityRevision++
                    gameList.reloadMyGamesProject()
                    myGamesAddResult.message = qsTr("The game is now in My games. You can continue studying here.")
                    myGamesAddResult.open()
                }
            }
            Button { text: qsTr("Cancel"); onClicked: identifyStudyPlayer.close() }
        }
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: myGamesAddResult
        property string message: ""
        title: qsTr("My games")
        modal: true
        standardButtons: Dialog.Ok
        width: Math.min(root.width - 32, 480)
        x: Math.round((root.width - width) / 2)
        y: Math.round((root.height - height) / 2)
        contentItem: Label { text: myGamesAddResult.message; wrapMode: Text.Wrap }
    }

    function addCurrentPlayedGameToMyGames() {
        if (gameController.addPlayedGameToMyGames()) {
            root.localGameAddedToMyGames = true
            gameList.reloadMyGamesProject()

            console.log(
                qsTr("Game added to My Games"))

            return true
        }

        console.warn(gameController.error_message)
        return false
    }

    readonly property bool studyingMyGame:
        root.studyWorkspaceActive && root.studyPaneMode === "document"
        && !root.playingGame && boardPane.selectedGame !== null
        && boardPane.selectedGame.fromMyGames === true
        && boardPane.selectedGame.gameSourceId >= 0

    function requestMyGameRemoval(game) {
        if (gameController.whole_game_busy || personalReport.batchBusy)
            return
        if (game === null || game.gameSourceId === undefined
                || game.gameSourceId < 0)
            return
        removeMyGameDialog.gameToRemove = game
        removeMyGameDialog.open()
    }

    function removedGameReference(game, sourceId) {
        if (game === null || game.fromMyGames !== true
                || game.gameSourceId !== sourceId)
            return game
        return Object.assign({}, game, { fromMyGames: false, gameSourceId: -1 })
    }

    function removeSelectedMyGame() {
        if (gameController.whole_game_busy || personalReport.batchBusy)
            return false
        const game = removeMyGameDialog.gameToRemove
        if (game === null || game.gameSourceId === undefined
                || game.gameSourceId < 0)
            return false

        const removed = collectionManagementController.removeGameFromMyGames(game.gameSourceId, game.removalKey)
        const message = collectionManagementController.error_message
        if (removed) {
            // Preserve any open Study copy, but stop offering removal twice.
            boardPane.selectedGame = root.removedGameReference(
                boardPane.selectedGame, game.gameSourceId)
            if (root.parkedWorkspaceUi !== null) {
                root.parkedWorkspaceUi.selectedGame = root.removedGameReference(
                    root.parkedWorkspaceUi.selectedGame, game.gameSourceId)
            }
            root.showBrowserTab(1)
        }
        gameList.reloadMyGamesProject()
        personalReport.refresh()
        if (message.length > 0) {
            removalErrorDialog.title = removed ? qsTr("Game removed — cleanup pending")
                                               : qsTr("Could not remove game")
            removalErrorDialog.message = message
            removalErrorDialog.open()
        }
        return removed
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: removalErrorDialog
        width: Math.min(root.width - 32, 480)
        property string message: ""
        modal: true
        anchors.centerIn: parent
        standardButtons: Dialog.Ok
        contentItem: Label {
            textFormat: Text.PlainText
            text: removalErrorDialog.message
            wrapMode: Text.Wrap
        }
    }

    property bool includeHandicapGames: false

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: discardPlayedGameDialog

        modal: true
        anchors.centerIn: parent

        title: root.localGameFinished
               ? qsTr("Close played game?")
               : qsTr("Abandon game?")

        standardButtons: Dialog.Ok | Dialog.Cancel

        onAccepted: root.discardPlayedGame()

        contentItem: Label {
            width: 380
            wrapMode: Text.WordWrap

            text: root.localGameFinished
                  ? qsTr(
                      "This game will no longer be available through "
                      + "Return to Played Game.\n\n"
                      + "Any copy already added to My Games or saved "
                      + "as an SGF will not be affected.")
                  : qsTr(
                      "This game will no longer be available through "
                      + "Return to Game.\n\n"
                      + "Any SGF saved separately will not be affected.")
        }
    }

    Dialog {
        leftPadding: 16
        rightPadding: 16
        id: removeMyGameDialog
        objectName: "removeMyGameDialog"
        property var gameToRemove: null

        modal: true
        anchors.centerIn: parent
        title: qsTr("Remove this game from My Games?")
        standardButtons: Dialog.Ok | Dialog.Cancel
        width: Math.min(root.width - 32, 480)

        onOpened: {
            standardButton(Dialog.Ok).text = qsTr("Remove")
            standardButton(Dialog.Ok).objectName = "confirmMyGameRemoval"
            standardButton(Dialog.Cancel).objectName = "cancelMyGameRemoval"
            standardButton(Dialog.Cancel).forceActiveFocus()
        }

        onAccepted: root.removeSelectedMyGame()

        contentItem: ColumnLayout {
            spacing: 8
            Label {
                objectName: "removeMyGameDescription"
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: {
                    const game = removeMyGameDialog.gameToRemove
                    if (game === null) return ""
                    const players = qsTr("%1 — %2").arg(game.black).arg(game.white)
                    const date = game.gameDate || ""
                    const scope = game.pairedSources
                        ? qsTr("This removes both catalogue entries for this game (personal import and OGS). The OGS download is kept.")
                        : qsTr("This removes only the selected catalogue entry.")
                    return players + (date ? "\n" + date : "") + "\n" + scope
                }
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: qsTr("Saved analysis, studies, annotations and original SGF files are kept.")
            }
        }
    }

    Settings {
        id: uiSettings

        location: StandardPaths.writableLocation(
                      StandardPaths.ConfigLocation)
                  + "/moyodb.ini"

        category: "MainWindow"

        property alias windowWidth: root.width
        property alias windowHeight: root.height
        property string knownDatabasePathsJson: "[]"
        property var trialBrowserSplitState
        property var trialStudySplitState
        property real studyToolsFraction: 0.34
        property real studyTreeFraction: 0.32
        property real studyCommentFraction: 0.34
        property int katagoVisitBudget: 200
        property int standardVisits: 0
        property string standardRules: "japanese"
        property real standardKomi: 6.5
        property string standardReference: ""
        property bool strictReports: false
        property var browserSplitViewStateV3
        property var studySplitViewStateV1
    }

    Settings {
        id: katagoSettings

        location: StandardPaths.writableLocation(
                      StandardPaths.ConfigLocation)
                  + "/moyodb.ini"

        category: "KataGo"

        property string executable: ""
        property string model: ""
        property string config: ""
        // "remote" for a program that runs KataGo elsewhere; absent means local.
        property string engine: ""
        property string remote_name: ""
        // A remote engine's program, kept apart from your own KataGo.
        property string remote_executable: ""
    }

    function applyStandardAnalysis() {
        gameController.setStandardAnalysis(uiSettings.standardVisits, uiSettings.standardRules,
                                           uiSettings.standardKomi, uiSettings.standardReference, uiSettings.strictReports)
    }
    Component.onCompleted: {
        if (!uiSettings.standardVisits) uiSettings.standardVisits = uiSettings.katagoVisitBudget
        applyStandardAnalysis()
        Qt.callLater(root.refreshDatabaseContinuation)
        if (root.startupSmokeTest) {
            Qt.callLater(function() {
                try {
                    if (FilePaths.directoryPathFromUrl("file:///C:/", "windows") !== "C:/"
                            || FilePaths.localPathFromUrl("file://server/Go%20Records/test.sgf", "windows")
                               !== "//server/Go Records/test.sgf"
                            || FilePaths.localPathFromUrl("file:///C:/%C3%A9tude%20100%25%20%231.sgf", "windows")
                               !== "C:/étude 100% #1.sgf"
                            || FilePaths.localPathFromUrl("file:///C:/literal%2520name.sgf", "windows")
                               !== "C:/literal%20name.sgf") {
                        console.error("File URL conversion check failed")
                        Qt.exit(1)
                        return
                    }
                    const argument = Qt.application.arguments.indexOf("--smoke-sgf-url")
                    if (argument !== -1) {
                        const url = Qt.application.arguments[argument + 1]
                        if (!url || !gameController.loadSgf(root.localPathFromUrl(url))) {
                            console.error("SGF open check failed: " + gameController.error_message)
                            Qt.exit(1)
                            return
                        }
                        console.info("BERMUDA_SGF_OPEN_OK")
                    }
                    console.info("BERMUDA_STARTUP_OK")
                    Qt.quit()
                } catch (error) {
                    console.error("Startup check exception: " + error)
                    Qt.exit(1)
                }
            })
            return
        }
        Qt.callLater(function() { startupDisplayTimer.start() })
        /*
         * Start with the user's previous Browser/Board proportions.
         * A new installation has no saved state and therefore uses the
         * preferred widths below.
         */
        if (root.navigationTrial ? uiSettings.trialBrowserSplitState : uiSettings.browserSplitViewStateV3) {
            mainSplitView.restoreState(root.navigationTrial ? uiSettings.trialBrowserSplitState : uiSettings.browserSplitViewStateV3)
        }

        /*
         * My Games is a built-in Bermuda collection.  A new user should
         * see an empty collection rather than having to create or know
         * about its backing project directory.
         */
        if (!gameController.ensurePersonalProject())
            console.warn(gameController.error_message)

        if (root.projectPath.length > 0)
            root.startupMode = "loading"

        if (root.projectPath.length === 0) {
            // Open the default directly; the chooser is only for switching.
            const defaultPath = root.startupDatabasePath()
            if (defaultPath.length > 0)
                root.projectPath = defaultPath
            else
                root.startupMode = "welcome"
        }

        if (root.startupMode === "detecting") {
            root.startupMode = root.projectPath.length > 0
                    ? "loading"
                    : "welcome"
        }
    }

    Component.onDestruction: {
        /*
         * A hidden browser has no useful split width to remember:
         * showStudy() saved the browsing proportions before hiding it.
         */
        if (root.browserExpanded) {
            root.saveBrowserSplitState()
        } else {
            root.saveStudySplitState()
        }
    }

    RowLayout {
        id: browserTabStrip
        visible: (root.wholeGameReviewActive || !root.navigationHomeVisible) && !root.personalReportActive
        height: visible ? implicitHeight : 0

        Button { visible: root.navigationTrial; text: qsTr("Home"); enabled: !root.patternSearchBusy && !gameController.whole_game_busy; onClicked: root.trialHome() }
        Button {
            visible: root.studyWorkspaceActive && !root.wholeGameReviewActive
                && !root.playingGame && !boardPane.editingPosition
            text: qsTr("Back")
            enabled: !root.patternSearchBusy && !gameController.whole_game_busy
            ToolTip.visible: hovered
            ToolTip.text: qsTr("Return to the variation start or previous workspace. Keep all edits.")
            onClicked: root.studyBack()
        }
        Button {
            visible: root.wholeGameReviewActive
            text: qsTr("Back")
            ToolTip.visible: hovered
            ToolTip.text: wholeGameReview.inTrial ? qsTr("Restore recorded position") : wholeGameReview.backDestination
            onClicked: wholeGameReview.back()
        }
        Button {
            visible: root.navigationTrial && !root.wholeGameReviewActive && (boardPane.investigatingSearch || root.josekiSearchUi !== null)
            text: root.josekiSearchUi !== null ? qsTr("Return to joseki") : qsTr("Return to source")
            enabled: !root.patternSearchBusy && !gameController.whole_game_busy
            onClicked: root.trialReturnToSource()
        }
        Label {
            id: studyHeading
            visible: root.gameWorkspace
            Layout.leftMargin: 12
            text: qsTr("Study")
            font.bold: true
        }
        Label {
            visible: root.wholeGameReviewActive
            text: wholeGameReview.positionOnly ? qsTr("Position analysis") : qsTr("Whole-game analysis")
        }
        Button {
            id: studyToolsButton
            visible: root.wholeGameReviewActive
            text: qsTr("Study tools")
            onClicked: {
                wholeGameReview.returnToGamePosition()
                root.reviewToStudy()
            }
        }
        Button {
            visible: root.gameWorkspace && !root.wholeGameReviewActive && gameController.whole_game_busy
            text: qsTr("Show analysis")
            onClicked: {
                if (wholeGameReview.positionOnly) root.wholeGameReviewActive = true
                else root.openWholeGameReview(true)
            }
        }
        Label {
            visible: root.gameWorkspace
            Layout.leftMargin: 12
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: {
                const game = boardPane.selectedGame
                if (!game) return ""
                const ranks = boardPane.studyPlayerRanks
                const names = [game.black && game.black + (ranks.black ? " · " + ranks.black : ""),
                               game.white && game.white + (ranks.white ? " · " + ranks.white : "")]
                    .filter(Boolean).join(" — ")
                return [names || game.reportTitle || qsTr("Current game"),
                        ranks.date || game.reportDate || game.gameDate || game.date].filter(Boolean).join(" · ")
            }
            HoverHandler { id: gameHeadingHover }
            ToolTip.visible: truncated && gameHeadingHover.hovered
            ToolTip.text: text
        }

        anchors {
            left: parent.left
            right: parent.right
            top: parent.top
            leftMargin: 6
            rightMargin: 6
            topMargin: 6
        }

        spacing: 0

        TabButton {
            visible: !root.navigationTrial
            text: qsTr("Professional games")
            checkable: true
            checked:
                root.browserExpanded
                && gameList.currentTabIndex === 0
            onClicked: root.showBrowserTab(0)
        }

        TabButton {
            visible: !root.navigationTrial
            text: qsTr("My games")
            checkable: true
            checked:
                root.browserExpanded
                && gameList.currentTabIndex === 1
            onClicked: root.showBrowserTab(1)
        }

        TabButton {
            visible: !root.navigationTrial
            text: qsTr("Pattern results")
            checkable: true
            checked:
                root.browserExpanded
                && gameList.currentTabIndex === 2
            onClicked: root.showPatternResults()
        }

        TabButton {
            visible: !root.navigationTrial
            text: qsTr("Study")
            checkable: true

            checked:
                root.studyWorkspaceActive
                && !root.browserExpanded

            /*
             * Study is also the home of the persistent Study Library and
             * the online/cached Joseki Library, so it is useful even when
             * no game is currently loaded.
             */
            enabled: true

            onClicked: {
                if (root.studyWorkspaceActive
                        && !root.browserExpanded) {
                    root.showBrowserTab(
                        root.lastBrowserTabIndex)
                } else {
                    root.showStudy()
                }
            }
        }



        Label {
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            visible: !root.gameWorkspace
            Layout.maximumWidth: Math.min(implicitWidth, 400)
            Layout.leftMargin: 16
            horizontalAlignment: Text.AlignLeft
            elide: Text.ElideMiddle
            text: root.projectPath.length === 0
                ? qsTr("No professional database open")
                : gameList.databaseLoading ? qsTr("Opening database…")
                : !gameList.databaseProjectLoaded ? qsTr("Database could not be opened")
                : qsTr("Database: %1").arg(gameList.databaseName)
            HoverHandler { id: databaseIdentityHover }
            ToolTip.visible: databaseIdentityHover.hovered
            ToolTip.text: root.projectPath
                          + (gameList.databaseError.length > 0
                             ? "\n" + gameList.databaseError : "")
        }
        Label {
            Layout.leftMargin: 8
            visible: !root.gameWorkspace && root.projectPath.length > 0
                     && gameList.databaseProjectLoaded && !gameList.databaseLoading
            text: qsTr("· %1 games").arg(Number(gameList.databaseGameCount).toLocaleString(Qt.locale(), "f", 0))
        }
        Item { visible: !root.gameWorkspace; Layout.fillWidth: true }
    }

    Rectangle {
        id: startupScreen

        anchors.fill: parent
        visible: root.startupMode !== "ready"
        z: 1000

        color: "#ffffff"

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
        }

        Item {
            anchors.centerIn: parent

            width: Math.min(parent.width - 64, 1120)
            height: Math.min(parent.height - 48, 700)

            ColumnLayout {
                anchors.fill: parent
                spacing: 22

                Item {
                    Layout.fillHeight: true
                    Layout.minimumHeight: 8
                }

                RowLayout {
                    Layout.alignment: Qt.AlignHCenter
                    spacing: 28

                    Image {
                        source: "assets/lgc-logo.png"
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                        mipmap: true

                        Layout.preferredWidth: 390
                        Layout.preferredHeight: 214
                    }

                    Rectangle {
                        color: "#cfd6df"

                        Layout.preferredWidth: 1
                        Layout.preferredHeight: 170
                    }

                    Label {
                        text: qsTr("Bermuda")
                        color: "#0b1a2f"

                        font.bold: true
                        font.pixelSize: 72
                    }
                }

                Label {
                    Layout.fillWidth: true

                    text: qsTr(
                        "Learn from professional games and analyse patterns "
                        + "and behaviours in your games.")

                    color: "#172033"
                    font.bold: true
                    font.pixelSize: 30

                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                }

                StackLayout {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 255

                    currentIndex:
                        root.startupMode === "welcome" ? 0 : root.startupMode === "failed" ? 2 : 1

                    Frame {
                        padding: 22

                        ColumnLayout {
                            anchors.fill: parent
                            spacing: 10

                            Label {
                                text: qsTr("Professional game database")
                                color: "#172033"
                                font.bold: true
                                font.pixelSize: 23
                            }

                            Label {
                                Layout.fillWidth: true

                                text: qsTr(
                                    "Bermuda does not include professional "
                                    + "game records. To search professional "
                                    + "games and compare patterns, create a "
                                    + "Bermuda database and import SGF "
                                    + "collections you obtain separately.")

                                color: "#334155"
                                font.pixelSize: 17
                                wrapMode: Text.WordWrap
                            }

                            Button {
                                Layout.alignment: Qt.AlignLeft

                                text: qsTr(
                                    "How to obtain professional game records…")

                                onClicked: professionalRecordsHelp.open()
                            }

                            Kirigami.Separator {
                                Layout.fillWidth: true
                            }

                            Label {
                                Layout.fillWidth: true

                                text: qsTr(
                                    "My Games, Study and the Joseki Library "
                                    + "can be used without a professional "
                                    + "game database.")

                                color: "#64748b"
                                wrapMode: Text.WordWrap
                            }

                            Item {
                                Layout.fillHeight: true
                            }

                            RowLayout {
                                Layout.fillWidth: true

                                Button {
                                    text: qsTr("Create database…")
                                    highlighted: true

                                    onClicked:
                                        databaseImportDialog.openManagedCreate(
                                            root.managedProjectPath)
                                }

                                Item {
                                    Layout.fillWidth: true
                                }

                                Button {
                                    text: qsTr("Continue without database")

                                    onClicked:
                                        root.startupMode = "ready"
                                }
                            }
                        }
                    }

                    ColumnLayout {
                        spacing: 12

                        Item {
                            Layout.fillHeight: true
                        }

                        Label {
                            Layout.fillWidth: true

                            text: gameList.databaseProjectLoaded
                                ? qsTr("Ready to study")
                                : qsTr("Opening professional games database…")
                            color: "#172033"
                            font.pixelSize: 22
                            horizontalAlignment: Text.AlignHCenter
                        }

                        Item {
                            Layout.alignment: Qt.AlignHCenter
                            Layout.preferredWidth: 620
                            Layout.preferredHeight: 10
                            visible: !gameList.databaseProjectLoaded

                            Rectangle {
                                anchors.fill: parent
                                radius: height / 2
                                color: "#e1e5ea"
                            }

                            Item {
                                anchors.fill: parent
                                clip: true

                                Canvas {
                                    id: startupLoadingBar
                                    anchors.fill: parent

                                    property real stripeOffset: 0

                                    onStripeOffsetChanged: requestPaint()

                                    onPaint: {
                                        const ctx = getContext("2d")
                                        const stripeWidth = 18
                                        const gap = 10
                                        const period = stripeWidth + gap

                                        ctx.clearRect(0, 0, width, height)

                                        ctx.fillStyle = "#da8c00"
                                        ctx.fillRect(0, 0, width, height)

                                        ctx.fillStyle = "#f2bd57"

                                        for (let x = -period * 2
                                                + stripeOffset;
                                             x < width + period * 2;
                                             x += period) {
                                            ctx.beginPath()
                                            ctx.moveTo(x, height)
                                            ctx.lineTo(x + 8, 0)
                                            ctx.lineTo(x + stripeWidth + 8, 0)
                                            ctx.lineTo(x + stripeWidth, height)
                                            ctx.closePath()
                                            ctx.fill()
                                        }
                                    }

                                    NumberAnimation on stripeOffset {
                                        from: 0
                                        to: 28
                                        duration: 650
                                        loops: Animation.Infinite
                                        running: root.startupMode === "loading"
                                    }
                                }
                            }
                        }

                        Label {
                            Layout.fillWidth: true

                            text: gameList.databaseProjectLoaded
                                ? qsTr("Your professional games database is ready.")
                                : qsTr("Preparing database and search tools…")
                            color: "#64748b"
                            horizontalAlignment: Text.AlignHCenter
                        }

                        Button {
                            Layout.alignment: Qt.AlignHCenter
                            text: qsTr("Continue")
                            enabled: gameList.databaseProjectLoaded
                            onClicked: root.startupMode = "ready"
                        }

                        Item {
                            Layout.fillHeight: true
                        }
                    }

                    ColumnLayout {
                        spacing: 12

                        Label {
                            text: qsTr("Could not open the professional games database")
                            color: "#172033"
                            font.pixelSize: 22
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                        }

                        ScrollView {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            contentWidth: availableWidth
                            clip: true

                            Label {
                                text: root.projectPath + "\n" + gameList.databaseError
                                textFormat: Text.PlainText
                                color: "#334155"
                                wrapMode: Text.Wrap
                            }
                        }

                        RowLayout {
                            Button {
                                text: qsTr("Open another database…")
                                highlighted: true
                                onClicked: databaseChooser.open()
                            }
                            Button {
                                text: qsTr("Continue without database")
                                onClicked: {
                                    root.projectPath = ""
                                    root.startupMode = "ready"
                                }
                            }
                        }
                    }
                }

                Item {
                    Layout.fillHeight: true
                    Layout.minimumHeight: 8
                }
            }
        }
    }

    Pane {
        id: databaseSetupNotice
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: browserTabStrip.bottom
        visible: !databaseOperation.in_progress
                 && (databaseOperation.can_continue
                     || databaseOperation.continuation_error.length > 0)
        height: visible ? implicitHeight : 0
        contentItem: RowLayout {
            Label {
                Layout.maximumWidth: 320
                wrapMode: Text.Wrap
                text: databaseOperation.can_continue
                    ? qsTr("Setup incomplete — %1").arg(databaseOperation.pending_database_name)
                    : qsTr("Setup needs attention")
            }
            Button {
                visible: databaseOperation.can_continue
                text: qsTr("Continue setup")
                onClicked: root.continueDatabaseSetup()
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: databaseOperation.continuation_error.length > 0
                    ? databaseOperation.continuation_error
                    : databaseOperation.continuation_message
            }
        }
    }

    SplitView {
        id: mainSplitView

        anchors {
            left: parent.left
            right: parent.right
            top: databaseSetupNotice.bottom
            bottom: parent.bottom

            leftMargin: 6
            rightMargin: 6
            topMargin: 6
            bottomMargin: 6
        }

        orientation: Qt.Horizontal

        function fitTools() {
            if (root.gameWorkspace && !resizing)
                studyPane.SplitView.preferredWidth = width * uiSettings.studyToolsFraction
        }
        onWidthChanged: fitTools()
        onResizingChanged: {
            if (!resizing && root.gameWorkspace && width > 0)
                uiSettings.studyToolsFraction = studyPane.width / width
        }
        Connections {
            target: root
            function onGameWorkspaceChanged() { Qt.callLater(mainSplitView.fitTools) }
        }

        // Database browser pane
        GameList {
            id: gameList
            property var analysingGameId: -1
            activeAnalysisGameId: gameController.whole_game_busy && !gameController.candidate_analysis_busy
                ? analysingGameId : -1
            analysisBusy: gameController.whole_game_busy || personalReport.batchBusy
            activeAnalysisReport: wholeGameReview.matchesLoaded ? wholeGameReview.report : ({})
            onAnalysisRequested: function(game, action) {
                game.analysisAction = action
                gameList.gameSelected(game)
            }
            libraryNavigation: root.navigationTrial
            searchResultsHost: root.navigationTrial ? inlinePatternResultsContent : null
            searchSequenceInProgress: boardPane.previousMatchActive
            onLibraryTabRequested: function(index) { root.showBrowserTab(index) }
            importEnabled: !personalImport.busy && !ogsImport.busy && !personalReport.batchBusy
            onAddMyGamesRequested: addMyGamesDialog.open()
            onAddOgsGamesRequested: ogsImportDialog.openImport()
            onPersonalReportRequested: root.openPersonalReport()
            onManageMyNamesRequested: playerIdentityDialog.openForProject(root.personalProjectPath, true)
            enabled: !root.wholeGameReviewActive

            visible: root.browserExpanded

            databaseProjectPath: root.projectPath
            myGamesProjectPath: root.personalProjectPath

            onDatabaseLoadFailed: {
                if (root.startupMode === "loading")
                    root.startupMode = "failed"
            }

            onDatabaseProjectLoadedChanged: {
                if (databaseProjectLoaded) {
                    root.rememberDatabase(root.projectPath)
                    root.finishStartupIfReady()
                }
            }

            onShowingMyGamesChanged:
                root.clearProjectSelection()

            onContinuationCandidateSelected:
                function(boardX, coreY, count) {
                    boardPane.filterContinuationPoint(
                                boardX,
                                coreY,
                                count)
                }

            onContinuationFilterCleared: {
                goBoard.selectedContinuationX = -1
                goBoard.selectedContinuationY = -1
            }

            onSourceContinuationMapReady: function(points) {
                if (root.josekiSearchUi === null && boardPane.searchPositionChanged)
                    return
                goBoard.selectedContinuationX = -1
                goBoard.selectedContinuationY = -1

                goBoard.continuationPoints =
                    points.map(function(point) {
                        return {
                            "x": point.x,
                            "y": point.coreY,
                            "count": point.count
                        }
                    })
            }

            removeSelectedMyGameEnabled:
                gameList.showingMyGames
                && !gameList.searchResultsSelected
                && !gameList.analysisBusy
                && gameList.selectedMyGame !== null
                && gameList.selectedMyGame.gameSourceId >= 0

            onRemoveSelectedMyGameRequested: {
                if (!gameList.removeSelectedMyGameEnabled)
                    return
                root.requestMyGameRemoval(gameList.selectedMyGame)
            }

            onRemoveMyGameRequested: function(game) {
                if (gameList.showingMyGames && !gameList.searchResultsSelected)
                    root.requestMyGameRemoval(game)
            }

                       onGameSelected: function(game) {
                if (!game.fromSearchResults)
                    gameList.clearSearchResults()

                /*
                 * My Games is a review collection rather than a browsing
                 * catalogue. Explicitly opening a selected row makes
                 * that game the Study document.
                 *
                 * Search-result rows deliberately stay in the existing
                 * Pattern Results workflow.
                 */
                const openMyGameInStudy =
                    (root.navigationTrial || gameList.showingMyGames)
                    && game.fromSearchResults !== true

                game.fromMyGames = gameList.showingMyGames && game.fromSearchResults !== true

                if (openMyGameInStudy
                        && !root.prepareStudyReplacement()) {
                    return
                }

                boardPane.clearMatchNavigation()
                boardPane.resetPatternSelection()
                boardPane.editingPosition = false
                root.playingGame = false
                boardPane.selectedGame = game

                const loadProjectPath =
                    game.fromSearchResults
                    ? gameList.currentSearchProjectPath
                    : gameList.projectPath

                if (gameController.loadGame(
                            loadProjectPath,
                            game.gameId)) {
                    if (game.fromSearchResults
                            && game.matchOccurrences !== undefined
                            && game.matchOccurrences.length > 0) {
                        boardPane.matchOccurrences =
                            game.matchOccurrences

                        boardPane.matchWidth = game.matchWidth
                        boardPane.matchHeight = game.matchHeight

                        const preferredMatchIndex =
                            game.preferredMatchIndex === undefined
                            ? 0
                            : Number(game.preferredMatchIndex)

                        boardPane.showMatch(
                                    Math.max(
                                        0,
                                        Math.min(
                                            preferredMatchIndex,
                                            game.matchOccurrences.length - 1)))
                    } else {
                        boardPane.applyLoadedPosition()
                    }

                    if (openMyGameInStudy)
                        root.finishStudyReplacement()
                    if (game.analysisAction) {
                        root.openWholeGameReview()
                        // Opening review restores saved rules, komi and visits first.
                        if (game.analysisAction === "resume") wholeGameReview.startAnalysis()
                        // A first analysis opens its settings so recorded komi/rules
                        // can be checked before spending local or cloud compute.
                    }
                } else {
                    if (openMyGameInStudy)
                        root.cancelStudyReplacement()

                    goBoard.stones = []
                    goBoard.lastMoveX = -1
                    goBoard.lastMoveY = -1
                    goBoard.lastMoveNumber = 0
                    console.warn(gameController.error_message)
                }
            }

            SplitView.minimumWidth: 420
            SplitView.preferredWidth: 820
            SplitView.fillWidth: true
        }

        // Study and Review share the left pane's bounds and splitter.
        Frame {
            id: studyPane
            // SplitView owns both dimensions. Do not derive them from the
            // scrollable content that is itself sized to this viewport.
            implicitWidth: 520
            implicitHeight: 0
            enabled: !root.wholeGameReviewActive

            visible:
                !root.browserExpanded
                && (boardPane.selectedGame !== null
                    || root.studyPaneMode !== "document")

            clip: true
            SplitView.minimumWidth: 360
            SplitView.preferredWidth: 520
            SplitView.maximumWidth: root.gameWorkspace ? Math.max(360, mainSplitView.width - 524) : 700
            SplitView.fillWidth: false

            padding: Kirigami.Units.smallSpacing

            contentItem: ScrollView {
                implicitWidth: 0
                implicitHeight: 0
                visible: !root.wholeGameReviewActive
                clip: true
                contentWidth: toolsColumn.width
                contentHeight: toolsColumn.height
                ColumnLayout {
                    id: toolsColumn
                    width: Math.max(studyPane.availableWidth,
                        root.gameWorkspace ? Math.max(352, root.font.pixelSize * 25) : 0)
                    height: Math.max(studyPane.availableHeight, root.gameWorkspace ? implicitHeight : 0)
                    spacing: Kirigami.Units.smallSpacing

                RowLayout {
                    visible: !root.navigationTrial
                    Layout.fillWidth: true
                    spacing: 0

                    TabButton {
                        text: qsTr("Current study")
                        checkable: true
                        checked: root.studyPaneMode === "document"
                        enabled: boardPane.selectedGame !== null

                        onClicked:
                            root.showStudyPaneMode("document")
                    }

                    TabButton {
                        text: qsTr("Study Library")
                        checkable: true
                        checked: root.studyPaneMode === "library"

                        onClicked:
                            root.showStudyPaneMode("library")
                    }

                    TabButton {
                        text: qsTr("Joseki Library")
                        checkable: true
                        checked: root.studyPaneMode === "joseki"

                        onClicked:
                            root.showStudyPaneMode("joseki")
                    }

                    Item {
                        Layout.fillWidth: true
                    }

                }

                Kirigami.Separator {
                    Layout.fillWidth: true
                }

                StackLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    currentIndex:
                        root.studyPaneMode === "library"
                        ? 1
                        : root.studyPaneMode === "joseki"
                          ? 2
                          : 0

                    ColumnLayout {
                        spacing: Kirigami.Units.smallSpacing

                                          Frame {
                                              id: gameDetailsFrame
                                            visible: !root.gameWorkspace || studyToolsTabs.currentIndex === 0
                                                || boardPane.matchOccurrences.length > 0 || boardPane.showingContinuationComparison

                                            Layout.fillWidth: true

                                            Layout.minimumHeight:
                                                (boardPane.showingContinuationComparison
                                                 ? continuationComparisonContent.implicitHeight
                                                 : gameDetailsContent.implicitHeight)
                                                + gameDetailsFrame.topPadding
                                                + gameDetailsFrame.bottomPadding

                                            Layout.preferredHeight:
                                                Layout.minimumHeight
                                            Layout.maximumHeight:
                                                Layout.minimumHeight
                                            Layout.fillHeight: false

                                            padding: 5

                                            ColumnLayout {
                                                id: gameDetailsContent
                                                ColumnLayout {
                                                    visible: studyToolsTabs.currentIndex === 0 && boardPane.sgfEditTool !== "move"
                                                    Layout.fillWidth: true
                                                    Button {
                                                        visible: root.navigationTrial && root.canAddOpenedGame && !!root.openedIdentity.side && !root.openedIdentity.existing
                                                        text: qsTr("Add to My games")
                                                        onClicked: root.addCurrentOpenedGameToMyGames()
                                                    }
                                                    Label {
                                                        visible: root.navigationTrial && (root.studyingMyGame || root.openedIdentity.existing === true)
                                                        text: qsTr("In My games")
                                                        Layout.leftMargin: 8
                                                    }
                                                    Button {
                                                        visible: root.canAddOpenedGame && !root.openedIdentity.error
                                                            && !root.openedIdentity.existing && !root.openedIdentity.side
                                                        text: qsTr("This is my game…")
                                                        onClicked: identifyStudyPlayer.open()
                                                    }
                                                    Label {
                                                        visible: root.canAddOpenedGame && !!root.openedIdentity.error
                                                        text: root.openedIdentity.error || ""
                                                        textFormat: Text.PlainText
                                                        wrapMode: Text.Wrap
                                                        Layout.fillWidth: true
                                                    }
                                                }
                                                anchors.fill: parent
                                                spacing: 2
                                                visible: root.playingGame
                                                         || !boardPane.showingContinuationComparison

                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    spacing: 8

                                                    Label {
                                                        Layout.fillWidth: true

                                                        visible: !root.gameWorkspace
                                                        text: boardPane.selectedGame
                                                            ? [boardPane.selectedGame.black, boardPane.selectedGame.white].filter(Boolean).join(" — ")
                                                            : gameList.searchResultsSelected ? qsTr("No search result selected") : ""
                                                        font.pixelSize: 16
                                                        elide: Text.ElideRight
                                                    }

                                                    Label {
                                                        visible: !root.playingGame
                                                                 && boardPane.selectedGame !== null
                                                                 && !!boardPane.selectedGame.komi

                                                        text: qsTr("Komi %1")
                                                              .arg(boardPane.selectedGame
                                                                   ? boardPane.selectedGame.komi
                                                                   : "")

                                                        opacity: 0.75
                                                        font.pixelSize: 14
                                                    }
                                                }

                                                Label {
                                                    visible: !root.playingGame
                                                             && (
                                                                 (!boardPane.selectedGame
                                                                  && gameList.searchResultsSelected)
                                                                 || (boardPane.selectedGame
                                                                     && (
                                                                         !root.gameWorkspace && !!boardPane.selectedGame.gameDate
                                                                         || !!boardPane.selectedGame.result
                                                                         || !!boardPane.selectedGame.eventName
                                                                     ))
                                                             )
                                                    Layout.fillWidth: true

                                                    text: {
                                                        if (!boardPane.selectedGame) {
                                                        return gameList.searchResultsSelected
                                                        ? qsTr("Run a search, then select a matching game")
                                                        : ""
                                                    }

                                                        let details = []

                                                        if (!root.gameWorkspace && !!boardPane.selectedGame.gameDate) {
                                                            details.push(
                                                                        boardPane.selectedGame.gameDate)
                                                        }

                                                        if (!!boardPane.selectedGame.result) {
                                                            details.push(
                                                                        boardPane.selectedGame.result)
                                                        }

                                                        if (!!boardPane.selectedGame.eventName) {
                                                            details.push(
                                                                        boardPane.selectedGame.eventName)
                                                        }

                                                        return details.join(" · ")
                                                    }

                                                    color: palette.text
                                                    opacity: 0.75
                                                    font.pixelSize: 16
                                                    elide: Text.ElideRight
                                                }

                                                RowLayout {
                                                    visible: !root.playingGame && (!root.gameWorkspace || boardPane.matchOccurrences.length > 0)
                                                    Layout.fillWidth: true
                                                    spacing: 4

                                                    /*
                                                     * Keep this row in the layout even when there is
                                                     * no match. Removing it with visible:false changes
                                                     * the game-details height and makes the Go board
                                                     * shrink when a search-result game is selected.
                                                     */
                                                    enabled:
                                                        boardPane.matchOccurrences.length > 0
                                                    opacity: enabled ? 1 : 0

                                                    ToolButton {
                                                        text: qsTr("Previous Match")

                                                        enabled: boardPane.matchIndex > 0

                                                        onClicked: boardPane.showMatch(
                                                                       boardPane.matchIndex - 1)
                                                    }

                                                    Label {
                                                        Layout.fillWidth: true

                                                        text: {
                                                            if (boardPane.matchIndex < 0
                                                                    || boardPane.matchIndex
                                                                       >= boardPane.matchOccurrences.length)
                                                                return ""

                                                            const occurrence =
                                                                boardPane.matchOccurrences[
                                                                    boardPane.matchIndex]

                                                            const spanText =
                                                                boardPane.matchSpanText(occurrence)

                                                            if (boardPane.showingMatchPosition) {
                                                                return qsTr(
                                                                            "Match %1 of %2 · %3")
                                                                    .arg(boardPane.matchIndex + 1)
                                                                    .arg(
                                                                        boardPane.matchOccurrences.length)
                                                                    .arg(spanText)
                                                            }

                                                            return qsTr(
                                                                        "Match %1 of %2 · %3 · viewing move %4")
                                                                .arg(boardPane.matchIndex + 1)
                                                                .arg(
                                                                    boardPane.matchOccurrences.length)
                                                                .arg(spanText)
                                                                .arg(gameController.move_number)
                                                        }

                                                        horizontalAlignment:
                                                            Text.AlignHCenter

                                                        elide: Text.ElideRight
                                                    }

                                                    ToolButton {
                                                        text: qsTr("Return")

                                                        visible:
                                                            !boardPane.showingMatchPosition
                                                            && boardPane.matchIndex >= 0

                                                        onClicked:
                                                            boardPane.showMatch(
                                                                boardPane.matchIndex)

                                                        ToolTip.visible: hovered

                                                        ToolTip.text:
                                                            qsTr("Return to the matched position")
                                                    }

                                                    ToolButton {
                                                        text: qsTr("Next Match")

                                                        enabled:
                                                            boardPane.matchIndex >= 0
                                                            && boardPane.matchIndex
                                                               < boardPane.matchOccurrences.length - 1

                                                        onClicked: boardPane.showMatch(
                                                                       boardPane.matchIndex + 1)
                                                    }
                                                }


                                            }

                                            ColumnLayout {
                                                id: continuationComparisonContent
                                                anchors.fill: parent
                                                spacing: 4
                                                visible: !root.playingGame
                                                         && boardPane.showingContinuationComparison

                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    spacing: Kirigami.Units.smallSpacing

                                                    Label {
                                                        text: qsTr("A")
                                                        font.bold: true
                                                        Layout.preferredWidth:
                                                            Kirigami.Units.gridUnit * 1.5
                                                        Layout.alignment: Qt.AlignTop
                                                    }

                                                    Label {
                                                        text: gameList.comparisonCandidateA === null
                                                              ? ""
                                                              : gameList.comparisonCandidateA.coordinate
                                                        font.bold: true
                                                        Layout.preferredWidth:
                                                            Kirigami.Units.gridUnit * 3
                                                        Layout.alignment: Qt.AlignTop
                                                    }

                                                    ColumnLayout {
                                                        Layout.fillWidth: true
                                                        spacing: 2

                                                        Label {
                                                            text: gameList.comparisonCandidateA === null
                                                                  ? ""
                                                                  : qsTr("%1 · %2")
                                                                        .arg(
                                                                            gameList.appearanceCountText(
                                                                                gameList
                                                                                    .comparisonCandidateA
                                                                                    .count))
                                                                        .arg(
                                                                            gameList.gameCountText(
                                                                                gameList
                                                                                    .comparisonCandidateA
                                                                                    .gameCount))
                                                            Layout.fillWidth: true
                                                            elide: Text.ElideRight
                                                        }

                                                        Label {
                                                            text: gameList.comparisonCandidateA === null
                                                                  ? ""
                                                                  : qsTr(
                                                                      "Black %1 · White %2 · Draw %3 · Unknown %4")
                                                                        .arg(
                                                                            gameList
                                                                                .comparisonCandidateA
                                                                                .blackWins)
                                                                        .arg(
                                                                            gameList
                                                                                .comparisonCandidateA
                                                                                .whiteWins)
                                                                        .arg(
                                                                            gameList
                                                                                .comparisonCandidateA
                                                                                .draws)
                                                                        .arg(
                                                                            gameList
                                                                                .comparisonCandidateA
                                                                                .unknown)
                                                            Layout.fillWidth: true
                                                            elide: Text.ElideRight
                                                            opacity: 0.85
                                                        }
                                                    }

                                                    Button {
                                                        text: qsTr("Show games")
                                                        Layout.alignment: Qt.AlignTop

                                                        onClicked:
                                                            gameList.showComparisonCandidate(
                                                                gameList.comparisonCandidateA)
                                                    }
                                                }

                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    spacing: Kirigami.Units.smallSpacing

                                                    Label {
                                                        text: qsTr("B")
                                                        font.bold: true
                                                        Layout.preferredWidth:
                                                            Kirigami.Units.gridUnit * 1.5
                                                        Layout.alignment: Qt.AlignTop
                                                    }

                                                    Label {
                                                        text: gameList.comparisonCandidateB === null
                                                              ? ""
                                                              : gameList.comparisonCandidateB.coordinate
                                                        font.bold: true
                                                        Layout.preferredWidth:
                                                            Kirigami.Units.gridUnit * 3
                                                        Layout.alignment: Qt.AlignTop
                                                    }

                                                    ColumnLayout {
                                                        Layout.fillWidth: true
                                                        spacing: 2

                                                        Label {
                                                            text: gameList.comparisonCandidateB === null
                                                                  ? ""
                                                                  : qsTr("%1 · %2")
                                                                        .arg(
                                                                            gameList.appearanceCountText(
                                                                                gameList
                                                                                    .comparisonCandidateB
                                                                                    .count))
                                                                        .arg(
                                                                            gameList.gameCountText(
                                                                                gameList
                                                                                    .comparisonCandidateB
                                                                                    .gameCount))
                                                            Layout.fillWidth: true
                                                            elide: Text.ElideRight
                                                        }

                                                        Label {
                                                            text: gameList.comparisonCandidateB === null
                                                                  ? ""
                                                                  : qsTr(
                                                                      "Black %1 · White %2 · Draw %3 · Unknown %4")
                                                                        .arg(
                                                                            gameList
                                                                                .comparisonCandidateB
                                                                                .blackWins)
                                                                        .arg(
                                                                            gameList
                                                                                .comparisonCandidateB
                                                                                .whiteWins)
                                                                        .arg(
                                                                            gameList
                                                                                .comparisonCandidateB
                                                                                .draws)
                                                                        .arg(
                                                                            gameList
                                                                                .comparisonCandidateB
                                                                                .unknown)
                                                            Layout.fillWidth: true
                                                            elide: Text.ElideRight
                                                            opacity: 0.85
                                                        }
                                                    }

                                                    Button {
                                                        text: qsTr("Show games")
                                                        Layout.alignment: Qt.AlignTop

                                                        onClicked:
                                                            gameList.showComparisonCandidate(
                                                                gameList.comparisonCandidateB)
                                                    }
                                                }

                                            }
                                        }

                                        StudyToolBar {
                                            id: studyToolBar
                                            visible: root.navigationTrial && !root.playingGame
                                                     && boardPane.selectedGame !== null
                                            Layout.fillWidth: true
                                            Layout.leftMargin: 8
                                            Layout.rightMargin: 8
                                            canEditMoves: !boardPane.editingPosition
                                            playingVariation: boardPane.sgfEditTool === "move"
                                            canContinue: gameController.can_continue_study
                                            enabled: !root.patternSearchBusy && !gameController.whole_game_busy
                                            activeTool: studyToolsTabs.currentIndex === 2 ? "influence"
                                                : studyToolsTabs.currentIndex === 1 ? boardPane.investigationMode
                                                : studyToolsTabs.currentIndex === 0
                                                    ? (boardPane.sgfEditTool === "move" ? "moves" : "notes") : ""
                                            onToolSelected: function(tool) { root.trialTool(tool) }
                                            onSearchOptionsRequested: function(x, y) { trialPatternOptions.popup(x, y) }
                                            Menu {
                                                id: trialPatternOptions
                                                MenuItem { action: selectAreaAction }
                                                MenuItem { action: professionalMatchesAction }
                                                MenuItem { action: myMatchesAction }
                                                MenuItem { action: newSearchAction }
                                                MenuSeparator {}
                                                MenuItem { action: handicapAction }
                                            }
                                        }
                                        Label {
                                            visible: root.studySaveMessage.length > 0
                                            text: root.studySaveMessage
                                            Layout.fillWidth: true
                                            Layout.leftMargin: 8
                                            Layout.rightMargin: 8
                                            wrapMode: Text.Wrap
                                        }

                                        TabBar {
                                            id: studyToolsTabs

                                            visible:
                                                !root.navigationTrial
                                                && !root.playingGame
                                                && boardPane.selectedGame !== null
                                                && !boardPane.editingPosition

                                            Layout.fillWidth: true
                                            Layout.leftMargin: 8
                                            Layout.rightMargin: 8

                                            currentIndex: -1

                                            onCurrentIndexChanged: {
                                                /*
                                                 * A hidden annotation tool must not
                                                 * continue consuming board clicks.
                                                 * Likewise, leaving Analyse stops an
                                                 * unfinished rubber-band drag without
                                                 * throwing away an existing result.
                                                 */
                                                if (currentIndex !== 0) {
                                                    boardPane.annotationTool = ""
                                                    boardPane.sgfEditTool = ""
                                                }

                                                if (currentIndex !== 1)
                                                    boardPane.selectingPattern = false
                                            }

                                            TabButton {
                                                width: studyToolsTabs.width / 3
                                                text: qsTr("Study")
                                            }

                                            TabButton {
                                                width: studyToolsTabs.width / 3
                                                text: qsTr("Analyse")
                                            }

                                            TabButton {
                                                width: studyToolsTabs.width / 3
                                                text: qsTr("Influence")
                                            }
                                        }

                                        RowLayout {
                                            id: studyAnalysisControls

                                            visible:
                                                !root.navigationTrial
                                                && !root.playingGame
                                                && boardPane.selectedGame !== null
                                                && !boardPane.editingPosition
                                                && studyToolsTabs.currentIndex === 1

                                            Layout.fillWidth: true
                                            Layout.fillHeight: false
                                            Layout.preferredHeight: implicitHeight
                                            Layout.maximumHeight: implicitHeight
                                            Layout.leftMargin: 8
                                            Layout.rightMargin: 8
                                            spacing: 4

                                            Label {
                                                text: qsTr("Analyse:")
                                            }

                                            Button {
                                                id: studyPatternSearchButton

                                                text: qsTr("Pattern Search")
                                                highlighted:
                                                    boardPane.investigationMode === "pattern"

                                                onClicked: {
                                                    if (boardPane.investigationMode === "pattern") {
                                                        boardPane.clearPatternSelection()
                                                        boardPane.investigationMode = ""
                                                    } else {
                                                        boardPane.investigationMode = "pattern"
                                                    }
                                                }
                                            }

                                            Button {
                                                text: qsTr("KataGo")
                                                highlighted:
                                                    boardPane.investigationMode === "katago"

                                                onClicked: {
                                                    if (boardPane.investigationMode === "pattern")
                                                        boardPane.clearPatternSelection()
                                                    else
                                                        boardPane.selectingPattern = false

                                                    boardPane.investigationMode =
                                                        boardPane.investigationMode === "katago"
                                                        ? ""
                                                        : "katago"
                                                }
                                            }

                                            Item {
                                                Layout.fillWidth: true
                                            }
                                        }

                                        RowLayout {
                                            id: positionEditControls

                                            visible:
                                                boardPane.editingPosition
                                                && !boardPane.selectingPattern

                                            Layout.fillWidth: true
                                            Layout.fillHeight: false
                                            Layout.preferredHeight: implicitHeight
                                            Layout.maximumHeight: implicitHeight
                                            Layout.leftMargin: 8
                                            Layout.rightMargin: 8
                                            spacing: 4

                                            Label {
                                                text: qsTr("Place:")
                                            }

                                            ToolButton {
                                                id: editBlackButton
                                                text: qsTr("Black")
                                                checkable: true
                                                checked: boardPane.editTool === "black"
                                                onClicked: boardPane.editTool = "black"
                                            }

                                            ToolButton {
                                                text: qsTr("White")
                                                checkable: true
                                                checked: boardPane.editTool === "white"
                                                onClicked: boardPane.editTool = "white"
                                            }

                                            ToolButton {
                                                text: qsTr("Alternate")
                                                checkable: true
                                                checked: boardPane.editTool === "alternate"

                                                ToolTip.visible: hovered
                                                ToolTip.text:
                                                    qsTr("Place Black and White alternately; next %1")
                                                        .arg(
                                                            boardPane.alternateEditColour === "black"
                                                            ? qsTr("Black")
                                                            : qsTr("White"))

                                                onClicked: {
                                                    boardPane.editTool = "alternate"
                                                    boardPane.alternateEditColour = "black"
                                                }
                                            }

                                            ToolButton {
                                                text: qsTr("Erase")
                                                checkable: true
                                                checked: boardPane.editTool === "erase"
                                                onClicked: boardPane.editTool = "erase"
                                            }

                                            ToolButton {
                                                text: qsTr("New pattern")
                                                enabled: !root.patternSearchBusy && !gameController.whole_game_busy
                                                onClicked: newPatternAction.trigger()
                                            }

                                            Item {
                                                Layout.fillWidth: true
                                            }
                                        }

                        Label {
                            id: finishedPlayedGameStatus

                            visible: root.playingGame
                                     && root.localGameFinished
                            Layout.fillWidth: true
                            Layout.leftMargin: 8
                            Layout.rightMargin: 8

                            text: qsTr("Game finished — %1")
                                      .arg(root.localGameResult)

                            font.bold: true
                        }

                                                         RowLayout {
                                                             id: patternInvestigationControls
                                                             enabled: !root.patternSearchBusy && !gameController.whole_game_busy

                                                             Layout.fillWidth: true
                                                             visible: root.playingGame
                                                                      || (boardPane.selectedGame !== null
                                                                          && studyToolsTabs.currentIndex === 1
                                                                          && boardPane.investigationMode === "pattern")

                                                             Layout.fillHeight: false
                                                             Layout.preferredHeight: implicitHeight
                                                             Layout.maximumHeight: implicitHeight

                                                             Layout.leftMargin: 8
                                                             Layout.rightMargin: 8
                                                             spacing: 4

                                                             Label {
                                                                 visible: root.playingGame
                                                                          && !root.localGameFinished

                                                                 text: qsTr("Move %1 — %2 to play")
                                                                           .arg(gameController.move_count + 1)
                                                                           .arg(gameController.move_count % 2 === 0
                                                                                ? qsTr("Black")
                                                                                : qsTr("White"))

                                                                 font.bold: true
                                                             }

                                                             ToolButton {
                                                                 visible: root.playingGame
                                                                          && !root.localGameFinished
                                                                 text: qsTr("Pass")

                                                                 onClicked: {
                                                                     if (gameController.playGamePass()) {
                                                                         boardPane.applyLoadedPosition()
                                                                     } else {
                                                                         console.warn(
                                                                                     gameController.error_message)
                                                                     }
                                                                 }
                                                             }

                                                             ToolButton {
                                                                 visible: root.playingGame
                                                                          && !root.localGameFinished
                                                                 text: qsTr("Undo")
                                                                 enabled: gameController.move_count > 0

                                                                 onClicked: {
                                                                     if (gameController.undoGameMove()) {
                                                                         boardPane.applyLoadedPosition()
                                                                     } else {
                                                                         console.warn(
                                                                                     gameController.error_message)
                                                                     }
                                                                 }
                                                             }

                                                             ToolButton {
                                                                 visible: root.playingGame
                                                                          && !root.localGameFinished
                                                                 text: qsTr("Resign")

                                                                 onClicked: {
                                                                     const result =
                                                                         gameController.resignGame()

                                                                     if (result.length > 0) {
                                                                         root.localGameResult = result
                                                                         root.localGameFinished = true
                                                                     } else {
                                                                         console.warn(
                                                                             gameController.error_message)
                                                                     }
                                                                 }
                                                             }

                                                             ToolButton {
                                                                 visible: root.playingGame
                                                                          && !root.localGameFinished
                                                                 text: qsTr("Finish Game")

                                                                 onClicked: finishGameDialog.open()
                                                             }

                                                             Item {
                                                                 visible: root.playingGame
                                                                          && root.localGameFinished

                                                                 implicitWidth:
                                                                     reviewPlayedGameButton.implicitWidth + 6
                                                                 implicitHeight:
                                                                     reviewPlayedGameButton.implicitHeight + 6

                                                                 Rectangle {
                                                                     anchors.fill: parent
                                                                     radius: 6
                                                                     color: Kirigami.Theme.highlightColor
                                                                     opacity: 0.45
                                                                 }

                                                                 Button {
                                                                     id: reviewPlayedGameButton

                                                                     anchors.centerIn: parent

                                                                     text: qsTr("Review game")
                                                                     highlighted: true

                                                                     onClicked: root.reviewPlayedGame()
                                                                 }
                                                             }

                                                             Item {
                                                                 visible: root.playingGame
                                                                          && root.localGameFinished

                                                                 implicitWidth:
                                                                     addToMyGamesButton.implicitWidth + 6
                                                                 implicitHeight:
                                                                     addToMyGamesButton.implicitHeight + 6

                                                                 Rectangle {
                                                                     anchors.fill: parent
                                                                     radius: 6
                                                                     color: Kirigami.Theme.highlightColor
                                                                     opacity: addToMyGamesButton.enabled ? 0.45 : 0.0
                                                                 }

                                                                 Button {
                                                                     id: addToMyGamesButton

                                                                     anchors.centerIn: parent

                                                                     text: root.localGameAddedToMyGames
                                                                           ? qsTr("Added to My Games")
                                                                           : qsTr("Add to My Games")

                                                                     enabled: !root.localGameAddedToMyGames
                                                                     highlighted: !root.localGameAddedToMyGames

                                                                     onClicked:
                                                                         root.addCurrentPlayedGameToMyGames()
                                                                 }
                                                             }

                                                             Item {
                                                                 visible: root.playingGame
                                                                          && root.localGameFinished

                                                                 implicitWidth:
                                                                     savePlayedGameSgfButton.implicitWidth + 6
                                                                 implicitHeight:
                                                                     savePlayedGameSgfButton.implicitHeight + 6

                                                                 Rectangle {
                                                                     anchors.fill: parent
                                                                     radius: 6
                                                                     color: Kirigami.Theme.highlightColor
                                                                     opacity: 0.45
                                                                 }

                                                                 Button {
                                                                     id: savePlayedGameSgfButton

                                                                     anchors.centerIn: parent

                                                                     text: qsTr("Save SGF…")
                                                                     highlighted: true

                                                                     onClicked: root.openSaveSgfDialog()
                                                                 }
                                                             }

                                                             Button {
                                                                 visible: !root.playingGame
                                                                          && !gameList.searchHasRun
                                                                 text: qsTr("Select Search Area")
                                                                 checkable: true

                                                                 ToolTip.visible: hovered
                                                                 ToolTip.text: qsTr(
                                                                     "Drag around the complete context to match. "
                                                                     + "Only stones and board edges inside the blue "
                                                                     + "area are part of the search.")

                                                                     checked: boardPane.selectingPattern

                                                                 onToggled: {
                                                                     boardPane.selectingPattern = checked

                                                                     if (checked) {
                                                                         boardPane.clearMatchNavigation()
                                                                         gameList.clearSearchResults()
                                                                         goBoard.hoverValid = false
                                                                     }
                                                                 }
                                                             }

                                                             Button {
                                                                 visible: !root.playingGame
                                                                          && !gameList.searchHasRun
                                                                 text: qsTr("Clear Selection")
                                                                 enabled: goBoard.patternSelectionValid

                                                                 onClicked: boardPane.clearPatternSelection()
                                                             }

                                                             Button {
                                                                 visible: !root.playingGame
                                                                          && !gameList.searchHasRun
                                                                 text: qsTr("Search Database")

                                                                 enabled: goBoard.patternSelectionValid
                                                                          && boardPane.selectedGame !== null
                                                                          && gameList.databaseProjectPath.length > 0
                                                                          && !root.patternSearchBusy

                                                                 onClicked:
                                                                     boardPane.searchSelectedPattern(
                                                                         gameList.databaseProjectPath)
                                                             }

                                                             Button {
                                                                 visible: !root.playingGame
                                                                          && !gameList.searchHasRun
                                                                 text: qsTr("Search My Games")

                                                                 enabled: goBoard.patternSelectionValid
                                                                          && boardPane.selectedGame !== null
                                                                          && gameList.myGamesProjectPath.length > 0
                                                                          && !root.patternSearchBusy

                                                                 onClicked:
                                                                     boardPane.searchSelectedPattern(
                                                                         gameList.myGamesProjectPath)
                                                             }

                                                             ToolButton {
                                                                 visible: boardPane.investigatingSearch
                                                                          && gameList.continuationFilterActive
                                                                          && !boardPane.comparingContinuations
                                                                 text: qsTr("Clear filter")
                                                                 onClicked: gameList.clearContinuationFilter()
                                                             }

                                                             ToolButton {
                                                                 visible: boardPane.investigatingSearch
                                                                          && gameList.continuationCandidates.length >= 2

                                                                 text: boardPane.comparingContinuations
                                                                       ? qsTr("Cancel compare")
                                                                       : boardPane.showingContinuationComparison
                                                                         ? qsTr("Clear comparison")
                                                                         : qsTr("Compare")

                                                                 ToolTip.visible: hovered
                                                                 ToolTip.text: boardPane.comparingContinuations
                                                                               ? qsTr("Stop choosing continuations to compare")
                                                                               : boardPane.showingContinuationComparison
                                                                                 ? qsTr("Clear the continuation comparison")
                                                                                 : qsTr("Compare two professional continuations")

                                                                 onClicked: {
                                                                     if (boardPane.comparingContinuations) {
                                                                         boardPane.cancelContinuationComparison()
                                                                     } else if (boardPane.showingContinuationComparison) {
                                                                         gameList.comparisonCandidateA = null
                                                                         gameList.comparisonCandidateB = null
                                                                     } else {
                                                                         boardPane.beginContinuationComparison()
                                                                     }
                                                                 }
                                                             }

                                                             ToolButton {
                                                                 visible: !root.playingGame
                                                                          && boardPane.investigatingSearch
                                                                          && gameList.currentSearchProjectPath
                                                                             !== gameList.databaseProjectPath
                                                                 text:
                                                                     gameList.searchHasRunFor(
                                                                         gameList.databaseProjectPath)
                                                                     ? qsTr("Database Results")
                                                                     : qsTr("Search Database")

                                                                 enabled: gameList.databaseProjectPath.length > 0
                                                                          && !root.patternSearchBusy

                                                                 onClicked: {
                                                                     boardPane.rememberSearchReturn(
                                                                         gameList.databaseProjectPath)

                                                                     if (gameList.searchHasRunFor(
                                                                             gameList.databaseProjectPath)) {
                                                                         boardPane.showSamePatternResults(
                                                                             gameList.databaseProjectPath)
                                                                     } else {
                                                                         boardPane.searchSamePatternIn(
                                                                             gameList.databaseProjectPath)
                                                                     }
                                                                 }
                                                             }

                                                             ToolButton {
                                                                 visible: !root.playingGame
                                                                          && boardPane.investigatingSearch
                                                                          && gameList.currentSearchProjectPath
                                                                             !== gameList.myGamesProjectPath
                                                                 text:
                                                                     gameList.searchHasRunFor(
                                                                         gameList.myGamesProjectPath)
                                                                     ? qsTr("My Games Results")
                                                                     : qsTr("Search My Games")

                                                                 enabled: gameList.myGamesProjectPath.length > 0
                                                                          && !root.patternSearchBusy

                                                                 onClicked: {
                                                                     boardPane.rememberSearchReturn(
                                                                         gameList.myGamesProjectPath)

                                                                     if (gameList.searchHasRunFor(
                                                                             gameList.myGamesProjectPath)) {
                                                                         boardPane.showSamePatternResults(
                                                                             gameList.myGamesProjectPath)
                                                                     } else {
                                                                         boardPane.searchSamePatternIn(
                                                                             gameList.myGamesProjectPath)
                                                                     }
                                                                 }
                                                             }

                                                             Item {
                                                                 visible: {
                                                                     const summary =
                                                                         gameList.searchOutcomeSummary

                                                                     return root.josekiSearchUi === null
                                                                            && !root.playingGame
                                                                         && boardPane.investigatingSearch
                                                                         && summary !== null
                                                                         && gameList.nextMoveInPatternCount === 0
                                                                 }

                                                                 implicitWidth:
                                                                     adjustAreaButton.implicitWidth + 6
                                                                 implicitHeight:
                                                                     adjustAreaButton.implicitHeight + 6

                                                                 Rectangle {
                                                                     anchors.fill: parent
                                                                     radius: 6
                                                                     color: Kirigami.Theme.highlightColor
                                                                     opacity: 0.45
                                                                 }

                                                                 Button {
                                                                     id: adjustAreaButton

                                                                     anchors.centerIn: parent

                                                                     text: qsTr("Adjust area")
                                                                     highlighted: true

                                                                     ToolTip.visible: hovered
                                                                     ToolTip.text:
                                                                         qsTr("Resize the search area on the current position")

                                                                     onClicked:
                                                                         root.josekiSearchUi !== null
                                                                         ? root.adjustJosekiSearchArea()
                                                                         : boardPane.adjustSearchArea()
                                                                 }
                                                             }

                                                             ToolButton {
                                                                 visible: !root.playingGame
                                                                          && boardPane.canReturnInInvestigation
                                                                 text: qsTr("Back")

                                                                 ToolTip.visible: hovered
                                                                 ToolTip.text:
                                                                     qsTr("Return to the previous investigation step")

                                                                 onClicked:
                                                                     boardPane.returnToPreviousInvestigation()
                                                             }

                                                             ToolButton {
                                                                 visible: !root.playingGame
                                                                          && boardPane.investigatingSearch
                                                                 text: qsTr("Choose new area")

                                                                 onClicked: boardPane.beginNewSearch()
                                                             }

                                                             Item {
                                                                 Layout.fillWidth: true
                                                             }

                                                         }

                        Flow {
                            Layout.fillWidth: true
                            Layout.leftMargin: 8
                            Layout.rightMargin: 8
                            spacing: 6
                            visible: !root.playingGame && root.josekiSearchUi === null
                                && studyToolsTabs.currentIndex === 1
                                && boardPane.investigationMode === "pattern"
                                && goBoard.patternSelectionValid
                            Button {
                                text: qsTr("Search this position")
                                visible: gameList.searchHasRun || boardPane.previousMatchMessage.length > 0
                                enabled: !root.patternSearchBusy && !gameController.whole_game_busy
                                    && boardPane.repeatSearchProjectPath.length > 0
                                onClicked: boardPane.searchSelectedPattern(boardPane.repeatSearchProjectPath)
                                ToolTip.visible: hovered
                                ToolTip.text: qsTr("Search the displayed position in %1, keeping the selected area.")
                                    .arg(boardPane.repeatSearchDatabaseName)
                            }
                            Button {
                                text: qsTr("Find previous match")
                                enabled: !root.patternSearchBusy && !gameController.whole_game_busy
                                    && !boardPane.editingPosition && gameController.move_number > 0
                                    && boardPane.repeatSearchProjectPath.length > 0
                                onClicked: boardPane.findPreviousMatch()
                                ToolTip.visible: hovered
                                ToolTip.text: qsTr("Step back along this game line in %1, keeping the selected area. Stop at the first position with a match.")
                                    .arg(boardPane.repeatSearchDatabaseName)
                            }
                            Button {
                                text: qsTr("Cancel")
                                visible: boardPane.previousMatchActive
                                onClicked: boardPane.previousMatchRunner.cancel()
                            }
                            Button {
                                text: boardPane.previousMatchStart === null ? ""
                                    : qsTr("Return to move %1").arg(boardPane.previousMatchStart.move)
                                visible: boardPane.previousMatchStart !== null && !boardPane.previousMatchActive
                                enabled: !root.patternSearchBusy && !gameController.whole_game_busy
                                onClicked: {
                                    if (boardPane.restorePreviousMatchStart()) {
                                        boardPane.previousMatchStart = null
                                        boardPane.previousMatchMessage = ""
                                    } else {
                                        boardPane.previousMatchMessage = gameController.error_message
                                    }
                                }
                            }
                        }
                        Label {
                            Layout.fillWidth: true
                            Layout.leftMargin: 8
                            Layout.rightMargin: 8
                            wrapMode: Text.Wrap
                            visible: studyToolsTabs.currentIndex === 1
                                && boardPane.investigationMode === "pattern"
                                && boardPane.previousMatchMessage.length > 0
                            text: boardPane.previousMatchMessage
                        }
                        Label {
                            Layout.fillWidth: true
                            Layout.leftMargin: 8
                            Layout.rightMargin: 8
                            wrapMode: Text.Wrap
                            visible: studyToolsTabs.currentIndex === 1
                                && boardPane.investigationMode === "pattern"
                                && root.josekiSearchUi === null
                                && gameList.searchHasRun && !boardPane.previousMatchActive
                                && boardPane.searchSourceMoveNumber >= 0
                            text: (gameList.searchInProgress
                                ? qsTr("Searching move %1…") : qsTr("Results for move %1"))
                                    .arg(boardPane.searchSourceMoveNumber)
                                + " · " + boardPane.repeatSearchDatabaseName
                                + (boardPane.searchPositionChanged
                                    ? qsTr(" — board position has changed") : "")
                        }

                                                         RowLayout {
                                                             id: patternStatusRow

                                                             Layout.fillWidth: true
                                                             Layout.fillHeight: false
                                                             Layout.preferredHeight: implicitHeight
                                                             Layout.maximumHeight: implicitHeight
                                                             visible:
                                                                 !root.playingGame
                                                                 && (
                                                                     (studyToolsTabs.currentIndex === 1
                                                                         && boardPane.investigationMode
                                                                            === "pattern"
                                                                         && boardPane.investigatingSearch
                                                                         && gameList.searchOutcomeText.length > 0)
                                                                     || (studyToolsTabs.currentIndex === 1
                                                                         && boardPane.investigationMode
                                                                            === "pattern"
                                                                         && goBoard.patternSelectionValid
                                                                         && !gameList.searchHasRun)
                                                                     || (boardPane.editingPosition
                                                                         && boardPane.editTool
                                                                            === "alternate")
                                                                 )
                                                             Layout.leftMargin: 8
                                                             Layout.rightMargin: 8
                                                             spacing: 4

                                                             Label {
                                                                 visible:
                                                                     boardPane.investigationMode === "pattern"
                                                                     && goBoard.patternSelectionValid
                                                                     && !gameList.searchHasRun

                                                                 text: boardPane.patternContextText()
                                                                 color: "#194bb4"
                                                                 font.bold: true

                                                                 ToolTip.visible:
                                                                     contextMouse.containsMouse
                                                                 ToolTip.text: qsTr(
                                                                     "Only stones and board edges inside the "
                                                                     + "selected blue area are matched. "
                                                                     + "Move the selection to the edge of the "
                                                                     + "board when the side or corner is part "
                                                                     + "of the pattern.")

                                                                 MouseArea {
                                                                     id: contextMouse
                                                                     anchors.fill: parent
                                                                     hoverEnabled: true
                                                                     acceptedButtons: Qt.NoButton
                                                                 }
                                                             }

                                                             Item {
                                                                 Layout.fillWidth: true
                                                             }

                                                             RowLayout {
                                                                 visible:
                                                                     boardPane.investigationMode === "pattern"
                                                                     && boardPane.investigatingSearch
                                                                     && gameList.searchOutcomeText.length > 0

                                                                 spacing: Kirigami.Units.largeSpacing * 2

                                                                 Label {
                                                                     visible: {
                                                                         const summary =
                                                                             gameList.searchOutcomeSummary

                                                                         return summary !== null
                                                                             && Number(summary.games) > 0
                                                                             && gameList.nextMoveInPatternCount === 0
                                                                     }

                                                                     text:
                                                                         qsTr("No immediate continuation")
                                                                     color: "#287d78"
                                                                     font.bold: true
                                                                 }

                                                                 Label {
                                                                     visible:
                                                                         goBoard.continuationPoints !== null
                                                                         && goBoard.continuationPoints.length > 0
                                                                         && (boardPane.comparingContinuations
                                                                             || gameList.continuationFilterActive
                                                                             || gameList.nextMoveInPatternCount > 0)

                                                                     text: {
                                                                         if (boardPane.comparingContinuations) {
                                                                             if (boardPane.comparisonStep === "A")
                                                                                 return qsTr("● Choose A")

                                                                             if (gameList.comparisonCandidateA
                                                                                     !== null) {
                                                                                 return qsTr("A %1 · ● Choose B")
                                                                                     .arg(
                                                                                         gameList
                                                                                             .comparisonCandidateA
                                                                                             .coordinate)
                                                                             }

                                                                             return qsTr("● Choose B")
                                                                         }

                                                                         if (gameList.continuationFilterActive) {
                                                                             return qsTr("● %1")
                                                                                 .arg(
                                                                                     gameList.goCoordinate(
                                                                                         gameList
                                                                                             .selectedContinuationX,
                                                                                         gameList
                                                                                             .selectedContinuationCoreY))
                                                                         }

                                                                         return qsTr("● Choose a continuation")
                                                                     }

                                                                     color: "#7d1e16"
                                                                     font.bold: true
                                                                 }

                                                                 Label {
                                                                     text: gameList.searchOutcomeText
                                                                     font.bold: true
                                                                 }
                                                             }

                                                             Item {
                                                                 Layout.fillWidth: true
                                                             }




                                                             Label {
                                                                 visible: !root.playingGame

                                                                 text: {
                                                                     if (boardPane.investigationMode === "pattern"
                                                                             && boardPane.selectingPattern)
                                                                         return qsTr("Drag over the board")

                                                                     if (boardPane.editingPosition
                                                                             && boardPane.editTool === "alternate") {
                                                                         return qsTr("Next: %1")
                                                                             .arg(
                                                                                 boardPane.alternateEditColour
                                                                                     === "black"
                                                                                 ? qsTr("Black")
                                                                                 : qsTr("White"))
                                                                     }

                                                                     return ""
                                                                 }

                                                                 opacity: 0.75
                                                             }
                                                         }

                                        Frame {
                                            id: inlinePatternResults
                                            visible: root.navigationTrial
                                                     && !root.playingGame
                                                     && studyToolsTabs.currentIndex === 1
                                                     && boardPane.investigationMode === "pattern"
                                                     && (gameList.searchHasRun || gameList.searchInProgress)
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            Layout.minimumHeight: 100
                                            Layout.leftMargin: 8
                                            Layout.rightMargin: 8
                                            padding: 0
                                            background: Rectangle { color: inlinePatternResults.palette.base }
                                            contentItem: ColumnLayout {
                                                id: inlinePatternResultsContent
                                                spacing: 0
                                            }
                                        }

                                                         Frame {
                                                             id: katagoPanel

                                                             Layout.fillWidth: true
                                                             Layout.leftMargin: 8
                                                             Layout.rightMargin: 8

                                                             visible: !root.playingGame
                                                                      && boardPane.selectedGame !== null
                                                                      && studyToolsTabs.currentIndex === 1
                                                                      && boardPane.investigationMode === "katago"

                                                             Layout.fillHeight: false
                                                             Layout.preferredHeight: implicitHeight
                                                             Layout.maximumHeight: implicitHeight


                                                             readonly property bool idle: !gameController.katago_analysis_in_progress
                                                                 && !gameController.whole_game_busy
                                                             readonly property bool checkSaved: visible && idle && !root.wholeGameReviewActive
                                                             property int lookup: 0
                                                             property bool savedGame: false
                                                             property bool savedPosition: false

                                                             // Coalesce replay changes and discard replies from earlier nodes.
                                                             function refreshSaved() {
                                                                 lookup++
                                                                 savedGame = false
                                                                 savedPosition = false
                                                                 if (checkSaved) savedLookup.restart()
                                                                 else savedLookup.stop()
                                                             }
                                                             onCheckSavedChanged: refreshSaved()
                                                             Timer {
                                                                 id: savedLookup
                                                                 interval: 150
                                                                 onTriggered: gameController.checkSavedAnalysis(katagoPanel.lookup)
                                                             }
                                                             Connections {
                                                                 target: gameController
                                                                 enabled: katagoPanel.checkSaved
                                                                 function onMove_numberChanged() { katagoPanel.refreshSaved() }
                                                                 function onSgf_tree_current_nodeChanged() { katagoPanel.refreshSaved() }
                                                                 function onSgf_tree_jsonChanged() { katagoPanel.refreshSaved() }
                                                                 function onSavedAnalysisAvailable(request, game, position) {
                                                                     if (request !== katagoPanel.lookup) return
                                                                     katagoPanel.savedGame = game
                                                                     katagoPanel.savedPosition = position
                                                                 }
                                                             }

                                                             Connections {
                                                                 target: boardPane

                                                                 function onSelectedGameChanged() {
                                                                     katagoKomiField.text =
                                                                         gameController.komi.length > 0
                                                                         ? gameController.komi
                                                                         : "6.5"
                                                                 }
                                                             }

                                                             contentItem: ColumnLayout {
                                                                 spacing: 4

                                                                 Button {
                                                                     id: positionAnalysisButton
                                                                     text: qsTr("Analyse this position")
                                                                     enabled: katagoPanel.idle
                                                                     onClicked: root.openPositionReview(false)
                                                                 }
                                                                 Button {
                                                                     id: gameAnalysisButton
                                                                     text: qsTr("Analyse whole game")
                                                                     enabled: katagoPanel.idle
                                                                     onClicked: {
                                                                         root.openWholeGameReview(true)
                                                                         wholeGameReview.showSettings()
                                                                     }
                                                                 }
                                                                 Button {
                                                                     id: savedAnalysisButton
                                                                     visible: katagoPanel.savedGame
                                                                     text: qsTr("Open saved analysis")
                                                                     onClicked: root.openWholeGameReview()
                                                                 }
                                                                 Button {
                                                                     visible: katagoPanel.savedPosition
                                                                     text: qsTr("Open saved position analysis")
                                                                     onClicked: root.openPositionReview(true)
                                                                 }
                                                                 Button {
                                                                     id: analysisSettingsButton
                                                                     text: qsTr("Analysis settings")
                                                                     checkable: true
                                                                 }
                                                                 ColumnLayout {
                                                                     visible: analysisSettingsButton.checked
                                                                     Layout.fillWidth: true
                                                                     spacing: 4
                                                                     Label {
                                                                         Layout.fillWidth: true
                                                                         wrapMode: Text.Wrap
                                                                         text: qsTr("Position defaults. Check visits, komi and rules in either analysis panel before starting.")
                                                                     }
                                                                     Label {
                                                                         text: qsTr("Visit budget:")
                                                                     }

                                                                     SpinBox {
                                                                         id: katagoVisitBudgetSpinBox
                                                                         from: 10
                                                                         to: 100000
                                                                         stepSize: 50
                                                                         editable: true
                                                                         value: uiSettings.katagoVisitBudget
                                                                         enabled:
                                                                             !gameController
                                                                                 .katago_analysis_in_progress && !gameController.whole_game_busy

                                                                         onValueModified:
                                                                             uiSettings.katagoVisitBudget = value
                                                                     }

                                                                     Label {
                                                                         text: qsTr("Komi:")
                                                                     }

                                                                     TextField {
                                                                         id: katagoKomiField

                                                                         Layout.preferredWidth:
                                                                             Kirigami.Units.gridUnit * 4

                                                                         text:
                                                                             gameController.komi.length > 0
                                                                             ? gameController.komi
                                                                             : "6.5"

                                                                         enabled:
                                                                             !gameController
                                                                                 .katago_analysis_in_progress && !gameController.whole_game_busy

                                                                         inputMethodHints:
                                                                             Qt.ImhFormattedNumbersOnly
                                                                     }

                                                                     Label {
                                                                         visible: gameController.komi.length === 0
                                                                         text: qsTr("(assumed)")
                                                                         opacity: 0.7
                                                                     }

                                                                     Button {
                                                                         text: qsTr("Cancel")
                                                                         visible:
                                                                             gameController
                                                                                 .katago_analysis_in_progress

                                                                         onClicked:
                                                                             gameController.cancelKataGoAnalysis()
                                                                     }
                                                                 }

                                                                 Button {
                                                                     text: qsTr("Set up KataGo…")
                                                                     enabled: katagoPanel.idle
                                                                     onClicked: katagoSetupDialog.open()
                                                                 }
                                                             }
                                                         }
                                        RowLayout {
                                            id: studyDisplayControls

                                            visible:
                                                !root.playingGame
                                                && boardPane.selectedGame !== null
                                                && !boardPane.editingPosition
                                                && studyToolsTabs.currentIndex === 2

                                            Layout.fillWidth: true
                                            Layout.fillHeight: false
                                            Layout.preferredHeight: implicitHeight
                                            Layout.maximumHeight: implicitHeight
                                            Layout.leftMargin: 8
                                            Layout.rightMargin: 8
                                            spacing: 4

                                            Label {
                                                text: qsTr("Influence map:")
                                            }

                                            Button {
                                                text: qsTr("Influence")
                                                checkable: true
                                                checked: goBoard.influenceVisible
                                                highlighted: checked

                                                onToggled:
                                                    goBoard.influenceVisible = checked
                                            }




                                            Item {
                                                Layout.fillWidth: true
                                            }
                                        }

                                                                                TabBar {
                                            id: studyActionTabs
                                            visible:
                                                !root.playingGame
                                                && boardPane.selectedGame !== null
                                                && !boardPane.editingPosition
                                                && studyToolsTabs.currentIndex === 0
                                                && boardPane.sgfEditTool !== "move"

                                            Layout.alignment: Qt.AlignLeft
                                            Layout.leftMargin: 8
                                            Layout.rightMargin: 8
                                            Layout.preferredWidth: implicitWidth
                                            Layout.preferredHeight: visible ? implicitHeight : 0

                                            TabButton {
                                                text: qsTr("Annotate")
                                            }

                                            TabButton {
                                                text: qsTr("Edit")
                                            }

                                            onCurrentIndexChanged: {
                                                if (currentIndex !== 0)
                                                    boardPane.annotationTool = ""
                                            }
                                        }

RowLayout {
                                            id: studyMarkupControls

                                            visible:
                                                !root.playingGame
                                                && boardPane.selectedGame !== null
                                                && !boardPane.editingPosition
                                                && studyToolsTabs.currentIndex === 0
                                              && studyActionTabs.currentIndex === 0
                                              && boardPane.sgfEditTool !== "move"

                                            Layout.fillWidth: true
                                            Layout.fillHeight: false
                                            Layout.preferredHeight: implicitHeight
                                            Layout.maximumHeight: implicitHeight
                                            Layout.leftMargin: 8
                                            Layout.rightMargin: 8
                                            spacing: 4

                                            Label {
                                                text: qsTr("Tool:")
                                            }

                                            ComboBox {
                                                id: studyMarkupToolSelector

                                                Layout.preferredWidth:
                                                    Kirigami.Units.gridUnit * 9
                                                Layout.maximumWidth:
                                                    Kirigami.Units.gridUnit * 11

                                                model: [
                                                    { "text": qsTr("None"), "tool": "" },
                                                    { "text": qsTr("Cross"), "tool": "cross" },
                                                    { "text": qsTr("Triangle"), "tool": "triangle" },
                                                    { "text": qsTr("Circle"), "tool": "circle" },
                                                    { "text": qsTr("Square"), "tool": "square" },
                                                    { "text": qsTr("Letter"), "tool": "letter" },
                                                    { "text": qsTr("Number"), "tool": "number" },
                                                    { "text": qsTr("Label"), "tool": "label" }
                                                ]

                                                textRole: "text"

                                                currentIndex: {
                                                    for (let index = 0;
                                                         index < model.length;
                                                         ++index) {
                                                        if (model[index].tool
                                                                === boardPane.annotationTool) {
                                                            return index
                                                        }
                                                    }

                                                    return 0
                                                }

                                                onActivated: {
                                                    boardPane.annotationTool =
                                                        model[index].tool

                                                    if (model[index].tool.length > 0)
                                                        boardPane.sgfEditTool = ""
                                                }
                                            }

                                            Item {
                                                Layout.fillWidth: true
                                            }
                                        }



                                                                                ColumnLayout {
                                            id: studySgfEditControls

                                            visible:
                                                !root.playingGame
                                                && boardPane.selectedGame !== null
                                                && !boardPane.editingPosition
                                                && studyToolsTabs.currentIndex === 0

                                            Layout.fillWidth: true
                                            Layout.fillHeight: false
                                            Layout.preferredHeight: implicitHeight
                                            Layout.maximumHeight: implicitHeight
                                            Layout.leftMargin: 8
                                            Layout.rightMargin: 8
                                            spacing: 4

                                            Flow {
                                                visible: boardPane.sgfEditTool === "move"
                                                Layout.fillWidth: true
                                                spacing: 4

                                                Label {
                                                    text: qsTr("Playing variation")
                                                    font.bold: true
                                                    height: studyNextColour.height
                                                    verticalAlignment: Text.AlignVCenter
                                                }

                                                ComboBox {
                                                    id: studyNextColour
                                                    model: [qsTr("Next: automatic"), qsTr("Next: Black"), qsTr("Next: White")]
                                                    property string colour: currentIndex === 1 ? "black" : currentIndex === 2 ? "white" : "auto"
                                                    ToolTip.visible: hovered
                                                    ToolTip.text: qsTr("Choose the colour of the next move or pass. Subsequent moves alternate automatically.")
                                                }

                                                Button {
                                                    text: qsTr("Pass")

                                                    ToolTip.visible: hovered
                                                    ToolTip.text: qsTr(
                                                        "Add a pass as the next SGF continuation.")

                                                    onClicked: {
                                                        boardPane.annotationTool = ""

                                                        if (gameController.addStudyPass(studyNextColour.colour)) {
                                                            studyNextColour.currentIndex = 0
                                                            boardPane.applyLoadedPosition()
                                                        } else {
                                                            console.warn(gameController.error_message)
                                                        }
                                                    }
                                                }

                                            }

                                            Label {
                                                Layout.fillWidth: true
                                                visible: boardPane.sgfEditTool === "move"
                                                wrapMode: Text.WordWrap
                                                text: qsTr("Click the board to play. Back returns to the starting position and keeps the variation.")
                                            }

                                            Label {
                                                Layout.fillWidth: true
                                                visible: boardPane.sgfEditTool === "move"
                                                    && gameController.error_message.length > 0
                                                text: gameController.error_message
                                                color: Kirigami.Theme.negativeTextColor
                                                wrapMode: Text.WordWrap
                                            }

                                            RowLayout {
                                                visible: studyActionTabs.currentIndex === 1 && boardPane.sgfEditTool !== "move"
                                                Layout.fillWidth: true
                                                spacing: 4

                                                Button {
                                                    text: qsTr("Tree ▾")

                                                    ToolTip.visible: hovered
                                                    ToolTip.text: qsTr(
                                                        "Structural game-tree editing commands.")

                                                    onClicked: studyTreeEditMenu.open()

                                                    Menu {
                                                        id: studyTreeEditMenu

                                                        MenuItem {
                                                            text: qsTr("Insert node")

                                                            onTriggered: {
                                                                boardPane.annotationTool = ""
                                                                boardPane.sgfEditTool = ""

                                                                if (gameController.insertStudyNode()) {
                                                                    boardPane.applyLoadedPosition()
                                                                } else {
                                                                    console.warn(
                                                                        gameController.error_message)
                                                                }
                                                            }
                                                        }

                                                        MenuItem {
                                                            text: qsTr("Make main variation")
                                                            enabled:
                                                                gameController.studyMainVariationAvailable(
                                                                    gameController.sgf_tree_current_node)

                                                            onTriggered: {
                                                                boardPane.annotationTool = ""
                                                                boardPane.sgfEditTool = ""

                                                                if (gameController.makeStudyMainVariation()) {
                                                                    boardPane.applyLoadedPosition()
                                                                } else {
                                                                    console.warn(
                                                                        gameController.error_message)
                                                                }
                                                            }
                                                        }

                                                        MenuSeparator {}

                                                        MenuItem {
                                                            text: qsTr("Prune from here")
                                                            enabled:
                                                                gameController.sgf_tree_current_node > 0

                                                            onTriggered: {
                                                                boardPane.annotationTool = ""
                                                                boardPane.sgfEditTool = ""

                                                                if (gameController.deleteStudyFromHere()) {
                                                                    boardPane.applyLoadedPosition()
                                                                } else {
                                                                    console.warn(
                                                                        gameController.error_message)
                                                                }
                                                            }
                                                        }
                                                    }
                                                }

                                                Item {
                                                    Layout.fillWidth: true
                                                }
                                            }
                                            Button {
                                                visible: root.studyingMyGame
                                                text: qsTr("Remove from My Games…")
                                                onClicked: root.requestMyGameRemoval(boardPane.selectedGame)
                                            }
                                        }


                                        // closes the new gameDetailsFrame
                                        Item {
                                            id: studyBottomSpacer
                                            visible: !inlinePatternResults.visible
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                        }

                                        Flow {
                                            Layout.fillWidth: true
                                            spacing: Kirigami.Units.smallSpacing

                                            visible:
                                                boardPane.selectedGame !== null
                                                && !root.playingGame

                                            Button {
                                                text: qsTr("Undo")
                                                enabled: gameController.can_undo_study_edit

                                                ToolTip.visible: hovered
                                                ToolTip.text: qsTr(
                                                    "Undo the most recent edit made since this Study was opened.")

                                                onClicked: {
                                                    boardPane.annotationTool = ""
                                                    boardPane.sgfEditTool = ""

                                                    if (gameController.undoStudyEdit()) {
                                                        boardPane.applyLoadedPosition()
                                                    } else {
                                                        console.warn(gameController.error_message)
                                                    }
                                                }
                                            }

                                            Button {
                                                text: qsTr("Redo")
                                                enabled: gameController.can_redo_study_edit

                                                ToolTip.visible: hovered
                                                ToolTip.text: qsTr(
                                                    "Redo the most recently undone Study edit.")

                                                onClicked: {
                                                    boardPane.annotationTool = ""
                                                    boardPane.sgfEditTool = ""

                                                    if (gameController.redoStudyEdit()) {
                                                        boardPane.applyLoadedPosition()
                                                    } else {
                                                        console.warn(gameController.error_message)
                                                    }
                                                }
                                            }

                                            Button {
                                                objectName: "studySave"
                                                text: qsTr("Save study")
                                                ToolTip.visible: hovered
                                                ToolTip.text: qsTr("Keep this game and its variations in Saved studies. Saving again updates the same study.")
                                                visible: studyToolBar.visible
                                                enabled: studyToolBar.enabled
                                                onClicked: root.saveCurrentStudy()
                                            }
                                            Button {
                                                visible: !root.navigationTrial
                                                text: qsTr("Close study")
                                                highlighted: true

                                                ToolTip.visible: hovered
                                                ToolTip.text: qsTr(
                                                    "Study changes are saved automatically. "
                                                    + "Return to the Study Library.")

                                                onClicked: {
                                                    boardPane.annotationTool = ""
                                                    boardPane.sgfEditTool = ""
                                                    if (root.navigationTrial) root.trialHome()
                                                    else root.showStudyPaneMode("library")
                                                }
                                            }
                                        }
                    }

                    ColumnLayout {
                        spacing: Kirigami.Units.smallSpacing

                        RowLayout {
                            Layout.fillWidth: true

                            Label {
                                text: qsTr("Saved studies")
                                font.bold: true
                                font.pixelSize: 16
                            }

                            Item {
                                Layout.fillWidth: true
                            }

                            ToolButton {
                                text: qsTr("Refresh")

                                onClicked: {
                                    studyLibraryDialog.refreshEntries()
                                    studyLibraryEmbeddedList.currentIndex = -1
                                }
                            }
                        }

                        Label {
                            Layout.fillWidth: true

                            visible:
                                studyLibraryDialog.entries.length === 0

                            text:
                                gameController.error_message.length > 0
                                ? gameController.error_message
                                : qsTr("No saved Study documents yet.")

                            wrapMode: Text.WordWrap
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }

                        ListView {
                            id: studyLibraryEmbeddedList

                            Layout.fillWidth: true
                            Layout.fillHeight: true

                            visible:
                                studyLibraryDialog.entries.length > 0

                            clip: true
                            spacing: 1
                            model: studyLibraryDialog.entries
                            currentIndex: -1

                            delegate: ItemDelegate {
                                required property int index
                                required property var modelData

                                width: ListView.view.width

                                highlighted:
                                    studyLibraryEmbeddedList.currentIndex
                                    === index

                                onClicked:
                                    studyLibraryEmbeddedList.currentIndex =
                                        index

                                contentItem: ColumnLayout {
                                    spacing: 2

                                    Label {
                                        Layout.fillWidth: true
                                        text: modelData.title
                                        font.bold: true
                                        elide: Text.ElideRight
                                    }

                                    Label {
                                        Layout.fillWidth: true

                                        text:
                                            studyLibraryDialog.details(
                                                modelData)

                                        opacity: 0.72
                                        elide: Text.ElideRight
                                    }
                                }
                            }

                            ScrollBar.vertical: ScrollBar {}
                        }

                        RowLayout {
                            Layout.fillWidth: true

                            Button {
                                text: qsTr("Delete…")

                                enabled:
                                    studyLibraryEmbeddedList.currentIndex >= 0

                                onClicked: {
                                    const index =
                                        studyLibraryEmbeddedList.currentIndex

                                    if (index < 0
                                            || index
                                               >= studyLibraryDialog
                                                   .entries.length) {
                                        return
                                    }

                                    studyLibraryDialog.pendingDeleteEntry =
                                        studyLibraryDialog.entries[index]

                                    studyLibraryDeleteDialog.open()
                                }
                            }

                            Item {
                                Layout.fillWidth: true
                            }

                            Button {
                                text: qsTr("Open")
                                highlighted: true

                                enabled:
                                    studyLibraryEmbeddedList.currentIndex >= 0

                                onClicked: {
                                    const index =
                                        studyLibraryEmbeddedList.currentIndex

                                    if (index < 0
                                            || index
                                               >= studyLibraryDialog
                                                   .entries.length) {
                                        return
                                    }

                                    const entry =
                                        studyLibraryDialog.entries[index]

                                    root.openStudySgfPath(
                                        entry.path,
                                        entry.title,
                                        qsTr("Study Library"))
                                }
                            }
                        }
                    }

                    ColumnLayout {
                        spacing: Kirigami.Units.smallSpacing

                        RowLayout {
                            Layout.fillWidth: true

                            Label {
                                text: qsTr("OGS Joseki Explorer")
                                font.bold: true
                                font.pixelSize: 16
                            }

                            Item {
                                Layout.fillWidth: true
                            }

                            BusyIndicator {
                                running: josekiModel.loading
                                visible: running
                                implicitWidth:
                                    Kirigami.Units.gridUnit * 1.5
                                implicitHeight: implicitWidth
                            }
                        }

                        Flow {
                            Layout.fillWidth: true
                            spacing: 4
                            enabled: !josekiModel.loading && josekiModel.study_sgf_path.length > 0
                                     && !root.patternSearchBusy && !gameController.whole_game_busy
                            Button { text: qsTr("Pattern search"); onClicked: root.beginJosekiPatternSearch() }
                            Button { text: qsTr("KataGo"); onClicked: root.beginJosekiPatternSearch(true) }
                            Button {
                                text: qsTr("Influence")
                                checkable: true
                                checked: goBoard.influenceVisible
                                onClicked: goBoard.influenceVisible = !goBoard.influenceVisible
                            }
                        }

                        Label {
                            Layout.fillWidth: true
                            visible: josekiModel.status_message.length > 0

                            text: josekiModel.status_message
                            opacity: 0.65
                            elide: Text.ElideRight
                        }

                        Label {
                            Layout.fillWidth: true
                            visible: josekiModel.error_message.length > 0

                            text: josekiModel.error_message
                            wrapMode: Text.WordWrap
                        }

                        Frame {
                            Layout.fillWidth: true
                            visible:
                                josekiModel.node_id.length > 0
                                && !josekiModel.loading

                            contentItem: ColumnLayout {
                                spacing: 3

                                Label {
                                    Layout.fillWidth: true

                                    text: josekiModel.node_id === "root"
                                          ? qsTr("Root position")
                                          : qsTr("Position %1")
                                                .arg(josekiModel.node_id)

                                    font.bold: true
                                }

                                Label {
                                    Layout.fillWidth: true
                                    visible:
                                        josekiModel.category.length > 0

                                    text: qsTr("Last move: %1")
                                          .arg(josekiModel.category)

                                    opacity: 0.75
                                }

                                Label {
                                    Layout.fillWidth: true
                                    visible:
                                        josekiModel.tags_text.length > 0

                                    text: josekiModel.tags_text
                                    wrapMode: Text.WordWrap
                                    opacity: 0.75
                                }

                                Label {
                                    Layout.fillWidth: true
                                    visible:
                                        josekiModel.source_description
                                            .length > 0

                                    text: qsTr("Source: %1")
                                          .arg(
                                              josekiModel
                                                  .source_description)

                                    wrapMode: Text.WordWrap
                                    opacity: 0.75
                                }

                                Label {
                                    Layout.fillWidth: true
                                    visible:
                                        text.length > 0

                                    text: {
                                        const description = root.localJosekiText(
                                            josekiModel.description, true)
                                        if (description.indexOf("bermuda://joseki-search") >= 0)
                                            return description
                                        return description + "\n\n["
                                            + qsTr("Professional games involving this position")
                                            + "](bermuda://joseki-search)"
                                    }
                                    textFormat: Text.MarkdownText
                                    wrapMode: Text.WordWrap

                                    onLinkActivated:
                                        function(link) {
                                            root.openJosekiDescriptionLink(link)
                                        }
                                }
                            }
                        }


                        Item {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                        }

                        RowLayout {
                            Layout.fillWidth: true

                            Button {
                                text: qsTr("Back")
                                enabled:
                                    !josekiModel.loading
                                    && josekiModel
                                           .parent_node_id.length > 0

                                onClicked: josekiModel.goBack()
                            }

                            Button {
                                text: qsTr("Root")
                                enabled:
                                    !josekiModel.loading
                                    && josekiModel.node_id !== "root"

                                onClicked:
                                    josekiModel.loadPosition("root")
                            }

                            Button {
                                text: qsTr("Refresh")
                                enabled: !josekiModel.loading
                                onClicked: josekiModel.refresh()
                            }

                            Item {
                                Layout.fillWidth: true
                            }
                        }


                        RowLayout {
                            Layout.fillWidth: true

                            Button {
                                text: qsTr("View on OGS")

                                enabled:
                                    josekiModel.node_id.length > 0

                                onClicked: {
                                    const suffix =
                                        josekiModel.node_id === "root"
                                        ? ""
                                        : "/" + josekiModel.node_id

                                    Qt.openUrlExternally(
                                        "https://online-go.com/joseki"
                                        + suffix)
                                }
                            }

                            Item {
                                Layout.fillWidth: true
                            }

                            Button {
                                text: qsTr("Study this position")
                                highlighted: true

                                enabled:
                                    !josekiModel.loading
                                    && josekiModel
                                           .study_sgf_path.length > 0

                                onClicked:
                                    root.studyCurrentJosekiPosition()
                            }
                        }
                    }
                }
            }
            } // ScrollView
        }

        Pane {
            id: boardPane
            enabled: !root.navigationHomeVisible

            visible: true

            property var selectedGame: null
            property var studyPlayerRanks: ({})
            onSelectedGameChanged: {
                root.studySaveMessage = ""
                sgfEditTool = ""
            }


            property string annotationTool: ""
            property string sgfEditTool: ""
            property int pendingStudyLabelX: -1
            property int pendingStudyLabelY: -1

            function patternContextText() {
                if (!goBoard.patternSelectionValid)
                    return ""

                const left =
                    Math.min(
                        goBoard.patternStartX,
                        goBoard.patternEndX)
                const right =
                    Math.max(
                        goBoard.patternStartX,
                        goBoard.patternEndX)
                const top =
                    Math.min(
                        goBoard.patternStartY,
                        goBoard.patternEndY)
                const bottom =
                    Math.max(
                        goBoard.patternStartY,
                        goBoard.patternEndY)

                const includesLeft = left === 0
                const includesRight =
                    right === goBoard.boardSize - 1
                const includesTop = top === 0
                const includesBottom =
                    bottom === goBoard.boardSize - 1

                const edgeCount =
                    (includesLeft ? 1 : 0)
                    + (includesRight ? 1 : 0)
                    + (includesTop ? 1 : 0)
                    + (includesBottom ? 1 : 0)

                const includesCorner =
                    (includesLeft
                     && (includesTop || includesBottom))
                    || (includesRight
                        && (includesTop || includesBottom))

                if (includesCorner)
                    return qsTr("Search context: corner")

                if (edgeCount === 1)
                    return qsTr("Search context: side")

                if (edgeCount === 0)
                    return qsTr("Search context: no board edge")

                return qsTr("Search context: %1 board edges")
                    .arg(edgeCount)
            }

            function toggleAnnotationTool(tool) {
                annotationTool =
                    annotationTool === tool ? "" : tool
            }

            function sourceBoardMarkup() {
                try {
                    return JSON.parse(
                        gameController.studyBoardMarkupJson(
                            gameController.move_number))
                } catch (error) {
                    console.warn(
                        "Could not parse Study board markup:",
                        error)
                    return []
                }
            }

            function refreshBoardMarkup() {
                goBoard.markup = sourceBoardMarkup()
            }

            function annotatePoint(x, y) {
                const tool = annotationTool

                if (tool.length === 0)
                    return false

                if (tool === "label") {
                    pendingStudyLabelX = x
                    pendingStudyLabelY = y
                    studyLabelField.text = ""
                    studyLabelDialog.open()
                    return true
                }

                let text = ""

                if (tool === "number") {
                    const moveNumber =
                        gameController.stoneMoveNumber(
                            gameController.move_number,
                            x,
                            y)

                    if (moveNumber < 0)
                        return false

                    text = String(moveNumber)
                }

                if (!gameController.setStudyAnnotation(
                        gameController.move_number,
                        x,
                        y,
                        tool,
                        text)) {
                    console.warn(gameController.error_message)
                    return false
                }

                refreshBoardMarkup()
                return true
            }

            function commitPendingStudyLabel(text) {
                const label = text.trim()

                if (label.length === 0) {
                    cancelPendingStudyLabel()
                    return
                }

                if (pendingStudyLabelX < 0
                        || pendingStudyLabelY < 0) {
                    return
                }

                if (!gameController.setStudyAnnotation(
                        gameController.move_number,
                        pendingStudyLabelX,
                        pendingStudyLabelY,
                        "label",
                        label)) {
                    console.warn(gameController.error_message)
                    return
                }

                pendingStudyLabelX = -1
                pendingStudyLabelY = -1

                refreshBoardMarkup()
            }

            function cancelPendingStudyLabel() {
                pendingStudyLabelX = -1
                pendingStudyLabelY = -1
            }

            function searchSelectedPattern(destinationProjectPath, walkingBack, includeHandicap, reusePattern) {
                if (root.studyPaneMode === "joseki")
                    return false
                if (destinationProjectPath.length === 0
                        || !goBoard.patternSelectionValid
                        || gameList.searchInProgress
                        || (previousMatchActive && !walkingBack))
                    return false
                if (!walkingBack && !reusePattern)
                    forgetPreviousMatch()
                lastPatternProjectPath = destinationProjectPath

                investigationMode = "pattern"

                if (!boardPane.investigatingSearch)
                    previousSearchProjectPath = ""

                if (!boardPane.beginSearchSession())
                    return false

                /*
                 * Capture every query input while the source workspace is
                 * still active. Showing Pattern results must not alter them.
                 */
                const resultsBelongToStudy =
                    root.studyWorkspaceActive

                const boardSize =
                    gameController.board_size

                const stonesJson =
                    gameController.stones_json

                const left =
                    boardPane.patternLeft

                const width =
                    boardPane.patternRight
                    - left + 1

                const height =
                    boardPane.patternBottom
                    - boardPane.patternTop + 1

                // The legacy API calls the minimum stored row "bottom".
                // Stored SGF rows and QML rows both start at the top.
                const bottom = boardPane.patternTop

                goBoard.continuationPoints = []
                selectingPattern = false
                clearMatchNavigation()
                // A new position invalidates cached results in both databases.
                // Switching databases for the same query keeps its other results.
                if (!reusePattern) {
                    gameList.clearSearchResults()
                    previousSearchProjectPath = ""
                }

                const started = gameList.searchProject(
                    destinationProjectPath,
                    boardSize,
                    stonesJson,
                    left,
                    bottom,
                    width,
                    height,
                    includeHandicap === undefined ? root.includeHandicapGames : includeHandicap)

                root.patternResultsWorkspaceIsStudy =
                    resultsBelongToStudy

                root.showPatternResults()

                return started
            }

            function showSamePatternResults(
                    destinationProjectPath) {
                if (!gameList.searchHasRunFor(destinationProjectPath))
                    return false

                const left = gameList.searchPatternLeft
                const bottom = gameList.searchPatternBottom
                const width = gameList.searchPatternWidth
                const height = gameList.searchPatternHeight

                const sourceGame = boardPane.searchSourceGame
                const sourceEditing =
                    boardPane.searchSourceEditingPosition
                const sourceTransform =
                    boardPane.searchSourceViewTransform

                /*
                 * restoreSearchSource consumes the backend snapshot.
                 * Recreate it immediately so Database Results / My Games
                 * Results can be switched repeatedly.
                 */
                if (!gameController.restoreSearchSource()) {
                    console.warn(gameController.error_message)
                    return false
                }

                boardPane.selectedGame = sourceGame
                boardPane.editingPosition = sourceEditing
                boardPane.applyLoadedPosition()

                if (sourceTransform !== null)
                    goBoard.setViewTransform(sourceTransform)

                boardPane.clearMatchNavigation()

                boardPane.patternLeft = left
                boardPane.patternRight = left + width - 1
                boardPane.patternTop = bottom
                boardPane.patternBottom = bottom + height - 1

                goBoard.setPatternSelection(
                    boardPane.patternLeft,
                    boardPane.patternTop,
                    boardPane.patternRight,
                    boardPane.patternBottom)

                if (!gameController.snapshotSearchSource()) {
                    console.warn(gameController.error_message)
                    return false
                }

                root.showPatternResults()

                return gameList.showSearchResults(
                    destinationProjectPath)
            }

            function searchSamePatternIn(destinationProjectPath) {
                if (!boardPane.investigatingSearch
                        || destinationProjectPath.length === 0) {
                    return false
                }

                /*
                 * A selected search result moves the blue rectangle to that
                 * occurrence. Reuse the geometry of the original query,
                 * rather than the geometry of whichever match is visible.
                 */
                const left = gameList.searchPatternLeft
                const bottom = gameList.searchPatternBottom
                const width = gameList.searchPatternWidth
                const height = gameList.searchPatternHeight

                const sourceGame = boardPane.searchSourceGame
                const sourceEditing =
                    boardPane.searchSourceEditingPosition
                const sourceTransform =
                    boardPane.searchSourceViewTransform

                if (!gameController.restoreSearchSource()) {
                    console.warn(gameController.error_message)
                    return false
                }

                boardPane.selectedGame = sourceGame
                boardPane.editingPosition = sourceEditing
                boardPane.applyLoadedPosition()

                if (sourceTransform !== null)
                    goBoard.setViewTransform(sourceTransform)

                boardPane.clearMatchNavigation()

                boardPane.patternLeft = left
                boardPane.patternRight = left + width - 1
                boardPane.patternTop = bottom
                boardPane.patternBottom = bottom + height - 1

                goBoard.setPatternSelection(
                    boardPane.patternLeft,
                    boardPane.patternTop,
                    boardPane.patternRight,
                    boardPane.patternBottom)

                return boardPane.searchSelectedPattern(
                    destinationProjectPath, false, undefined, true)
            }

            property bool editingPosition: false

            property string editTool: "black"
            property string alternateEditColour: "black"
            property bool selectingPattern: false

            onSelectingPatternChanged: {
                if (selectingPattern)
                    investigationMode = "pattern"
            }

            property int patternLeft: -1
            property int patternTop: -1
            property int patternRight: -1
            property int patternBottom: -1

            property var matchOccurrences: []
            property int matchIndex: -1
            property int matchWidth: 0
            property int matchHeight: 0
            property bool showingMatchPosition: false

            property var searchSourceGame: null
            property bool searchSourceEditingPosition: false
            property var searchSourceViewTransform: null
            property string previousSearchProjectPath: ""
            property int searchSourceMoveNumber: -1
            property string searchSourceStonesJson: ""
            readonly property bool searchPositionChanged:
                selectedGame !== searchSourceGame
                || gameController.move_number !== searchSourceMoveNumber
                || gameController.stones_json !== searchSourceStonesJson

            property bool previousMatchActive: false
            property var previousMatchRunner: null
            property var previousMatchStart: null
            property string previousMatchMessage: ""
            property string lastPatternProjectPath: ""
            readonly property string repeatSearchProjectPath:
                gameList.currentSearchProjectPath.length > 0
                ? gameList.currentSearchProjectPath
                : lastPatternProjectPath.length > 0 ? lastPatternProjectPath : gameList.projectPath

            readonly property string repeatSearchDatabaseName:
                repeatSearchProjectPath === gameList.myGamesProjectPath
                ? qsTr("My games") : qsTr("Professional games")

            Connections {
                target: gameList
                function onSearchInProgressChanged() {
                    if (gameList.searchInProgress || !boardPane.previousMatchActive)
                        return
                    const runner = boardPane.previousMatchRunner
                    const found = gameList.searchModel.matching_games > 0
                    const cancelled = gameList.searchModel.search_cancelled
                    const error = gameList.searchErrorMessage
                    // Let the model finish publishing before clearing results
                    // or moving to another position.
                    Qt.callLater(function() {
                        if (runner !== null && runner === boardPane.previousMatchRunner)
                            runner.complete(found, cancelled, error)
                    })
                }
            }

            function forgetPreviousMatch() {
                previousMatchRunner = null
                previousMatchStart = null
                previousMatchMessage = ""
            }

            function restorePreviousMatchStart() {
                const start = previousMatchStart
                if (start === null || !gameController.restoreSearchSource())
                    return false
                // Keep the found position available to Return to source.
                if (!gameController.snapshotSearchSource())
                    return false
                selectedGame = start.game
                editingPosition = start.editing
                const restored = start.node >= 0
                    ? gameController.showSgfNode(start.node)
                    : gameController.showPosition(start.move)
                applyLoadedPosition()
                clearMatchNavigation()
                goBoard.setViewTransform(start.transform)
                patternLeft = start.left
                patternTop = start.top
                patternRight = start.right
                patternBottom = start.bottom
                goBoard.setPatternSelection(patternLeft, patternTop, patternRight, patternBottom)
                return restored
            }

            function findPreviousMatch() {
                if (root.patternSearchBusy || editingPosition
                        || gameController.move_number <= 0
                        || !goBoard.patternSelectionValid
                        || repeatSearchProjectPath.length === 0)
                    return false
                if (!beginSearchSession())
                    return false

                const start = {
                    move: gameController.move_number,
                    node: gameController.sgf_tree_current_node,
                    game: selectedGame, editing: editingPosition,
                    transform: goBoard.currentViewTransform(),
                    left: patternLeft, top: patternTop,
                    right: patternRight, bottom: patternBottom,
                    project: repeatSearchProjectPath,
                    includeHandicap: root.includeHandicapGames
                }
                previousMatchStart = start
                previousMatchActive = true
                selectingPattern = false
                previousMatchMessage = qsTr("Looking before move %1…").arg(start.move)
                previousMatchRunner = PreviousMatch.create({
                    later: function(step) { Qt.callLater(step) },
                    position: function(move) {
                        if (!gameController.showPosition(move))
                            throw new Error(gameController.error_message)
                        boardPane.applyLoadedPosition()
                        boardPane.clearMatchNavigation()
                        boardPane.previousMatchMessage =
                            qsTr("Looking for a previous match — move %1 (started at %2)")
                                .arg(move).arg(start.move)
                        return PreviousMatch.fingerprint(gameController.stones_json,
                            start.left, start.top, start.right, start.bottom)
                    },
                    search: function() {
                        return boardPane.searchSelectedPattern(start.project, true, start.includeHandicap)
                    },
                    error: function() { return gameList.searchErrorMessage || gameController.error_message },
                    cancelSearch: function() { gameList.searchModel.cancelSearch() },
                    finished: function(reason, move, error) {
                        boardPane.previousMatchActive = false
                        if (reason === "found") {
                            boardPane.previousMatchMessage =
                                qsTr("Previous match found at move %1.").arg(move)
                            gameList.showSourceContinuationMap()
                        } else {
                            const restored = boardPane.restorePreviousMatchStart()
                            gameList.clearSearchResults()
                            boardPane.previousMatchMessage = reason === "cancelled"
                                ? qsTr("Search cancelled.")
                                : reason === "exhausted"
                                  ? qsTr("No earlier match found.")
                                  : qsTr("Search failed: %1").arg(error)
                            boardPane.previousMatchMessage += restored
                                ? qsTr(" Returned to move %1.").arg(start.move)
                                : qsTr(" Could not restore the starting position: %1").arg(gameController.error_message)
                            if (restored) boardPane.previousMatchStart = null
                        }
                    }
                })
                return previousMatchRunner.start(start.move)
            }

            property bool comparingContinuations: false
            property string comparisonStep: "A"

            /*
             * The user explicitly chooses which evidence source owns the
             * investigation area.  The empty string is ordinary game review.
             */
            property string investigationMode: ""

            /*
             * Pattern Search and KataGo share one stable-height
             * investigation slot so switching modes does not resize
             * the goban.
             */
            readonly property real investigationBodyHeight:
                Kirigami.Units.gridUnit * 3

            readonly property bool investigatingSearch:
                gameList.searchHasRun && !root.patternSearchBusy

            readonly property bool showingContinuationComparison:
                gameList.comparisonCandidateA !== null
                && gameList.comparisonCandidateB !== null

            function beginSearchSession() {
                if (!gameController.snapshotSearchSource()) {
                    console.warn(gameController.error_message)
                    return false
                }

                searchSourceGame = selectedGame
                searchSourceMoveNumber = gameController.move_number
                searchSourceStonesJson = gameController.stones_json
                searchSourceEditingPosition = editingPosition
                searchSourceViewTransform =
                    goBoard.currentViewTransform()
                return true
            }

            function rememberSearchReturn(destinationProjectPath) {
                const currentProjectPath =
                    gameList.currentSearchProjectPath

                if (currentProjectPath.length > 0
                        && currentProjectPath
                           !== destinationProjectPath) {
                    previousSearchProjectPath =
                        currentProjectPath
                }
            }

            readonly property bool canReturnInInvestigation:
                investigatingSearch
                && (comparingContinuations
                    || gameList.continuationFilterActive
                    || showingContinuationComparison
                    || (selectedGame !== null
                        && selectedGame.fromSearchResults === true)
                    || (previousSearchProjectPath.length > 0
                        && gameList.searchHasRunFor(
                            previousSearchProjectPath)))

            function returnToPreviousInvestigation() {
                /*
                 * Back undoes the current investigative step while
                 * preserving the pattern-search session.
                 */

                if (comparingContinuations) {
                    cancelContinuationComparison()
                    return true
                }

                /*
                 * A comparison's "Show games" route produces a
                 * continuation filter.  Clear that first so the
                 * comparison itself remains available.
                 */
                if (gameList.continuationFilterActive) {
                    gameList.clearContinuationFilter()
                    return true
                }

                if (showingContinuationComparison) {
                    gameList.comparisonCandidateA = null
                    gameList.comparisonCandidateB = null
                    return true
                }

                /*
                 * A selected search-result game is one level below
                 * the result overview.  Restore that overview without
                 * abandoning the search pattern.
                 */
                if (selectedGame !== null
                        && selectedGame.fromSearchResults === true) {
                    return boardPane.showSamePatternResults(
                        gameList.currentSearchProjectPath)
                }

                /*
                 * Finally handle a switch between Database and My
                 * Games evidence for the same pattern.
                 */
                const previousProjectPath =
                    previousSearchProjectPath

                if (previousProjectPath.length === 0
                        || !gameList.searchHasRunFor(
                            previousProjectPath)) {
                    return false
                }

                previousSearchProjectPath = ""

                return boardPane.showSamePatternResults(
                    previousProjectPath)
            }

            function beginContinuationComparison() {
                if (gameList.continuationCandidates.length < 2)
                    return

                if (gameList.continuationFilterActive)
                    gameList.clearContinuationFilter()

                gameList.comparisonCandidateA = null
                gameList.comparisonCandidateB = null

                comparingContinuations = true
                comparisonStep = "A"
            }

            function cancelContinuationComparison() {
                comparingContinuations = false
                comparisonStep = "A"
                gameList.comparisonCandidateA = null
                gameList.comparisonCandidateB = null
            }

            function chooseComparisonContinuation(boardX, coreY) {
                let candidate = null

                for (const current of gameList.continuationCandidates) {
                    if (current.x === boardX
                            && current.coreY === coreY) {
                        candidate = current
                        break
                    }
                }

                if (candidate === null)
                    return false

                if (comparisonStep === "A") {
                    gameList.selectComparisonCandidate("A", candidate)
                    comparisonStep = "B"
                    return true
                }

                if (gameList.sameContinuationCandidate(
                            gameList.comparisonCandidateA,
                            candidate)) {
                    return true
                }

                gameList.selectComparisonCandidate("B", candidate)

                comparingContinuations = false
                comparisonStep = "A"
                return true
            }

            function adjustSearchArea() {
                if (root.patternSearchBusy || !goBoard.patternSelectionValid)
                    return false
                forgetPreviousMatch()
                previousSearchProjectPath = ""
                investigationMode = "pattern"
                gameList.clearSearchResults()
                clearMatchNavigation()
                selectingPattern = true
                goBoard.hoverValid = false
                return true
            }

            function beginNewSearch() {
                // Choosing a new area belongs to the board on screen.
                // Return to source is a separate, explicit navigation action.
                forgetPreviousMatch()
                previousSearchProjectPath = ""
                investigationMode = "pattern"
                comparingContinuations = false
                comparisonStep = "A"
                gameList.clearSearchResults()
                resetPatternSelection()
                selectingPattern = true
            }

            function clearPatternSelection() {
                selectingPattern = false
                clearMatchNavigation()

                patternLeft = -1
                patternTop = -1
                patternRight = -1
                patternBottom = -1

                goBoard.clearPatternSelection()
            }

            function resetPatternSelection() {
                selectingPattern = false
                clearPatternSelection()
            }

            function clearContinuationMap() {
                showingMatchPosition = false
                comparingContinuations = false
                comparisonStep = "A"
                goBoard.continuationPoints = []
                goBoard.selectedContinuationX = -1
                goBoard.selectedContinuationY = -1
                gameList.clearContinuationCandidates()
            }

            function clearMatchNavigation() {
                matchOccurrences = []
                matchIndex = -1
                matchWidth = 0
                matchHeight = 0

                clearContinuationMap()
            }

            function matchSpanText(occurrence) {
                const firstMove = Number(occurrence.move)
                const lastMove = occurrence.lastMove === undefined
                    ? firstMove
                    : Number(occurrence.lastMove)
                const duration = occurrence.durationMoves === undefined
                    ? Math.max(0, lastMove - firstMove)
                    : Number(occurrence.durationMoves)

                const durationText = duration === 1
                    ? qsTr("duration 1 move")
                    : qsTr("duration %1 moves").arg(duration)

                if (lastMove === firstMove) {
                    return qsTr("after move %1 · %2")
                        .arg(firstMove)
                        .arg(durationText)
                }

                return qsTr("after moves %1–%2 · %3")
                    .arg(firstMove)
                    .arg(lastMove)
                    .arg(durationText)
            }

            function filterContinuationPoint(boardX,
                                                 coreY,
                                                 count) {
                if (comparingContinuations
                        && chooseComparisonContinuation(
                            boardX,
                            coreY)) {
                    return
                }

                const visualY = coreY

                let left
                let bottom
                let transformation

                if (matchIndex >= 0
                        && matchIndex < matchOccurrences.length) {
                    const occurrence = matchOccurrences[matchIndex]

                    left = occurrence.left
                    bottom = occurrence.bottom
                    transformation = occurrence.transformation
                } else if (gameList.searchHasRun) {
                    /*
                     * The source continuation map is displayed in the
                     * original identity orientation.
                     */
                    left = gameList.searchPatternLeft
                    bottom = gameList.searchPatternBottom
                    transformation = "identity"
                } else {
                    return
                }

                /*
                 * A continuation's identity is its normalised search
                 * coordinate, not the physical intersection on this
                 * particular transformed occurrence.
                 */
                if (gameList.continuationFilterActive
                        && gameList.continuationAtOccurrenceIsSelected(
                            boardX,
                            coreY,
                            left,
                            bottom,
                            transformation)) {
                    gameList.clearContinuationFilter()
                    return
                }

                if (!gameList.filterContinuationAtOccurrence(
                            boardX,
                            coreY,
                            left,
                            bottom,
                            transformation,
                            count)) {
                    console.warn(
                                "Could not filter continuation results")
                    return
                }

                goBoard.selectedContinuationX = boardX
                goBoard.selectedContinuationY = visualY
            }

            function showMatch(index) {
                if (index < 0 || index >= matchOccurrences.length)
                    return

                const occurrence = matchOccurrences[index]

                if (!gameController.showPosition(occurrence.move)) {
                    console.warn(gameController.error_message)
                    return
                }

                applyLoadedPosition()
                matchIndex = index
                showingMatchPosition = true

                const swapsDimensions =
                    occurrence.transformation === "rotate90Clockwise"
                    || occurrence.transformation === "rotate270Clockwise"
                    || occurrence.transformation === "mirrorMainDiagonal"
                    || occurrence.transformation === "mirrorAntiDiagonal"

                const width =
                    swapsDimensions ? matchHeight : matchWidth

                const height =
                    swapsDimensions ? matchWidth : matchHeight

                const left = occurrence.left
                const right = left + width - 1

                const top = occurrence.bottom
                const bottom = top + height - 1

                patternLeft = left
                patternTop = top
                patternRight = right
                patternBottom = bottom

                goBoard.setPatternSelection(
                            left,
                            top,
                            right,
                            bottom)

                const continuationPoints =
                    occurrence.continuationPoints === undefined
                    ? []
                    : occurrence.continuationPoints

                goBoard.continuationPoints =
                    continuationPoints.map(function(point) {
                        return {
                            "x": point.x,
                            "y": point.coreY,
                            "count": point.count
                        }
                    })

                gameList.setContinuationCandidates(
                            continuationPoints,
                            goBoard.boardSize,
                            occurrence.left,
                            occurrence.bottom,
                            occurrence.transformation)
            }

            ReplyInfluenceAnalysis {
                id: replyInfluenceAnalysis

                board: goBoard
                controller: gameController
            }


            function applyJosekiPosition() {
                if (root.studyPaneMode !== "joseki"
                        || josekiModel.loading
                        || josekiModel.node_id.length === 0) {
                    return
                }

                try {
                    goBoard.boardSize = 19
                    goBoard.stones =
                        JSON.parse(josekiModel.stones_json)
                    goBoard.markup =
                        JSON.parse(josekiModel.markup_json)

                    const continuations =
                        JSON.parse(
                            josekiModel.continuations_json)

                    goBoard.continuationPoints =
                        continuations
                            .filter(function(point) {
                                return Number(point.x) >= 0
                                       && Number(point.y) >= 0
                            })
                            .map(function(point) {
                                return {
                                    "x": Number(point.x),
                                    "y": Number(point.y),
                                    "count": 1,
                                    "category": point.category,
                                    "label": point.label,
                                    "placement": point.placement
                                }
                            })

                    goBoard.selectedContinuationX = -1
                    goBoard.selectedContinuationY = -1
                    goBoard.lastMoveX =
                        josekiModel.last_move_x
                    goBoard.lastMoveY =
                        josekiModel.last_move_y
                    goBoard.lastMoveNumber =
                        josekiModel.move_count

                    boardPane.selectingPattern = false
                    goBoard.clearPatternSelection()
                } catch (error) {
                    console.warn(
                        "Could not display OGS joseki position:",
                        error)
                }
            }

            function applyLoadedPosition() {
                // Read from the loaded document, including unsaved external SGFs.
                // Replace both values so a subsequent unranked game stays unranked.
                boardPane.studyPlayerRanks = JSON.parse(gameController.reviewPlayerRanks())
                goBoard.boardSize = gameController.board_size
                goBoard.stones = JSON.parse(
                            gameController.stones_json)

                boardPane.refreshBoardMarkup()
                goBoard.lastMoveX = gameController.last_move_x
                goBoard.lastMoveY = gameController.last_move_y
                goBoard.lastMoveNumber = gameController.move_number

                /*
                 * Temporary regression harness for reply-aware influence.
                 * The analysis implementation itself lives in
                 * ReplyInfluenceAnalysis.qml.
                 */
                if (gameController.move_number === 92) {
                    function goLabel(x, y) {
                        const letters =
                            "ABCDEFGHJKLMNOPQRST"

                        return letters.charAt(x)
                            + String(goBoard.boardSize - y)
                    }

                    function logAnalysis(
                            label,
                            x,
                            y,
                            firstColour,
                            replyColour) {
                        const result =
                            replyInfluenceAnalysis.analyse(
                                gameController.move_number,
                                x,
                                y,
                                firstColour,
                                replyColour)

                        if (!result.legal) {
                            console.log(
                                "Reply-aware influence:",
                                label,
                                "illegal:",
                                result.error)
                            return
                        }

                        const bestReply =
                            result.bestReplyX >= 0
                            ? goLabel(
                                  result.bestReplyX,
                                  result.bestReplyY)
                            : "none"

                        console.log(
                            "Reply-aware influence:",
                            label,
                            "bestReply=" + bestReply,
                            "firstEffect="
                                + result.firstEffect.toFixed(4),
                            "remaining="
                                + result.remainingEffect.toFixed(4),
                            "persistence="
                                + (100.0 * result.persistence)
                                  .toFixed(1) + "%",
                            "legalReplies="
                                + result.legalReplies)
                    }

                    logAnalysis(
                        "J19",
                        8,
                        0,
                        "black",
                        "white")

                    logAnalysis(
                        "S12",
                        17,
                        7,
                        "white",
                        "black")

                    logAnalysis(
                        "D11",
                        3,
                        8,
                        "black",
                        "white")

                    logAnalysis(
                        "K2",
                        9,
                        17,
                        "black",
                        "white")
                }
            }

            function showMove(moveNumber) {
                if (root.patternSearchBusy)
                    return
                if (root.playingGame)
                    return

                if (!selectedGame) {
                    return
                }

                /*
                 * Preserve the known match locations while replaying
                 * the surrounding game. Only the continuation map is
                 * specific to the matched position.
                 */
                clearContinuationMap()

                if (root.wholeGameReviewActive && !wholeGameReview.navigating) {
                    wholeGameReview.returnToGamePosition()
                    if (wholeGameReview.positionOnly) {
                        if (moveNumber === gameController.move_number) return
                        root.reviewToStudy()
                    }
                }
                if (gameController.showPosition(moveNumber)) {
                    applyLoadedPosition()
                } else {
                    goBoard.stones = []
                    goBoard.lastMoveX = -1
                    goBoard.lastMoveY = -1
                    goBoard.lastMoveNumber = 0
                    console.warn(gameController.error_message)
                }
            }

            padding: 0




            SplitView.minimumWidth: root.gameWorkspace ? 514 :
                Math.min(
                    780,
                    Math.max(
                        420,
                        mainSplitView.width
                        - (root.browserExpanded ? 420 : 360)))
            SplitView.preferredWidth: 780

            SplitView {
                id: boardSplit
                anchors.fill: parent
                onResizingChanged: {
                    if (!resizing && centreSplit.visible && width > 0)
                        uiSettings.studyTreeFraction = centreSplit.width / width
                }
                onWidthChanged: if (!resizing) centreSplit.SplitView.preferredWidth = width * uiSettings.studyTreeFraction

                SplitView {
                    id: centreSplit
                    orientation: Qt.Vertical
                    visible: root.gameWorkspace
                    SplitView.minimumWidth: Math.min(194, Math.max(180, root.font.pixelSize * 9))
                    SplitView.maximumWidth: Math.max(centreSplit.SplitView.minimumWidth, boardSplit.width - 330)
                    SplitView.preferredWidth: boardSplit.width * uiSettings.studyTreeFraction
                    onResizingChanged: {
                        if (!resizing && height > 0)
                            uiSettings.studyCommentFraction = sourceCommentSection.height / height
                    }
                    onHeightChanged: {
                        if (!resizing)
                            sourceCommentSection.SplitView.preferredHeight = height * uiSettings.studyCommentFraction
                    }

                    Item {
                        id: treeHost
                        SplitView.fillHeight: true
                        SplitView.minimumHeight: 140
                    }

                    Frame {
                        id: sourceCommentSection

                        SplitView.minimumHeight: Math.max(120, root.font.pixelSize * 7)
                        SplitView.preferredHeight: centreSplit.height * uiSettings.studyCommentFraction

                        contentItem: ColumnLayout {
                            spacing:
                                Kirigami.Units.smallSpacing

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: Kirigami.Units.smallSpacing

                                Label {
                                    Layout.fillWidth: true
                                    text: qsTr("SGF comment")
                                    font.bold: true
                                }

                                Button {
                                    visible: !root.wholeGameReviewActive
                                    Layout.maximumWidth: sourceCommentSection.availableWidth
                                    text:
                                        gameController.source_comment.length > 0
                                        ? qsTr("Edit comment…")
                                        : qsTr("Add comment…")

                                    ToolTip.visible: hovered
                                    ToolTip.text: qsTr(
                                        "Edit the SGF comment in the Study copy. "
                                        + "The original source is never changed.")

                                    onClicked:
                                        studyCommentDialog.openForCurrentPosition()
                                }
                            }

                            Kirigami.Separator {
                                Layout.fillWidth: true
                            }

                            ScrollView {
                                id: sourceCommentScroll

                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                contentWidth: availableWidth
                                ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

                                TextArea {
                                    readonly property string localComment:
                                        gameController.source_comment
                                    width:
                                        sourceCommentScroll.availableWidth
                                    implicitWidth: 0

                                    text:
                                        localComment.length > 0
                                        ? localComment
                                        : qsTr(
                                            "No SGF comment at "
                                            + "this position.")

                                    textFormat: TextEdit.PlainText
                                    readOnly: true
                                    selectByMouse: true
                                    wrapMode: TextEdit.Wrap
                                    background: null

                                    opacity:
                                        localComment.length > 0
                                        ? 1.0
                                        : 0.55

                                    font.italic:
                                        localComment.length === 0
                                }
                            }
                        }
                    }

                }

            ColumnLayout {
                SplitView.fillWidth: true
                SplitView.minimumWidth: root.gameWorkspace ? 310 : 0
                spacing: 6

                Frame {
                    id: boardFrame

                    readonly property bool hasGameTree:
                        root.studyPaneMode !== "joseki"
                        && gameController.sgf_tree_json !== "[]"

                    readonly property bool hasJosekiTree:
                        root.studyPaneMode === "joseki"
                        && josekiModel.tree_json !== "[]"

                    /*
                     * Variations are part of study navigation, not optional
                     * decoration in the space left over by a square board.
                     * Reserve a readable tree column before sizing the goban.
                     * Wider layouts can still give the tree all spare space.
                     */
                    readonly property real treeColumnMinimumWidth:
                        (hasGameTree && !root.gameWorkspace) || hasJosekiTree
                        ? Math.min(Kirigami.Units.gridUnit * 10,
                                   Math.max(0, availableWidth) * 0.4)
                        : 0

                    readonly property real treeColumnSpacing:
                        treeColumnMinimumWidth > 0
                        ? Kirigami.Units.smallSpacing : 0

                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    /*
                     * The GoBoard has a generous implicit size, but the right
                     * pane may legitimately be narrower. Never let that
                     * preferred size make the frame extend beyond the visible
                     * pane.
                     */
                    Layout.minimumWidth: 0
                    Layout.preferredWidth: parent.width
                    Layout.maximumWidth: parent.width

                    /*
                     * Prefer a full-width square goban when vertical space
                     * permits, but allow the board area to shrink so that the
                     * controls and game information below it remain visible.
                     */
                    Layout.preferredHeight: width
                    Layout.minimumHeight:
                        Kirigami.Units.gridUnit * 8
                    Layout.maximumHeight: width

                    padding: 4

                    Frame {
                        id: sgfTreeFrame
                        parent: root.gameWorkspace ? treeHost : boardFrame.contentItem
                        enabled: !root.patternSearchBusy

                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom

                        width: root.gameWorkspace ? parent.width :
                            Math.max(
                                0,
                                goBoard.x
                                - Kirigami.Units.smallSpacing)

                        visible: boardFrame.hasGameTree && width > 0

                        padding: 4
                        clip: true

                        contentItem: ColumnLayout {
                            spacing: 2

                            Label {
                                Layout.fillWidth: true
                                text: qsTr("Game tree")
                                font.bold: true
                            }

                            Label {
                                Layout.fillWidth: true
                                text: qsTr("Click a node to follow a variation.")
                                wrapMode: Text.WordWrap
                                font: Kirigami.Theme.smallFont
                            }

                            Flickable {
                                id: sgfTreeFlick

                                Layout.fillWidth: true
                                Layout.fillHeight: true

                                clip: true
                                boundsBehavior: Flickable.StopAtBounds
                                flickableDirection:
                                    Flickable.HorizontalAndVerticalFlick

                                contentWidth:
                                    Math.max(
                                        width,
                                        sgfTreeCanvas.treeWidth)

                                contentHeight:
                                    Math.max(
                                        height,
                                        sgfTreeCanvas.treeHeight)

                                ScrollBar.vertical: ScrollBar {
                                    policy:
                                        sgfTreeFlick.contentHeight
                                            > sgfTreeFlick.height
                                        ? ScrollBar.AlwaysOn
                                        : ScrollBar.AsNeeded
                                }

                                ScrollBar.horizontal: ScrollBar {
                                    policy:
                                        sgfTreeFlick.contentWidth
                                            > sgfTreeFlick.width
                                        ? ScrollBar.AlwaysOn
                                        : ScrollBar.AsNeeded
                                }

                                Canvas {
                                    id: sgfTreeCanvas

                                    property var nodes: {
                                        try {
                                            return JSON.parse(
                                                gameController
                                                    .sgf_tree_json)
                                        } catch (error) {
                                            return []
                                        }
                                    }

                                    property int currentNode:
                                        gameController
                                            .sgf_tree_current_node

                                    property real rowSpacing: 24
                                    property real laneSpacing: 30

                                    property int maxRow: {
                                        let result = 0

                                        for (const node of nodes) {
                                            result = Math.max(
                                                result,
                                                Number(node.row))
                                        }

                                        return result
                                    }

                                    property int maxLane: {
                                        let result = 0

                                        for (const node of nodes) {
                                            result = Math.max(
                                                result,
                                                Number(node.lane))
                                        }

                                        return result
                                    }

                                    property real treeWidth:
                                        44
                                        + (maxLane + 1)
                                          * laneSpacing

                                    property real treeHeight:
                                        44
                                        + (maxRow + 1)
                                          * rowSpacing

                                    width:
                                        Math.max(
                                            sgfTreeFlick.width,
                                            treeWidth)

                                    height:
                                        Math.max(
                                            sgfTreeFlick.height,
                                            treeHeight)

                                    function nodeX(node) {
                                        return 22
                                               + Number(node.lane)
                                                 * laneSpacing
                                    }

                                    function nodeY(node) {
                                        return 22
                                               + Number(node.row)
                                                 * rowSpacing
                                    }

                                    function nodeById(id) {
                                        for (const node of nodes) {
                                            if (Number(node.id)
                                                    === Number(id)) {
                                                return node
                                            }
                                        }

                                        return null
                                    }

                                    function nodeAt(x, y) {
                                        let nearest = null
                                        let nearestDistance = 11

                                        for (const node of nodes) {
                                            const dx =
                                                x - nodeX(node)
                                            const dy =
                                                y - nodeY(node)
                                            const distance =
                                                Math.sqrt(
                                                    dx * dx
                                                    + dy * dy)

                                            if (distance
                                                    < nearestDistance) {
                                                nearest = node
                                                nearestDistance =
                                                    distance
                                            }
                                        }

                                        return nearest
                                    }

                                    function ensureCurrentVisible() {
                                        const node =
                                            nodeById(currentNode)

                                        if (node === null)
                                            return

                                        const x = nodeX(node)
                                        const y = nodeY(node)
                                        const margin = 36

                                        if (y - margin
                                                < sgfTreeFlick
                                                    .contentY) {
                                            sgfTreeFlick.contentY =
                                                Math.max(
                                                    0,
                                                    y - margin)
                                        } else if (
                                            y + margin
                                            > sgfTreeFlick.contentY
                                              + sgfTreeFlick.height) {
                                            sgfTreeFlick.contentY =
                                                Math.min(
                                                    Math.max(
                                                        0,
                                                        sgfTreeFlick
                                                            .contentHeight
                                                        - sgfTreeFlick
                                                            .height),
                                                    y + margin
                                                    - sgfTreeFlick
                                                        .height)
                                        }

                                        if (x - margin
                                                < sgfTreeFlick
                                                    .contentX) {
                                            sgfTreeFlick.contentX =
                                                Math.max(
                                                    0,
                                                    x - margin)
                                        } else if (
                                            x + margin
                                            > sgfTreeFlick.contentX
                                              + sgfTreeFlick.width) {
                                            sgfTreeFlick.contentX =
                                                Math.min(
                                                    Math.max(
                                                        0,
                                                        sgfTreeFlick
                                                            .contentWidth
                                                        - sgfTreeFlick
                                                            .width),
                                                    x + margin
                                                    - sgfTreeFlick
                                                        .width)
                                        }
                                    }

                                    onNodesChanged: {
                                        requestPaint()
                                        Qt.callLater(
                                            ensureCurrentVisible)
                                    }

                                    onCurrentNodeChanged: {
                                        requestPaint()
                                        Qt.callLater(
                                            ensureCurrentVisible)
                                    }

                                    onWidthChanged:
                                        requestPaint()

                                    onHeightChanged:
                                        requestPaint()

                                    onPaint: {
                                        const ctx =
                                            getContext("2d")

                                        ctx.reset()

                                        ctx.globalAlpha = 0.35
                                        ctx.strokeStyle =
                                            Kirigami.Theme
                                                .textColor
                                        ctx.lineWidth = 1.5

                                        for (const node of nodes) {
                                            if (node.parent === null
                                                    || node.parent
                                                       === undefined) {
                                                continue
                                            }

                                            const parent =
                                                nodeById(node.parent)

                                            if (parent === null)
                                                continue

                                            const parentX =
                                                nodeX(parent)
                                            const parentY =
                                                nodeY(parent)
                                            const x = nodeX(node)
                                            const y = nodeY(node)

                                            ctx.beginPath()
                                            ctx.moveTo(
                                                parentX,
                                                parentY)
                                            ctx.lineTo(
                                                parentX,
                                                y)
                                            ctx.lineTo(
                                                x,
                                                y)
                                            ctx.stroke()
                                        }

                                        ctx.globalAlpha = 1.0

                                        for (const node of nodes) {
                                            const x = nodeX(node)
                                            const y = nodeY(node)
                                            const current =
                                                Number(node.id)
                                                === currentNode

                                            if (current) {
                                                ctx.strokeStyle =
                                                    Kirigami.Theme
                                                        .highlightColor
                                                ctx.lineWidth = 3
                                                ctx.beginPath()
                                                ctx.arc(
                                                    x,
                                                    y,
                                                    8,
                                                    0,
                                                    Math.PI * 2)
                                                ctx.stroke()
                                            }

                                            ctx.lineWidth = 1.5
                                            ctx.strokeStyle =
                                                Kirigami.Theme
                                                    .textColor

                                            if (node.colour
                                                    === "black") {
                                                ctx.fillStyle =
                                                    "#202020"
                                            } else if (
                                                node.colour
                                                === "white") {
                                                ctx.fillStyle =
                                                    "#f5f5f5"
                                            } else {
                                                ctx.fillStyle =
                                                    Kirigami.Theme
                                                        .backgroundColor
                                            }

                                            if (node.isMove
                                                    || node.root) {
                                                ctx.beginPath()
                                                ctx.arc(
                                                    x,
                                                    y,
                                                    5.5,
                                                    0,
                                                    Math.PI * 2)
                                                ctx.fill()
                                                ctx.stroke()
                                            } else {
                                                ctx.fillRect(
                                                    x - 4.5,
                                                    y - 4.5,
                                                    9,
                                                    9)
                                                ctx.strokeRect(
                                                    x - 4.5,
                                                    y - 4.5,
                                                    9,
                                                    9)
                                            }

                                            if (node.hasComment) {
                                                ctx.fillStyle =
                                                    Kirigami.Theme
                                                        .highlightColor
                                                ctx.beginPath()
                                                ctx.arc(
                                                    x + 7,
                                                    y - 7,
                                                    2.5,
                                                    0,
                                                    Math.PI * 2)
                                                ctx.fill()
                                            }

                                            if (node.branchPoint
                                                    || current) {
                                                ctx.fillStyle =
                                                    Kirigami.Theme
                                                        .textColor
                                                ctx.font =
                                                    "11px sans-serif"
                                                ctx.textAlign =
                                                    "left"
                                                ctx.textBaseline =
                                                    "middle"
                                                ctx.fillText(
                                                    node.isMove
                                                        || node.root
                                                        ? Number(
                                                            node
                                                                .moveNumber)
                                                            .toString()
                                                        : "node",
                                                    x + 11,
                                                    y)
                                            }
                                        }
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        preventStealing: false

                                        onClicked:
                                            function(mouse) {
                                                const node =
                                                    sgfTreeCanvas
                                                        .nodeAt(
                                                            mouse.x,
                                                            mouse.y)

                                                if (node === null)
                                                    return

                                                root.selectTreeNode(Number(node.id))
                                            }
                                    }
                                }
                            }
                        }
                    }

                    Frame {
                        id: josekiTreeFrame

                        anchors.left: parent.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom

                        width:
                            Math.max(
                                0,
                                goBoard.x
                                - Kirigami.Units.smallSpacing)

                        visible: boardFrame.hasJosekiTree && width > 0

                        padding: 4
                        clip: true

                        contentItem: ColumnLayout {
                            spacing: 2

                            Label {
                                Layout.fillWidth: true
                                text: qsTr("Joseki tree")
                                font.bold: true
                            }

                            Flickable {
                                id: josekiTreeFlick

                                Layout.fillWidth: true
                                Layout.fillHeight: true

                                clip: true
                                boundsBehavior: Flickable.StopAtBounds
                                flickableDirection:
                                    Flickable.HorizontalAndVerticalFlick

                                contentWidth:
                                    Math.max(
                                        width,
                                        josekiTreeCanvas.treeWidth)

                                contentHeight:
                                    Math.max(
                                        height,
                                        josekiTreeCanvas.treeHeight)

                                ScrollBar.vertical: ScrollBar {
                                    policy:
                                        josekiTreeFlick.contentHeight
                                            > josekiTreeFlick.height
                                        ? ScrollBar.AlwaysOn
                                        : ScrollBar.AsNeeded
                                }

                                ScrollBar.horizontal: ScrollBar {
                                    policy:
                                        josekiTreeFlick.contentWidth
                                            > josekiTreeFlick.width
                                        ? ScrollBar.AlwaysOn
                                        : ScrollBar.AsNeeded
                                }

                                Canvas {
                                    id: josekiTreeCanvas

                                    property var nodes: {
                                        try {
                                            return JSON.parse(
                                                josekiModel.tree_json)
                                        } catch (error) {
                                            return []
                                        }
                                    }

                                    property string currentNode:
                                        josekiModel.node_id

                                    /*
                                     * Move depth runs left-to-right.
                                     * Alternative joseki branches stack
                                     * vertically in the centre pane.
                                     */
                                    property real rowSpacing: 30
                                    property real laneSpacing: 24

                                    property int maxRow: {
                                        let result = 0

                                        for (const node of nodes) {
                                            result = Math.max(
                                                result,
                                                Number(node.row))
                                        }

                                        return result
                                    }

                                    property int maxLane: {
                                        let result = 0

                                        for (const node of nodes) {
                                            result = Math.max(
                                                result,
                                                Number(node.lane))
                                        }

                                        return result
                                    }

                                    property real treeWidth:
                                        44
                                        + (maxRow + 1)
                                          * rowSpacing

                                    property real treeHeight:
                                        44
                                        + (maxLane + 1)
                                          * laneSpacing

                                    width:
                                        Math.max(
                                            josekiTreeFlick.width,
                                            treeWidth)

                                    height:
                                        Math.max(
                                            josekiTreeFlick.height,
                                            treeHeight)

                                    function nodeX(node) {
                                        return 22
                                               + Number(node.row)
                                                 * rowSpacing
                                    }

                                    function nodeY(node) {
                                        return 22
                                               + Number(node.lane)
                                                 * laneSpacing
                                    }

                                    function nodeById(id) {
                                        for (const node of nodes) {
                                            if (String(node.id)
                                                    === String(id)) {
                                                return node
                                            }
                                        }

                                        return null
                                    }

                                    function nodeAt(x, y) {
                                        let nearest = null
                                        let nearestDistance = 11

                                        for (const node of nodes) {
                                            const dx =
                                                x - nodeX(node)
                                            const dy =
                                                y - nodeY(node)
                                            const distance =
                                                Math.sqrt(
                                                    dx * dx
                                                    + dy * dy)

                                            if (distance
                                                    < nearestDistance) {
                                                nearest = node
                                                nearestDistance =
                                                    distance
                                            }
                                        }

                                        return nearest
                                    }

                                    function categoryColour(category) {
                                        const name =
                                            String(category).toUpperCase()

                                        if (name === "IDEAL")
                                            return "#008300"

                                        if (name === "GOOD")
                                            return "#436600"

                                        if (name === "TRICK")
                                            return "#e0c900"

                                        if (name === "MISTAKE")
                                            return "#b3001e"

                                        if (name === "QUESTION")
                                            return "#00a7c4"

                                        return Kirigami.Theme.textColor
                                    }

                                    function ensureCurrentVisible() {
                                        const node =
                                            nodeById(currentNode)

                                        if (node === null)
                                            return

                                        const x = nodeX(node)
                                        const y = nodeY(node)
                                        const margin = 36

                                        if (y - margin
                                                < josekiTreeFlick
                                                    .contentY) {
                                            josekiTreeFlick.contentY =
                                                Math.max(
                                                    0,
                                                    y - margin)
                                        } else if (
                                            y + margin
                                            > josekiTreeFlick.contentY
                                              + josekiTreeFlick.height) {
                                            josekiTreeFlick.contentY =
                                                Math.min(
                                                    Math.max(
                                                        0,
                                                        josekiTreeFlick
                                                            .contentHeight
                                                        - josekiTreeFlick
                                                            .height),
                                                    y + margin
                                                    - josekiTreeFlick
                                                        .height)
                                        }

                                        if (x - margin
                                                < josekiTreeFlick
                                                    .contentX) {
                                            josekiTreeFlick.contentX =
                                                Math.max(
                                                    0,
                                                    x - margin)
                                        } else if (
                                            x + margin
                                            > josekiTreeFlick.contentX
                                              + josekiTreeFlick.width) {
                                            josekiTreeFlick.contentX =
                                                Math.min(
                                                    Math.max(
                                                        0,
                                                        josekiTreeFlick
                                                            .contentWidth
                                                        - josekiTreeFlick
                                                            .width),
                                                    x + margin
                                                    - josekiTreeFlick
                                                        .width)
                                        }
                                    }

                                    onNodesChanged: {
                                        requestPaint()
                                        Qt.callLater(
                                            ensureCurrentVisible)
                                    }

                                    onCurrentNodeChanged: {
                                        requestPaint()
                                        Qt.callLater(
                                            ensureCurrentVisible)
                                    }

                                    onWidthChanged:
                                        requestPaint()

                                    onHeightChanged:
                                        requestPaint()

                                    onPaint: {
                                        const ctx =
                                            getContext("2d")

                                        ctx.reset()

                                        ctx.globalAlpha = 0.35
                                        ctx.strokeStyle =
                                            Kirigami.Theme.textColor
                                        ctx.lineWidth = 1.5

                                        for (const node of nodes) {
                                            if (node.parent === null
                                                    || node.parent
                                                       === undefined) {
                                                continue
                                            }

                                            const parent =
                                                nodeById(node.parent)

                                            if (parent === null)
                                                continue

                                            const parentX =
                                                nodeX(parent)
                                            const parentY =
                                                nodeY(parent)
                                            const x = nodeX(node)
                                            const y = nodeY(node)

                                            ctx.beginPath()
                                            ctx.moveTo(
                                                parentX,
                                                parentY)
                                            ctx.lineTo(
                                                x,
                                                parentY)
                                            ctx.lineTo(
                                                x,
                                                y)
                                            ctx.stroke()
                                        }

                                        ctx.globalAlpha = 1.0

                                        for (const node of nodes) {
                                            const x = nodeX(node)
                                            const y = nodeY(node)
                                            const current =
                                                String(node.id)
                                                === currentNode

                                            if (current) {
                                                ctx.strokeStyle =
                                                    Kirigami.Theme
                                                        .highlightColor
                                                ctx.lineWidth = 3
                                                ctx.beginPath()
                                                ctx.arc(
                                                    x,
                                                    y,
                                                    8,
                                                    0,
                                                    Math.PI * 2)
                                                ctx.stroke()
                                            }

                                            if (node.colour === "root") {
                                                ctx.fillStyle =
                                                    Kirigami.Theme
                                                        .backgroundColor
                                                ctx.strokeStyle =
                                                    Kirigami.Theme
                                                        .textColor
                                                ctx.lineWidth = 1.5
                                            } else {
                                                ctx.fillStyle =
                                                    node.colour
                                                        === "black"
                                                    ? "#202020"
                                                    : "#f5f5f5"
                                                ctx.strokeStyle =
                                                    categoryColour(
                                                        node.category)
                                                ctx.lineWidth =
                                                    String(
                                                        node.category)
                                                        .toUpperCase()
                                                        === "IDEAL"
                                                    ? 3
                                                    : 2
                                            }

                                            ctx.beginPath()
                                            ctx.arc(
                                                x,
                                                y,
                                                5.5,
                                                0,
                                                Math.PI * 2)
                                            ctx.fill()
                                            ctx.stroke()

                                            let label =
                                                node.label
                                                === undefined
                                                ? ""
                                                : String(node.label)

                                            if (label === "_")
                                                label = ""

                                            if (label.length > 0) {
                                                ctx.fillStyle =
                                                    node.colour
                                                        === "black"
                                                    ? "#ffffff"
                                                    : "#111111"
                                                ctx.font =
                                                    "bold 9px sans-serif"
                                                ctx.textAlign =
                                                    "center"
                                                ctx.textBaseline =
                                                    "middle"
                                                ctx.fillText(
                                                    label,
                                                    x,
                                                    y)
                                            }
                                        }
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        preventStealing: false

                                        onClicked:
                                            function(mouse) {
                                                const node =
                                                    josekiTreeCanvas
                                                        .nodeAt(
                                                            mouse.x,
                                                            mouse.y)

                                                if (node === null)
                                                    return

                                                if (String(node.id)
                                                        === josekiModel
                                                            .node_id) {
                                                    return
                                                }

                                                josekiModel
                                                    .loadPosition(
                                                        String(
                                                            node.id))
                                            }
                                    }
                                }
                            }
                        }
                    }

                    GoBoard {
                        id: goBoard


                        anchors.right: parent.right
                        anchors.rightMargin: root.gameWorkspace ? (parent.width - width) / 2 : 0
                        anchors.verticalCenter: parent.verticalCenter

                        width: Math.max(0, Math.min(
                            boardFrame.availableWidth
                                - boardFrame.treeColumnMinimumWidth
                                - boardFrame.treeColumnSpacing,
                            boardFrame.availableHeight))
                        height: width

                        /*
                         * KataGo candidates deliberately use the same visual
                         * language as professional continuations, while
                         * sharing the candidate preview interaction in both review modes.
                         */
                        playedMovePoint: root.wholeGameReviewActive && wholeGameReview.controller === gameController
                            ? wholeGameReview.playedMovePoint : null
                        katagoCandidatePoints: root.wholeGameReviewActive && wholeGameReview.controller === gameController
                            ? wholeGameReview.candidatePoints : []

                          patternSelectionEnabled: boardPane.selectingPattern && !root.wholeGameReviewActive
                          patternSelectionAdjustable:
                              !root.patternSearchBusy
                              && (!gameList.searchHasRun || root.showingJosekiQuery)

                          onPatternResizeStarted: root.beginJosekiResize()
                          onPatternResizeFinished: root.finishJosekiResize(false)
                          onPatternResizeCancelled: root.finishJosekiResize(true)

                          onContinuationPointClicked: function(x, y, count) {
                              if (root.wholeGameReviewActive || boardPane.sgfEditTool === "move"
                                      || boardPane.annotationTool.length > 0) {
                                  goBoard.pointClicked(x, y)
                                  return
                              }
                              if (root.studyPaneMode === "joseki") {
                                  josekiModel.followPoint(x, y)
                                  return
                              }

                              boardPane.filterContinuationPoint(
                                          x,
                                          y,
                                          count)
                          }


                          onPointClicked: function(x, y) {
                              if (root.wholeGameReviewActive) {
                                  if (wholeGameReview.controller !== gameController
                                          || !wholeGameReview.matchesLoaded)
                                      return
                                  wholeGameReview.boardClick(x, y)
                                  return
                              }

                              if (root.studyPaneMode === "joseki") {
                                  josekiModel.followPoint(x, y)
                                  return
                              }

                              if (root.playingGame) {
                                  if (root.localGameFinished)
                                      return

                                  if (gameController.playGamePoint(x, y)) {
                                      gameList.clearSearchResults()
                                      boardPane.applyLoadedPosition()
                                  } else {
                                      console.warn(
                                                  gameController.error_message)
                                  }

                                  return
                              }

                              if (boardPane.sgfEditTool === "move") {
                                  if (gameController.addStudyMove(x, y, studyNextColour.colour)) {
                                      studyNextColour.currentIndex = 0
                                      boardPane.applyLoadedPosition()
                                  } else {
                                      console.warn(gameController.error_message)
                                  }
                                  return
                              }

                              if (boardPane.annotationTool.length > 0) {
                                  boardPane.annotatePoint(x, y)
                                  return
                              }

                              if (!boardPane.editingPosition)
                                  return

                              let tool = boardPane.editTool
                              let alternatePlacement = tool === "alternate"
                              let pointWasEmpty = true

                              if (alternatePlacement) {
                                  tool = boardPane.alternateEditColour

                                  for (const stone of goBoard.stones) {
                                      if (Number(stone.x) === x
                                              && Number(stone.y) === y) {
                                          pointWasEmpty = false
                                          break
                                      }
                                  }
                              }

                              if (gameController.editPositionPoint(
                                          x,
                                          y,
                                          tool)) {
                                  if (alternatePlacement && pointWasEmpty) {
                                      boardPane.alternateEditColour =
                                          tool === "black"
                                          ? "white"
                                          : "black"
                                  }

                                  gameList.clearSearchResults()
                                  boardPane.applyLoadedPosition()
                              } else {
                                  console.warn(
                                              gameController.error_message)
                              }
                          }

                          onPatternSelected: function(left, top, right, bottom) {
                              boardPane.clearMatchNavigation()

                              boardPane.patternLeft = left
                              boardPane.patternTop = top
                              boardPane.patternRight = right
                              boardPane.patternBottom = bottom

                              boardPane.selectingPattern = false
                          }
                      }

                  }

                RowLayout {
                    id: boardOrientationControls
                    visible: root.studyPaneMode !== "joseki"
                             && !root.playingGame
                             && boardPane.selectedGame !== null
                    Layout.fillWidth: false
                    Layout.preferredWidth: goBoard.width
                    Layout.maximumWidth: goBoard.width
                    Layout.alignment: root.gameWorkspace ? Qt.AlignHCenter : Qt.AlignRight
                    spacing: 4

                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.preferredWidth: 0
                        Button {
                            id: returnToJosekiButton
                            visible: !root.wholeGameReviewActive && enabled
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            text: qsTr("Return to joseki")
                            enabled: root.josekiSearchUi !== null
                                     && !root.patternSearchBusy
                                     && root.josekiResizeSession === null
                            onClicked: root.endJosekiPatternSearch()
                        }
                    }
                    Button {
                        text: qsTr("↔")

                        ToolTip.visible: hovered
                        ToolTip.text:
                            qsTr("Flip board left to right")

                        onClicked:
                            goBoard.flipViewLeftRight()
                    }

                    Button {
                        text: qsTr("↕")

                        ToolTip.visible: hovered
                        ToolTip.text:
                            qsTr("Flip board top to bottom")

                        onClicked:
                            goBoard.flipViewTopBottom()
                    }

                    Button {
                        text: qsTr("↺")

                        ToolTip.visible: hovered
                        ToolTip.text:
                            qsTr("Rotate board 90° counter-clockwise")

                        onClicked:
                            goBoard.rotateViewCounterClockwise()
                    }

                    Item { Layout.fillWidth: true; Layout.preferredWidth: 0 }
                }

                ColumnLayout {
                    id: moveNavigationStrip

                    visible:
                        root.studyPaneMode !== "joseki"
                        && !root.playingGame
                        && boardPane.selectedGame !== null
                        && gameController.move_count > 0

                    /*
                     * Keep game navigation physically attached to the
                     * goban rather than stretching across the whole
                     * board pane when the goban is height-limited.
                     */
                    Layout.fillWidth: false
                    Layout.preferredWidth: goBoard.width
                    Layout.maximumWidth: goBoard.width
                    Layout.leftMargin: 0
                    Layout.rightMargin: 0
                    Layout.bottomMargin: 4
                    Layout.alignment: root.gameWorkspace ? Qt.AlignHCenter : Qt.AlignRight
                    spacing: 0

                    Label {
                        Layout.fillWidth: true

                        text: qsTr("Move %1 of %2")
                            .arg(gameController.move_number)
                            .arg(gameController.move_count)

                        horizontalAlignment: Text.AlignHCenter
                        opacity: 0.75
                    }

                    Item {
                        id: moveNavigationRow
                        enabled: !root.patternSearchBusy

                        Layout.fillWidth: true
                        Layout.preferredHeight:
                            Math.max(
                                leftMoveButtons.implicitHeight,
                                rightMoveButtons.implicitHeight,
                                moveSlider.implicitHeight)
                        Layout.minimumHeight: Layout.preferredHeight

                        Row {
                            id: leftMoveButtons

                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2

                            ToolButton {
                                visible: root.josekiSearchUi !== null
                                         && gameList.searchHasRun
                                         && !root.showingJosekiQuery
                                text: qsTr("Search position")
                                enabled: !root.patternSearchBusy
                                onClicked: boardPane.showSamePatternResults(
                                    gameList.currentSearchProjectPath)
                            }

                            ToolButton {
                                id: firstMoveButton
                                text: "|<"
                                enabled: gameController.move_number > 0
                                onClicked: boardPane.showMove(0)

                                ToolTip.visible: hovered
                                ToolTip.text: qsTr("First position")
                            }

                            ToolButton {
                                text: "<<"
                                enabled: gameController.move_number > 0

                                onClicked: boardPane.showMove(
                                               Math.max(
                                                   0,
                                                   gameController.move_number
                                                       - 10))

                                ToolTip.visible: hovered
                                ToolTip.text: qsTr("Back 10 moves")
                            }

                            ToolButton {
                                text: "<"
                                enabled: gameController.move_number > 0

                                onClicked: boardPane.showMove(
                                               gameController.move_number - 1)

                                ToolTip.visible: hovered
                                ToolTip.text: qsTr("Previous move")
                            }
                        }

                        Row {
                            id: rightMoveButtons

                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2

                            ToolButton {
                                text: ">"
                                enabled:
                                    gameController.move_number
                                    < gameController.move_count

                                onClicked: boardPane.showMove(
                                               gameController.move_number + 1)

                                ToolTip.visible: hovered
                                ToolTip.text: qsTr("Next move")
                            }

                            ToolButton {
                                text: ">>"
                                enabled:
                                    gameController.move_number
                                    < gameController.move_count

                                onClicked: boardPane.showMove(
                                               Math.min(
                                                   gameController.move_count,
                                                   gameController.move_number
                                                       + 10))

                                ToolTip.visible: hovered
                                ToolTip.text: qsTr("Forward 10 moves")
                            }

                            ToolButton {
                                text: ">|"
                                enabled:
                                    gameController.move_number
                                    < gameController.move_count

                                onClicked: boardPane.showMove(
                                               gameController.move_count)

                                ToolTip.visible: hovered
                                ToolTip.text: qsTr("Final position")
                            }
                        }

                        Slider {
                            id: moveSlider

                            anchors.left: leftMoveButtons.right
                            anchors.right: rightMoveButtons.left
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: 4
                            anchors.rightMargin: 4

                            from: 0
                            to: Math.max(
                                    0,
                                    gameController.move_count)

                            value: gameController.move_number

                            stepSize: 1
                            snapMode: Slider.SnapAlways

                            enabled:
                                boardPane.selectedGame
                                && gameController.move_count > 0

                            onMoved: {
                                const requestedMove =
                                    Math.round(value)

                                if (requestedMove
                                        !== gameController.move_number) {
                                    boardPane.showMove(
                                        requestedMove)
                                }
                            }

                            ToolTip.visible:
                                hovered || pressed

                            ToolTip.text:
                                qsTr("Move %1")
                                    .arg(Math.round(value))
                        }
                    }
                }




            } // surrounding ColumnLayout
            } // boardSplit
        } // boardPane

    } // mainSplitView

} // ApplicationWindow
