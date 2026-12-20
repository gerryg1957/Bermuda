import QtCore
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.bermuda.app
import "VisitCounts.js" as Visits

Dialog {
    leftPadding: 16
    rightPadding: 16
    id: dialog
    title: qsTr("My games · Chamber of Horrors")
    modal: true
    width: Math.min(parent.width - 32, 1100)
    height: parent.height - 48
    anchors.centerIn: parent
    standardButtons: Dialog.Close
    property string projectPath: ""
    signal investigate(var entry)
    property var report: {
        try { return JSON.parse(horrorModel.report_json || "{}") } catch (e) { return ({}) }
    }
    property var reviewed: {
        try { return JSON.parse(prefs.reviewedJson || "{}") } catch(e) { return ({}) }
    }
    property bool dirty: false
    property string navigationError: ""
    Settings {
        id: prefs
        location: StandardPaths.writableLocation(StandardPaths.ConfigLocation) + "/moyodb.ini"
        category: "ChamberOfHorrors"
        property string reviewedJson: "{}"
        property int minimumLoss: 10
    }
    HorrorsModel { id: horrorModel }
    function key(entry) { return projectPath + "|" + entry.key }
    function mark(entry, checked) {
        const copy = Object.assign({}, reviewed)
        if (checked) copy[key(entry)] = true
        else delete copy[key(entry)]
        prefs.reviewedJson = JSON.stringify(copy)
        if (hideReviewed.checked) dirty = true
    }
    readonly property int threshold: prefs.minimumLoss
    property var lapseIds: []
    property var savedControls: null
    function showCollection(ids) {
        if (savedControls) {
            order.currentIndex = savedControls.order
            onePerGame.checked = savedControls.one
            hideReviewed.checked = savedControls.hide
            savedControls = null
        }
        lapseIds = ids
        if (ids.length) {
            savedControls = {order:order.currentIndex, one:onePerGame.checked, hide:hideReviewed.checked}
            order.currentIndex = 0
            onePerGame.checked = false
            hideReviewed.checked = false
        }
        open()
    }
    function refresh() {
        navigationError = ""
        const hidden = []
        if (hideReviewed.checked) {
            const prefix = projectPath + "|"
            Object.keys(reviewed).forEach(function(k) {
                if (k.indexOf(prefix) === 0) hidden.push(k.slice(prefix.length))
            })
        }
        horrorModel.refresh(projectPath, JSON.stringify({game_ids:lapseIds,
            from:lapseIds.length ? "" : fromDate.text.trim(), to:lapseIds.length ? "" : toDate.text.trim(),
            limit:count.value, min_loss:minimumLoss.value, by_win:order.currentIndex === 1, one_per_game:onePerGame.checked, hidden:hidden}))
        dirty = false
    }
    function setPeriod() {
        const today = new Date()
        toDate.text = ""
        fromDate.text = ""
        if (period.currentIndex === 1 || period.currentIndex === 2) {
            toDate.text = Qt.formatDate(today, "yyyy-MM-dd")
            const start = new Date(today)
            start.setDate(start.getDate() - (period.currentIndex === 1 ? 29 : 89))
            fromDate.text = Qt.formatDate(start, "yyyy-MM-dd")
        }
        dirty = true
    }
    property bool reloadOnOpen: true
    function returnToCollection() {
        reloadOnOpen = false
        open()
    }
    onOpened: {
        if (reloadOnOpen) refresh()
        reloadOnOpen = true
    }
    contentItem: ColumnLayout {
        Label {
            text: qsTr("Explore your costly moves and what you could have played instead.")
            wrapMode: Text.Wrap; Layout.fillWidth: true
        }
        Flow {
            Layout.fillWidth: true; spacing: 8
            enabled: !horrorModel.loading
            Label { visible: dialog.lapseIds.length > 0; text: qsTr("Report Card · games with lapses"); topPadding: 10 }
            ComboBox { id: period; visible: !dialog.lapseIds.length; model: ["All games", "Last 30 days", "Last 90 days", "Custom dates"]; onActivated: dialog.setPeriod() }
            TextField { id: fromDate; visible: !dialog.lapseIds.length; width: 145; placeholderText: "From YYYY-MM-DD"; enabled: period.currentIndex === 3; onTextChanged: dialog.dirty = true }
            TextField { id: toDate; visible: !dialog.lapseIds.length; width: 145; placeholderText: "To YYYY-MM-DD"; enabled: period.currentIndex === 3; onTextChanged: dialog.dirty = true }
            Label { text: qsTr("Minimum loss (points):"); topPadding: 10 }
            SpinBox {
                id: minimumLoss
                from: 1; to: 100; value: prefs.minimumLoss; editable: true
                onValueModified: { prefs.minimumLoss = value; dialog.dirty = true }
            }
            Label { text: qsTr("Positions:"); topPadding: 10 }
            SpinBox { id: count; from: 1; to: 200; value: 20; editable: true; onValueModified: dialog.dirty = true }
            ComboBox { id: order; implicitWidth: 210; model: ["Estimated points lost", "Win-chance drop"]; onActivated: dialog.dirty = true }
            CheckBox { id: onePerGame; text: qsTr("One per game"); checked: true; onToggled: dialog.dirty = true }
            CheckBox { id: hideReviewed; text: qsTr("Hide reviewed"); onToggled: dialog.dirty = true }
            Button { text: dialog.dirty ? qsTr("Update collection") : qsTr("Refresh"); onClicked: dialog.refresh() }
            Button {
                text: qsTr("Print / save PDF…")
                enabled: !dialog.dirty && (dialog.report.entries || []).length > 0
                onClicked: {
                    const url = horrorModel.exportReport(dialog.projectPath)
                    if (url.toString().length) Qt.openUrlExternally(url)
                }
            }
        }
        Label {
            Layout.fillWidth: true; wrapMode: Text.Wrap
            text: dialog.navigationError || horrorModel.error_message || (dialog.report.needs_names ? qsTr("Use Manage names in My games to tell Bermuda which player names are yours.") :
                horrorModel.loading ? qsTr("Reading saved analysis…") :
                [qsTr("Positions shown: %1 of %2").arg((dialog.report.entries || []).length).arg(dialog.report.available || 0),
                 qsTr("Games selected: %1").arg(dialog.report.games || 0),
                 dialog.report.pending ? qsTr("%1 awaiting analysis").arg(dialog.report.pending) : "",
                 dialog.report.partial ? qsTr("%1 partially analysed").arg(dialog.report.partial) : "",
                 dialog.report.different ? qsTr("%1 with different settings").arg(dialog.report.different) : ""].filter(Boolean).join(" · "))
        }
        Label {
            Layout.fillWidth: true; wrapMode: Text.Wrap
            text: qsTr("Square: your played move. A: engine recommendation. Uses complete analysis. No new KataGo runs.")
                + (dialog.lapseIds.length ? "" : qsTr(" Undated games appear only with All games."))
                + qsTr(" Print opens in your browser.")
        }
        AnalysisSettingsNote { settings: dialog.report.settings }
        Label { visible: dialog.dirty; text: qsTr("Options changed — update the collection to apply them.") }
        BusyIndicator { running: horrorModel.loading; visible: running; Layout.alignment: Qt.AlignHCenter }
        ListView {
            Layout.fillWidth: true; Layout.fillHeight: true
            clip: true; spacing: 12
            model: dialog.report.entries || []
            ScrollBar.vertical: ScrollBar {}
            delegate: Frame {
                id: card
                required property var modelData
                width: ListView.view.width
                height: cardContents.implicitHeight + topPadding + bottomPadding
                RowLayout {
                    id: cardContents
                    anchors.fill: parent
                    Image {
                        Layout.preferredWidth: Math.min(340, dialog.width * 0.4)
                        Layout.preferredHeight: Layout.preferredWidth
                        source: "data:image/svg+xml;charset=utf-8," + encodeURIComponent(modelData.svg)
                        fillMode: Image.PreserveAspectFit
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        Label { text: modelData.title; font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                        Label { text: (modelData.date || qsTr("Date unknown")) + " · " + qsTr("You: %1 · Before move %2").arg(modelData.colour).arg(modelData.move); wrapMode: Text.Wrap; Layout.fillWidth: true }
                        Label { text: qsTr("Ranks: Black %1 · White %2").arg(modelData.black_rank || "unknown").arg(modelData.white_rank || "unknown") }
                        Label { text: qsTr("Played: %1 · Recommendation: %2").arg(modelData.played).arg(modelData.best || "not saved"); font.bold: true; wrapMode: Text.Wrap; Layout.fillWidth: true }
                        Label { text: qsTr("Estimated loss: %1 points\nWin chance: %2% → %3%").arg(modelData.loss.toFixed(1)).arg((modelData.win_before*100).toFixed(1)).arg((modelData.win_after*100).toFixed(1)) }
                        Label { visible: modelData.already_unlikely; text: qsTr("Win estimate was already at or below 5%."); wrapMode: Text.Wrap; Layout.fillWidth: true }
                        Label {
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            text: Visits.position(card.modelData) + qsTr(" · %1 · komi %2").arg(card.modelData.rules).arg(card.modelData.komi)
                            ToolTip.visible: visitHover.hovered
                            ToolTip.text: Visits.candidates(card.modelData)
                            Accessible.description: ToolTip.text
                            HoverHandler { id: visitHover }
                        }
                        Button { text: qsTr("Investigate"); onClicked: dialog.investigate(modelData) }
                        CheckBox { text: qsTr("Reviewed"); checked: dialog.reviewed[dialog.key(modelData)] === true; onToggled: dialog.mark(modelData, checked) }
                    }
                }
            }
            Label { anchors.centerIn: parent; visible: !horrorModel.loading && !horrorModel.error_message.length && !dialog.report.needs_names && !(dialog.report.entries || []).length; text: qsTr("No positions meet this threshold and these filters. Try a lower minimum loss or a wider period."); wrapMode: Text.Wrap }
        }
    }
}
