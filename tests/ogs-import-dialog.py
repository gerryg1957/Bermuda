"""Exercise the actual OGS dialog with a fake model, without any network access.
QT_QPA_PLATFORM=offscreen python3 tests/ogs-import-dialog.py
"""
import os
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
from pathlib import Path
import json
from PySide6.QtCore import QObject, Property, Signal, Slot, QUrl, QMetaObject
from PySide6.QtGui import QGuiApplication, QFont
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtQuick import QQuickItem
from PySide6.QtTest import QTest

class Model(QObject):
    changed = Signal()
    def __init__(self):
        super().__init__()
        self.values = dict(busy=False, account_json="", settings_json="", result_json="", error_message="", status_message="")
        self.calls = []
    def field(name, typ=str, notify=changed):
        return Property(typ, lambda self: self.values[name], notify=notify)
    busy = field("busy", bool)
    account_json = field("account_json")
    settings_json = field("settings_json")
    result_json = field("result_json")
    error_message = field("error_message")
    status_message = field("status_message")
    def set(self, **values):
        self.values.update(values); self.changed.emit()
    @Slot()
    def loadSettings(self):
        self.set(account_json="", settings_json="", result_json="")
    @Slot()
    def clearAccount(self):
        self.set(account_json="")
    @Slot(str)
    def findAccount(self, text):
        self.calls.append(("find", text))
        self.set(account_json=json.dumps(dict(id=123, username="test-user")))
    @Slot(str, str, bool)
    def getGames(self, start, end, own):
        self.calls.append(("get", start, end, own))
        self.set(busy=True, status_message="Getting game 123…")
    @Slot()
    def stop(self):
        self.calls.append(("stop",))

app = QGuiApplication([])
model = Model()
engine = QQmlApplicationEngine()
engine.rootContext().setContextProperty("fakeOgs", model)
folder = (Path(__file__).resolve().parents[1] / "bermuda-qt/src/qml").as_uri()
warnings = []
engine.warnings.connect(lambda errors: warnings.extend(e.toString() for e in errors))
engine.loadData(('''import QtQuick
import QtQuick.Controls
import "''' + folder + '''" as Bermuda
ApplicationWindow {
    width: 1000; height: 850; visible: true
    Bermuda.OgsImportDialog { objectName: "dialog"; model: fakeOgs }
}''').encode(), QUrl())
assert engine.rootObjects(), warnings
window = engine.rootObjects()[0]
dialog = window.findChild(QObject, "dialog")
def item(name):
    result = dialog.findChild(QQuickItem, name)
    assert result is not None, name
    return result
def invoke(obj, method):
    assert QMetaObject.invokeMethod(obj, method)
    QTest.qWait(30)

invoke(dialog, "openImport")
assert not item("ogsGetGames").isEnabled()
item("ogsAccountInput").setProperty("text", "test-user")
invoke(item("ogsFindAccount"), "clicked")
assert model.calls[-1] == ("find", "test-user")
assert not item("ogsGetGames").isEnabled(), "Finding an account must not identify it as Me automatically"
item("ogsMyAccount").setProperty("checked", True)
item("ogsSince").setProperty("text", "2026-12-01")
item("ogsUntil").setProperty("text", "2026-12-11")
invoke(item("ogsGetGames"), "clicked")
assert model.calls[-1] == ("get", "2026-12-01", "2026-12-11", True)
assert not item("ogsAccountInput").isEnabled()
assert not item("ogsSince").isEnabled()
assert not item("ogsGetGames").isVisible()
invoke(item("ogsStop"), "clicked")
assert model.calls[-1] == ("stop",)
assert not item("ogsStop").isEnabled()
model.set(busy=False, result_json=json.dumps(dict(added=1, existing=1, cancelled=True, errors=["Game 9: temporary network failure"], game_ids=[42])))
QTest.qWait(30)
assert "Stopped early" in item("ogsResult").property("text")
assert item("ogsGetGames").property("text") == "Fetch again"

for width, height, point_size in [(1000, 850, 12), (640, 650, 14), (640, 650, 20)]:
    window.setWidth(width); window.setHeight(height)
    font = QFont(); font.setPointSize(point_size); app.setFont(font); window.setProperty("font", font)
    QTest.qWait(100)
    footer = dialog.property("footer")
    assert footer.height() > 0
    assert dialog.property("height") <= height
    for control in footer.childItems():
        if control.isVisible():
            assert control.y() + control.height() <= footer.height() + 1
            assert control.x() + control.width() <= footer.width() + 1

item("ogsAccountInput").setProperty("text", "someone-else")
invoke(item("ogsAccountInput"), "textEdited")
assert not item("ogsGetGames").isEnabled(), "Editing username must invalidate the confirmed identity"
assert not warnings, warnings
print("PASS: account confirmation, date range, busy controls, stop/retry, identity invalidation and compact dialog at three sizes")
window.close()
del engine
