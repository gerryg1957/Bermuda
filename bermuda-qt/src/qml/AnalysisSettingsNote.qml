import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ColumnLayout {
    id: note
    required property var settings
    visible: !!settings && !!settings.mixed
    Layout.fillWidth: true
    Button {
        id: details
        flat: true
        checkable: true
        text: qsTr("Mixed analysis settings") + (checked ? " ▴" : " ▾")
    }
    Label {
        visible: details.checked
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        text: note.settings ? qsTr("Visit budgets: %1 · Engine builds: %2 · Networks: %3 · Configurations: %4. Differences can affect estimates.")
            .arg(note.settings.visits.join(", ")).arg(note.settings.engines)
            .arg(note.settings.networks).arg(note.settings.configs) : ""
    }
}
