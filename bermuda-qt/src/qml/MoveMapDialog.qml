import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.bermuda.app
import "VisitCounts.js" as Visits
import "MoveMap.js" as Map

Dialog {
    leftPadding: 16
    rightPadding: 16
    id: dialog
    objectName: "moveMapDialog"
    property string projectPath: ""
    property string navigationError: ""
    property bool reloadOnOpen: true
    property int selected: -1
    property var report: { try { return JSON.parse(mapModel.report_json || "{}") } catch(e) { return ({}) } }
    readonly property var entries: report.entries || []
    readonly property var entry: entries[selected] || null
    readonly property real maxDistance: Math.max(5, Math.ceil(entries.reduce(function(m,e) { return Math.max(m,e.distance) },0)))
    readonly property real maxLoss: Math.max(lossLine.value+1, Math.ceil(entries.reduce(function(m,e) { return Math.max(m,e.loss) },0)))
    readonly property var counts: Map.counts(entries, distanceLine.value, lossLine.value)
    function quadrantText(index) {
        const n=counts.quadrants[index]
        return n + " (" + (counts.compared ? 100*n/counts.compared : 0).toFixed(1) + "%)"
    }
    signal investigate(var entry)
    function refresh() { selected = -1; navigationError = ""; mapModel.refreshMap(projectPath, fromDate.text.trim(), toDate.text.trim()) }
    function returnToCollection() { reloadOnOpen = false; open() }
    onOpened: { if (reloadOnOpen) refresh(); reloadOnOpen = true }
    onEntriesChanged: { selected = -1; plot.requestPaint() }
    parent: Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(1100, parent.width-32)
    height: Math.min(900, parent.height-32)
    title: qsTr("My games · Move map (experimental)")
    modal: true
    standardButtons: Dialog.Close
    HorrorsModel { id: mapModel }
    contentItem: ColumnLayout {
        spacing: 8
        Label { text: qsTr("Did I choose the area, but miss the move?"); font.bold: true; Layout.fillWidth: true; wrapMode: Text.Wrap }
        Flow {
            Layout.fillWidth: true; spacing: 8
            TextField { id: fromDate; placeholderText: qsTr("From YYYY-MM-DD"); maximumLength: 10; width: 180; enabled: !mapModel.loading }
            TextField { id: toDate; placeholderText: qsTr("To YYYY-MM-DD"); maximumLength: 10; width: 180; enabled: !mapModel.loading }
            Button { text: qsTr("Apply dates / refresh"); enabled: !mapModel.loading; onClicked: dialog.refresh() }
            Button { text: qsTr("All dates"); enabled: !mapModel.loading; onClicked: { fromDate.text = ""; toDate.text = ""; dialog.refresh() } }
        }
        Flow {
            Layout.fillWidth: true; spacing: 8
            Label { text: qsTr("Near: distance ≤"); height: distanceLine.height; verticalAlignment: Text.AlignVCenter }
            SpinBox { id: distanceLine; from: 0; to: 25; value: 3; editable: true; onValueChanged: plot.requestPaint() }
            Label { text: qsTr("Costly: loss ≥"); height: lossLine.height; verticalAlignment: Text.AlignVCenter }
            SpinBox { id: lossLine; from: 1; to: 100; value: 3; editable: true; onValueChanged: plot.requestPaint() }
            Label { text: qsTr("points"); height: lossLine.height; verticalAlignment: Text.AlignVCenter }
            ComboBox { id: lossScale; objectName: "moveMapScale"; model: [qsTr("Compressed loss scale"), qsTr("Linear loss scale")]; onCurrentIndexChanged: plot.requestPaint() }
        }
        Label {
            text: qsTr("%1 moves · %2 games · %3 awaiting analysis · %4 partial · %5 moves omitted (pass, missing recommendation or estimate) · %6 undated games excluded by dates")
                .arg(dialog.entries.length).arg(dialog.report.games || 0).arg(dialog.report.pending || 0).arg(dialog.report.partial || 0).arg(dialog.report.omitted || 0).arg(dialog.report.undated || 0)
            visible: !mapModel.loading; Layout.fillWidth: true; wrapMode: Text.Wrap
        }
        Label { visible: text.length > 0; text: dialog.navigationError || mapModel.error_message || (dialog.report.needs_names ? qsTr("Set up your player names first.") : !mapModel.loading && !dialog.entries.length ? qsTr("No plottable moves in this period. Saved before-and-after estimates and a point recommendation are needed.") : ""); color: "#a42d30"; Layout.fillWidth: true; wrapMode: Text.Wrap }
        BusyIndicator { running: mapModel.loading; visible: running; Layout.alignment: Qt.AlignHCenter }
        GridLayout {
            columns: 2; Layout.fillWidth: true
            Label { text: qsTr("Nearby / costly: %1").arg(dialog.quadrantText(0)); Layout.fillWidth: true; wrapMode: Text.Wrap }
            Label { text: qsTr("Elsewhere / costly: %1").arg(dialog.quadrantText(1)); Layout.fillWidth: true; wrapMode: Text.Wrap }
            Label { text: qsTr("Nearby / small loss: %1").arg(dialog.quadrantText(2)); Layout.fillWidth: true; wrapMode: Text.Wrap }
            Label { text: qsTr("Elsewhere / small loss: %1").arg(dialog.quadrantText(3)); Layout.fillWidth: true; wrapMode: Text.Wrap }
        }
        Label { text: qsTr("Percentages of %1 moves differing from the recommendation. Purple diamonds: %2 exact matches, counted separately.").arg(dialog.counts.compared).arg(dialog.counts.matched); Layout.fillWidth: true; wrapMode: Text.Wrap }
        Label { text: lossScale.currentIndex === 0 ? qsTr("Estimated points lost ↑ · compressed spacing, actual point labels") : qsTr("Estimated points lost ↑ · linear scale"); font.bold: true; Layout.fillWidth: true; wrapMode: Text.Wrap }
        Canvas {
            id: plot
            objectName: "moveMapPlot"
            Layout.fillWidth: true; Layout.fillHeight: true; Layout.minimumHeight: 180
            function px(e) { return 52 + e.distance/dialog.maxDistance * Math.max(1,width-76) }
            function py(e) { return height-35 - Map.fraction(e.loss,dialog.maxLoss,lossScale.currentIndex === 0) * Math.max(1,height-65) }
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            onPaint: {
                const c = getContext("2d"), left=52, right=width-24, top=30, bottom=height-35
                c.clearRect(0,0,width,height)
                c.fillStyle = "white"; c.fillRect(0,0,width,height)
                const x=Math.min(right,px({distance:distanceLine.value})), y=py({loss:lossLine.value})
                c.fillStyle="#fff2e6"; c.fillRect(left,top,x-left,y-top)
                c.fillStyle="#fbe9eb"; c.fillRect(x,top,right-x,y-top)
                c.fillStyle="#e8f3ef"; c.fillRect(left,y,x-left,bottom-y)
                c.fillStyle="#edf3fa"; c.fillRect(x,y,right-x,bottom-y)
                c.font="11px sans-serif"; c.fillStyle="#555"
                c.fillText(qsTr("Nearby / costly"),left+5,17); c.fillText(qsTr("Elsewhere / costly"),Math.max(left+140,right-125),17)
                Map.ticks(dialog.maxLoss,lossScale.currentIndex === 0).forEach(function(value) {
                    const yy=py({loss:value})
                    c.strokeStyle="#dce1e5";c.beginPath();c.moveTo(left,yy);c.lineTo(right,yy);c.stroke()
                    c.fillStyle="#444";c.fillText(Number.isInteger(value) ? String(value) : value.toFixed(1),5,yy+4)
                })
                for(let i=0;i<=4;++i) {
                    const xx=left+(right-left)*i/4
                    c.fillStyle="#444";c.fillText((dialog.maxDistance*i/4).toFixed(1),xx-8,height-10)
                }
                c.strokeStyle="#777";c.setLineDash([5,4]);c.beginPath();c.moveTo(x,top);c.lineTo(x,bottom);c.moveTo(left,y);c.lineTo(right,y);c.stroke();c.setLineDash([])
                dialog.entries.forEach(function(e,i) {
                    c.fillStyle=i===dialog.selected ? "#111" : e.distance===0 ? "#7952a3" : e.loss>=lossLine.value ? "#ad4a50" : "#298779"
                    c.globalAlpha=i===dialog.selected ? 1 : 0.5
                    const xx=px(e), yy=py(e), r=i===dialog.selected ? 6 : 3
                    c.beginPath()
                    if(e.distance===0) {c.moveTo(xx,yy-r-1);c.lineTo(xx+r+1,yy);c.lineTo(xx,yy+r+1);c.lineTo(xx-r-1,yy);c.closePath()}
                    else c.arc(xx,yy,r,0,Math.PI*2)
                    c.fill()
                });c.globalAlpha=1
            }
            MouseArea {
                anchors.fill: parent
                onClicked: function(mouse) {
                    const hits=[]
                    dialog.entries.forEach(function(e,i) { if(Math.hypot(plot.px(e)-mouse.x,plot.py(e)-mouse.y)<=9) hits.push(i) })
                    if(hits.length) dialog.selected=hits[(hits.indexOf(dialog.selected)+1)%hits.length]
                    else dialog.selected=-1
                    plot.requestPaint()
                }
            }
        }
        Label { text: qsTr("Distance from KataGo’s first candidate → (grid spacings, straight line)"); Layout.fillWidth:true; wrapMode:Text.Wrap }
        Label { text: qsTr("Click a dot to select it; click again to cycle overlapping moves. Small-loss regions are below the dashed line."); Layout.fillWidth:true; wrapMode:Text.Wrap }
        Frame {
            Layout.fillWidth:true
            contentItem: ColumnLayout {
                Label { text: dialog.entry ? dialog.entry.title+" · "+(dialog.entry.date || qsTr("Undated"))+" · "+qsTr("move %1 · You: %2").arg(dialog.entry.move).arg(dialog.entry.colour) : qsTr("Select a move to investigate."); font.bold:true; wrapMode:Text.Wrap; Layout.fillWidth:true }
                Label { visible: !!dialog.entry; text: dialog.entry ? qsTr("Played %1 · Recommendation %2 · Distance %3 · Estimated loss %4 points").arg(dialog.entry.played).arg(dialog.entry.best).arg(dialog.entry.distance.toFixed(1)).arg(dialog.entry.loss.toFixed(1)) : ""; wrapMode:Text.Wrap; Layout.fillWidth:true }
                Label {
                    visible: !!dialog.entry
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: dialog.entry ? (dialog.entry.candidate_gap === null
                        ? qsTr("Your move was not among the saved candidates.")
                        : qsTr("Also a saved candidate: %1 points behind the first choice in that search.").arg(dialog.entry.candidate_gap.toFixed(1)))
                        + " · " + Visits.position(dialog.entry)
                        + qsTr(" · %1 · komi %2 · %3×%3").arg(dialog.entry.rules).arg(dialog.entry.komi).arg(dialog.entry.board_size) : ""
                    ToolTip.visible: visitHover.hovered && visible
                    ToolTip.text: dialog.entry ? Visits.candidates(dialog.entry) : ""
                    Accessible.description: ToolTip.text
                    HoverHandler { id: visitHover }
                }
                Label { visible: !!dialog.entry && dialog.entry.distance === 0; text: qsTr("You played the saved recommendation. This before-and-after score change is an estimate revision, not evidence that you chose a different move."); color: "#7952a3"; Layout.fillWidth: true; wrapMode: Text.Wrap }
                Button { text: qsTr("Investigate on board"); enabled: !!dialog.entry && !mapModel.loading; onClicked: dialog.investigate(dialog.entry) }
            }
        }
        Button { id: about; text: qsTr("About this experiment"); checkable:true }
        Label { visible: about.checked; text: qsTr("Distance is geometric, not a measure of strategic purpose. Nearby moves may serve different groups; distant moves may be equally good. Thresholds are adjustable study aids, not grades. Loss uses consecutive saved position estimates; estimated gains are plotted at zero and remain signed in the selected details. Candidate differences come from the earlier search and may disagree. Compressed scaling uses log(1 + loss) and retains zero. Exact matches remain plotted but are excluded from quadrant percentages. All visit budgets are included. No new KataGo runs."); Layout.fillWidth:true; wrapMode:Text.Wrap }
    }
}
