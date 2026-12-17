"""Offscreen UI smoke test with a model stub; requires PySide6."""
import os, json, math
os.environ.setdefault("QT_QPA_PLATFORM","offscreen")
from pathlib import Path
from PySide6.QtCore import QObject, Property, Signal, Slot, QUrl, QPoint, QPointF, Qt
from PySide6.QtTest import QTest
from PySide6.QtGui import QGuiApplication
from PySide6.QtQuick import QQuickWindow
from PySide6.QtQml import QQmlEngine, QQmlComponent, qmlRegisterType
class Model(QObject):
    changed=Signal()
    @Property(str,notify=changed)
    def report_json(self):
        return json.dumps({"games":1,"entries":[{"game_id":1,"run_id":"saved","title":"Me — Other","date":"2026-11-20","colour":"Black","move":1,"distance":2.8,"loss":7.5,"played":"D16","best":"F14","candidate_gap":0.5,"visit_budget":1000,"root_visits":823,"best_candidate_visits":390,"played_candidate_visits":53,"rules":"japanese","komi":6.5,"board_size":19},{"game_id":1,"run_id":"saved","title":"Me — Other","date":"2026-11-20","colour":"Black","move":3,"distance":12,"loss":0.5,"played":"Q4","best":"D4","candidate_gap":None,"visit_budget":1000,"root_visits":941,"best_candidate_visits":341,"played_candidate_visits":None,"rules":"japanese","komi":6.5,"board_size":19}]})
    @Property(str,notify=changed)
    def error_message(self): return ""
    @Property(bool,notify=changed)
    def loading(self): return False
    @Slot(str,str,str)
    def refreshMap(self,p,f,t): self.changed.emit()
    @Slot(str,result=QUrl)
    def exportReport(self,p): return QUrl()
app=QGuiApplication([])
qmlRegisterType(Model,"org.bermuda.app",1,0,"HorrorsModel")
engine=QQmlEngine()
warnings=[]
engine.warnings.connect(lambda errors:warnings.extend(e.toString() for e in errors))
path=(Path(__file__).resolve().parents[1]/"bermuda-qt/src/qml").as_uri()
c=QQmlComponent(engine)
c.setData(('import QtQuick\nimport QtQuick.Controls\nimport "'+path+'" as Bermuda\nApplicationWindow { width:1100; height:900; visible:true; Bermuda.MoveMapDialog { parent:Overlay.overlay; projectPath:"/tmp/test"; selected:0; Component.onCompleted:open() } }').encode(),QUrl())
obj=c.create()
assert obj is not None,"\n".join(e.toString() for e in c.errors())
for _ in range(20): app.processEvents()
assert not warnings,"\n".join(warnings)
dialog = obj.findChild(QObject,"moveMapDialog")
plot = obj.findChild(QObject,"moveMapPlot")
point = plot.mapToScene(QPointF(52+2.8/12*(plot.width()-76),plot.height()-35-math.log1p(7.5)/math.log1p(8)*(plot.height()-65)))
QTest.mouseClick(obj, Qt.LeftButton, Qt.NoModifier, QPoint(round(point.x()),round(point.y())))
for _ in range(10): app.processEvents()
assert dialog.property("selected") == 0
scale = obj.findChild(QObject,"moveMapScale")
scale.setProperty("currentIndex",1)
for _ in range(10): app.processEvents()
point = plot.mapToScene(QPointF(52+2.8/12*(plot.width()-76),plot.height()-35-7.5/8*(plot.height()-65)))
QTest.mouseClick(obj, Qt.LeftButton, Qt.NoModifier, QPoint(round(point.x()),round(point.y())))
assert dialog.property("selected") == 0
assert not warnings,"\n".join(warnings)
print("Move map renders saved entries without QML warnings.")
obj.grabWindow().save("/tmp/bermuda-map-ui.png")
import shiboken6
shiboken6.delete(obj)
shiboken6.delete(engine)
