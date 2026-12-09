// One asynchronous database scan at a time, walking the active game line.
// Callbacks keep navigation and UI details out of the search state machine.
function create(callbacks) {
    var active = false;
    var waiting = false;
    var issuing = false;
    var cancelled = false;
    var generation = 0;
    var move = -1;
    var lastMiss = null;

    function finish(reason, error) {
        if (!active) return;
        active = false;
        waiting = false;
        ++generation;
        callbacks.finished(reason, move, error || "");
    }

    function scheduleStep() {
        var ticket = generation;
        callbacks.later(function() {
            if (!active || ticket !== generation) return;
            if (cancelled) { finish("cancelled"); return; }
            if (move <= 0) { finish("exhausted"); return; }
            --move;
            try {
                var fingerprint = callbacks.position(move);
                // An unchanged area cannot match if the last scan missed it.
                if (lastMiss !== null && fingerprint === lastMiss) {
                    scheduleStep();
                    return;
                }
                lastMiss = fingerprint;
                waiting = true;
                issuing = true;
                var started = callbacks.search(move);
                issuing = false;
                if (!started) finish("error", callbacks.error());
            } catch (error) {
                issuing = false;
                finish("error", String(error));
            }
        });
    }

    return {
        start: function(startMove) {
            if (active || startMove <= 0) return false;
            active = true;
            cancelled = false;
            lastMiss = null;
            move = startMove;
            ++generation;
            scheduleStep();
            return true;
        },
        complete: function(found, wasCancelled, error) {
            // Model resets while dispatching are not search completions.
            if (!active || !waiting || issuing) return;
            waiting = false;
            if (cancelled || wasCancelled) finish("cancelled");
            else if (error) finish("error", error);
            else if (found) finish("found");
            else scheduleStep();
        },
        cancel: function() {
            if (!active || cancelled) return;
            cancelled = true;
            if (waiting) callbacks.cancelSearch();
            else finish("cancelled");
        }
    };
}

function fingerprint(stonesJson, left, top, right, bottom) {
    return JSON.parse(stonesJson).filter(function(stone) {
        return stone.x >= left && stone.x <= right
            && stone.y >= top && stone.y <= bottom;
    }).map(function(stone) {
        return stone.x + ":" + stone.y + ":" + stone.color;
    }).sort().join(";");
}
