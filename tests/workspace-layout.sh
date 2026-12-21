#!/bin/bash
# Compile the real Main.qml with a test driver in a disposable source copy.
# Use a separate build cache so the driver never enters the normal binary.
set -eu
cd "$(dirname "$0")/.."
fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT
mkdir "$fixture/bermuda-qt"
cp Cargo.toml Cargo.lock "$fixture"
ln -s "$PWD/src" "$PWD/data" "$fixture/"
cp -r bermuda-qt/{Cargo.toml,build.rs,src} "$fixture/bermuda-qt/"
python3 - "$fixture/bermuda-qt/src/qml/Main.qml" <<'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1])
source = path.read_text()
marker = '                    console.info("BERMUDA_STARTUP_OK")'
assert source.count(marker) == 1
source = source.replace(marker, '''
                    root.startupMode = "ready"
                    if (!openStudySgfPath(root.localPathFromUrl(urlForTest()), "fixture", "test"))
                        throw new Error("Study open failed")
                    root.width = 1500
                    root.height = 850
                    checks.start()
                    return''')
path.write_text(source[:source.rindex('}')] + '''
    function urlForTest() {
        return Qt.application.arguments[Qt.application.arguments.indexOf("--smoke-sgf-url") + 1]
    }
    Timer {
        id: checks
        interval: 200
        repeat: true
        property int step: 0
        property real originalTreeWidth
        property real scroll
        function check(ok, message) {
            if (!ok) throw new Error("step " + step + " " + message)
        }
        onTriggered: {
            try {
                check(goBoard.width === goBoard.height && goBoard.width > 280 && moveSlider.width > 0, "board")
                check(sgfTreeFrame.visible && sgfTreeFrame.width >= 180 && sourceCommentSection.height >= 120, "centre")
                check(sgfTreeFrame.height + sourceCommentSection.height <= centreSplit.height, "vertical split")
                check(reviewViewport.visible === (step === 1 || step === 2 || step === 5 || step === 6), "mode")
                check(studyHeading.visible && studyToolsButton.visible === reviewViewport.visible, "Study heading and tools")
                check(!gameController.whole_game_busy && !returnToJosekiButton.visible, "idle controls")
                if (reviewViewport.visible)
                    check(!studyPane.enabled && reviewViewport.width === studyPane.width, "covered input")
                if (step === 0) {
                    originalTreeWidth = sgfTreeFrame.width
                    sgfTreeFlick.contentY = 100
                    scroll = sgfTreeFlick.contentY
                    root.trialTool("katago")
                    check(gameAnalysisButton.visible && !savedAnalysisButton.visible, "analysis actions")
                    gameAnalysisButton.click()
                } else if (step === 1) {
                    check(scroll === sgfTreeFlick.contentY && scroll > 0, "scroll")
                    check(originalTreeWidth === sgfTreeFrame.width, "tree resized on entry")
                    root.selectTreeNode(2)
                } else if (step === 2) {
                    check(wholeGameReview.selectedTurn === 2 && gameController.source_comment === "main", "recorded")
                    wholeGameReview.choosingOwnMove = true
                    root.selectTreeNode(3)
                } else if (step === 3) {
                    check(!wholeGameReview.inTrial && gameController.source_comment === "variation", "sibling")
                    root.width = 900
                    root.height = 600
                } else if (step === 4) {
                    check(root.width === 900 && sgfTreeFrame.width < originalTreeWidth, "minimum window")
                    root.trialTool("katago")
                    check(gameAnalysisButton.visible && !savedAnalysisButton.visible, "analysis actions")
                    gameAnalysisButton.click()
                } else if (step === 5) {
                    root.font.pixelSize = 21
                    root.width = 1024
                    root.height = 700
                } else if (step === 6) {
                    check(reviewViewport.contentWidth <= reviewViewport.availableWidth, "scroll range")
                    root.selectTreeNode(2)
                } else if (step === 7) {
                    check(gameController.source_comment === "main", "return from variation")
                    scroll = sgfTreeFlick.contentY
                    root.trialTool("katago")
                    check(gameAnalysisButton.visible && !savedAnalysisButton.visible, "analysis actions")
                    gameAnalysisButton.click()
                    check(!wholeGameReview.positionOnly && reviewViewport.visible, "reopen")
                    studyToolsButton.click()
                } else if (step === 8) {
                    check(scroll === sgfTreeFlick.contentY && gameController.source_comment === "main", "tools round trip")
                    root.trialTool("katago")
                    gameController.savedAnalysisAvailable(katagoPanel.lookup - 1, true, true)
                    check(!savedAnalysisButton.visible && !katagoPanel.savedPosition, "late lookup")
                    gameController.savedAnalysisAvailable(katagoPanel.lookup, true, false)
                    check(savedAnalysisButton.visible && !katagoPanel.savedPosition, "saved scope")
                    savedAnalysisButton.click()
                    check(!wholeGameReview.positionOnly && reviewViewport.visible && !gameController.whole_game_busy, "saved entry")
                    wholeGameReview.back()
                    analysisSettingsButton.click()
                    check(katagoVisitBudgetSpinBox.visible && !reviewViewport.visible, "settings")
                    positionAnalysisButton.click()
                    check(wholeGameReview.positionOnly && reviewViewport.visible, "position in Study")
                    check(!gameController.whole_game_busy, "position waits for start")
                    wholeGameReview.back()
                } else {
                    check(gameController.source_comment === "main", "position Back")
                    console.info("WORKSPACE_OK")
                    Qt.quit()
                }
                step++
            } catch (e) { console.error(e); Qt.exit(1) }
        }
    }
}
''')
PY
target="$PWD/target/workspace-check"
cargo build --locked --manifest-path "$fixture/Cargo.toml" --target-dir "$target" -p bermuda-qt
export HOME="$fixture" XDG_CONFIG_HOME="$fixture" XDG_DATA_HOME="$fixture" XDG_CACHE_HOME="$fixture"
export QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1
# Long enough to scroll. Both siblings are at move two.
printf '(;SZ[19]PB[Black]PW[White];B[dd](;W[pp]C[main])(;W[qq]C[variation]' > "$fixture/test.sgf"
printf ';B[];W[]%.0s' {1..35} >> "$fixture/test.sgf"
printf '))' >> "$fixture/test.sgf"
timeout 20 "$target/debug/bermuda-qt" --smoke-test --smoke-sgf-url "file://$fixture/test.sgf" > "$fixture/log" 2>&1 || { cat "$fixture/log"; exit 1; }
cat "$fixture/log"
grep -q WORKSPACE_OK "$fixture/log"
! grep -E 'Binding loop|TypeError|ReferenceError|Cannot assign' "$fixture/log"
