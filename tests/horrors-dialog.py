"""Offscreen UI smoke test with a model stub; requires PySide6."""
import os, json
os.environ.setdefault("QT_QPA_PLATFORM","offscreen")
from pathlib import Path
from PySide6.QtCore import QObject, Property, Signal, Slot, QUrl
from PySide6.QtGui import QGuiApplication
from PySide6.QtQuick import QQuickWindow
from PySide6.QtQml import QQmlEngine, QQmlComponent, qmlRegisterType
class Model(QObject):
    changed=Signal()
    @Property(str,notify=changed)
    def report_json(self):
        return json.dumps({"games":1,"entries":[{"key":"1:1","title":"Me — Other","date":"2026-11-20","colour":"Black","move":1,"black_rank":"7k","white_rank":"6k","played":"D16","best":"Q16","loss":4.5,"win_before":0.7,"win_after":0.5,"already_unlikely":False,"visit_budget":1000,"root_visits":823,"best_candidate_visits":390,"played_candidate_visits":53,"rules":"japanese","komi":6.5,"svg":'<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400"><rect width="400" height="400" fill="tan"/></svg>'}]})
    @Property(str,notify=changed)
    def error_message(self): return ""
    @Property(bool,notify=changed)
    def loading(self): return False
    @Slot(str,str)
    def refresh(self,p,o): self.changed.emit()
    @Slot(str,result=QUrl)
    def exportReport(self,p): return QUrl()
app=QGuiApplication([])
qmlRegisterType(Model,"org.bermuda.app",1,0,"HorrorsModel")
engine=QQmlEngine()
warnings=[]
engine.warnings.connect(lambda errors:warnings.extend(e.toString() for e in errors))
path=(Path(__file__).resolve().parents[1]/"bermuda-qt/src/qml").as_uri()
c=QQmlComponent(engine)
c.setData(('import QtQuick\nimport QtQuick.Controls\nimport "'+path+'" as Bermuda\nApplicationWindow { width:1100; height:900; visible:true; Bermuda.HorrorsDialog { parent:Overlay.overlay; projectPath:"/tmp/test"; Component.onCompleted:open() } }').encode(),QUrl())
obj=c.create()
assert obj is not None,"\n".join(e.toString() for e in c.errors())
for _ in range(20): app.processEvents()
assert not warnings,"\n".join(warnings)
print("Chamber dialog renders a saved entry without QML warnings.")
obj.grabWindow().save("/tmp/bermuda-horrors-ui.png")
import shiboken6
shiboken6.delete(obj)
shiboken6.delete(engine)
