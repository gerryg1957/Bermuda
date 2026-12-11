import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    leftPadding: 16
    rightPadding: 16
    id: root
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    closePolicy: model && model.busy ? Popup.NoAutoClose : Popup.CloseOnEscape
    title: qsTr("Add games from OGS")
    width: Math.min(parent.width - 32, 620)
    height: Math.min(parent.height - 32, 590)
    required property var model
    property bool stopRequested: false
    readonly property var account: parse(model.account_json)
    readonly property var summary: parse(model.result_json)
    readonly property bool hasResult: !!model.result_json
    signal analysisRequested(var gameIds)

    function parse(text) {
        try { return JSON.parse(text || "{}") } catch (error) { return ({}) }
    }
    function day(date) { return date.toISOString().slice(0, 10) }
    function openImport() {
        model.loadSettings()
        const saved = parse(model.settings_json)
        accountInput.text = saved.account ? saved.account.username : ""
        const past = new Date()
        past.setUTCDate(past.getUTCDate() - 90)
        sinceInput.text = saved.since || day(past)
        untilInput.text = day(new Date())
        myAccount.checked = !!saved.account
        stopRequested = false
        open()
    }
    contentItem: ScrollView {
        clip: true
        contentWidth: availableWidth
        ColumnLayout {
            width: parent.width
            spacing: 12
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                text: qsTr("Bring your public, completed 19×19 games into My games. No OGS login is needed.")
            }
            Label { text: qsTr("OGS username or profile URL") }
            RowLayout {
                Layout.fillWidth: true
                TextField {
                    id: accountInput; objectName: "ogsAccountInput"
                    Layout.fillWidth: true; enabled: !model.busy
                    placeholderText: qsTr("Your OGS username")
                    onTextEdited: { model.clearAccount(); myAccount.checked = false }
                    onAccepted: if (!model.busy && text.trim()) model.findAccount(text)
                }
                Button {
                    objectName: "ogsFindAccount"
                    text: qsTr("Find account"); enabled: !model.busy && !!accountInput.text.trim()
                    onClicked: { root.stopRequested = false; model.findAccount(accountInput.text) }
                }
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                visible: !!root.account.id
                text: qsTr("%1 · OGS player %2").arg(root.account.username || "").arg(root.account.id || "")
            }
            CheckBox {
                id: myAccount; objectName: "ogsMyAccount"
                visible: !!root.account.id; enabled: !model.busy
                text: qsTr("This is my account — identify me as “Me”")
                Layout.fillWidth: true
                contentItem: Label {
                    text: myAccount.text
                    font: myAccount.font
                    wrapMode: Text.Wrap
                    leftPadding: myAccount.indicator.width + myAccount.spacing
                    verticalAlignment: Text.AlignVCenter
                }
            }
            Label { text: qsTr("Games completed between (UTC)") }
            RowLayout {
                Layout.fillWidth: true
                TextField {
                    id: sinceInput; objectName: "ogsSince"
                    Layout.fillWidth: true; enabled: !model.busy
                    placeholderText: "YYYY-MM-DD"
                    Accessible.name: qsTr("First completion date")
                }
                Label { text: qsTr("and") }
                TextField {
                    id: untilInput; objectName: "ogsUntil"
                    Layout.fillWidth: true; enabled: !model.busy
                    placeholderText: "YYYY-MM-DD"
                    Accessible.name: qsTr("Last completion date")
                }
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                text: qsTr("Already imported games are skipped. Existing analysis is kept. Private, unfinished, annulled and team games are excluded.")
            }
            ProgressBar { visible: model.busy; indeterminate: true; Layout.fillWidth: true }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap; visible: model.busy
                text: root.stopRequested ? qsTr("Stopping after the current request…") : model.status_message
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                visible: !!model.error_message
                text: model.error_message
            }
            Label {
                objectName: "ogsResult"
                Layout.fillWidth: true; wrapMode: Text.Wrap
                visible: root.hasResult && !model.busy
                text: qsTr("%1 added · %2 already present · %3 skipped · %4 issues%5")
                    .arg(root.summary.added || 0).arg(root.summary.existing || 0)
                    .arg(root.summary.skipped || 0).arg((root.summary.errors || []).length)
                    .arg(root.summary.cancelled ? qsTr(" · Stopped early") : root.summary.finished ? "" : qsTr(" · Incomplete"))
            }
            Label {
                Layout.fillWidth: true; wrapMode: Text.Wrap
                visible: root.hasResult && !model.busy
                text: qsTr("Saved games are in My games. Fetch again to retry any failures or get newly completed games. Analysis has not started.")
            }
            TextArea {
                Layout.fillWidth: true; readOnly: true; wrapMode: TextEdit.Wrap; selectByMouse: true
                visible: root.hasResult && !model.busy && (root.summary.errors || []).length > 0
                text: (root.summary.errors || []).join("\n\n")
            }
        }
    }
    footer: Flow {
        padding: 12; spacing: 8
        leftPadding: root.leftPadding
        rightPadding: root.rightPadding
        Button {
            objectName: "ogsGetGames"
            text: root.hasResult ? qsTr("Fetch again") : qsTr("Get games")
            enabled: !model.busy && !!root.account.id && myAccount.checked
            visible: !model.busy
            onClicked: { root.stopRequested = false; model.getGames(sinceInput.text, untilInput.text, myAccount.checked) }
        }
        Button {
            text: qsTr("Analysis options…")
            visible: !model.busy && (root.summary.game_ids || []).length > 0
            onClicked: { root.close(); root.analysisRequested(root.summary.game_ids) }
        }
        Button {
            objectName: "ogsStop"
            visible: model.busy; enabled: !root.stopRequested
            text: root.stopRequested ? qsTr("Stopping…") : qsTr("Stop")
            onClicked: { root.stopRequested = true; model.stop() }
        }
        Button { text: qsTr("Done"); visible: !model.busy; onClicked: root.close() }
    }
}
