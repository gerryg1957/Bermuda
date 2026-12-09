const fs = require('fs'), vm = require('vm'), assert = require('node:assert/strict');
const source = fs.readFileSync('bermuda-qt/src/qml/PreviousMatch.js', 'utf8');
const api = {}; vm.createContext(api); vm.runInContext(source, api);

function harness(options = {}) {
    const pending = [], positions = [], searches = [], finishes = [];
    let cancels = 0;
    const run = api.create({
        later: fn => pending.push(fn),
        position: move => {
            positions.push(move);
            if (options.positionError) throw Error('cannot navigate');
            return options.patterns ? options.patterns[move] : String(move);
        },
        search: move => {
            searches.push(move);
            // Clearing the target model can emit a synchronous false signal.
            run.complete(true, false, '');
            return !options.startError;
        },
        error: () => 'database unavailable',
        cancelSearch: () => ++cancels,
        finished: (reason, move, error) => finishes.push({reason, move, error})
    });
    return {run, pending, positions, searches, finishes,
        step: () => { assert(pending.length); pending.shift()(); },
        drain: () => { while (pending.length) pending.shift()(); },
        cancels: () => cancels};
}

// Nearest earlier match wins: don't inspect later candidates or rank results.
let h = harness(); assert(h.run.start(5)); h.step();
assert.deepEqual(h.searches, [4]); assert.equal(h.finishes.length, 0);
h.run.complete(false, false, ''); h.step(); h.run.complete(true, false, ''); h.drain();
assert.deepEqual(h.searches, [4,3]); assert.equal(h.finishes[0].reason, 'found');
assert.equal(h.finishes[0].move, 3);
h.run.complete(false, false, ''); assert.equal(h.finishes.length, 1);

// Unchanged local patterns/pass moves are skipped only after a proved miss.
h = harness({patterns: {4:'same',3:'same',2:'same',1:'different',0:'empty'}});
h.run.start(5); h.step(); h.run.complete(false, false, ''); h.drain();
assert.deepEqual(h.positions, [4,3,2,1]); assert.deepEqual(h.searches, [4,1]);
h.run.complete(false, false, ''); h.step(); h.run.complete(false, false, ''); h.drain();
assert.deepEqual(h.searches, [4,1,0]); assert.equal(h.finishes[0].reason, 'exhausted');
assert.equal(h.run.start(0), false);

// Cancel before dispatch, during the worker, and between scans.
h = harness(); h.run.start(10); h.run.cancel(); h.drain();
assert.deepEqual(h.searches, []); assert.equal(h.finishes[0].reason, 'cancelled');
h = harness(); h.run.start(10); h.step(); h.run.cancel(); h.run.cancel();
assert.equal(h.cancels(), 1); assert.equal(h.finishes.length, 0);
h.run.complete(true, false, ''); h.drain(); // Late successful worker reply loses to cancellation.
assert.equal(h.finishes[0].reason, 'cancelled'); assert.deepEqual(h.searches, [9]);
h = harness(); h.run.start(10); h.step(); h.run.complete(false, false, ''); h.run.cancel();
h.run.start(3); h.drain(); // Old deferred callback must not advance the restarted sequence.
assert.deepEqual(h.searches, [9,2]); h.run.complete(true, false, '');

for (const options of [{positionError:true}, {startError:true}]) {
    h = harness(options); h.run.start(5); h.drain();
    assert.equal(h.finishes[0].reason, 'error'); assert(h.finishes[0].error);
}
h = harness(); h.run.start(5); h.step(); h.run.complete(false, false, 'read failed'); h.drain();
assert.equal(h.finishes[0].error, 'read failed'); assert.deepEqual(h.searches, [4]);
h = harness(); h.run.start(5); h.step(); h.run.complete(false, true, ''); h.drain();
assert.equal(h.finishes[0].reason, 'cancelled');

const stones = [{x:3,y:4,color:'white'}, {x:1,y:2,color:'black'}, {x:8,y:8,color:'black'}];
const fp = api.fingerprint(JSON.stringify(stones),1,2,3,4);
assert.equal(fp,'1:2:black;3:4:white');
assert.equal(fp, api.fingerprint(JSON.stringify(stones.reverse()),1,2,3,4));
assert.notEqual(fp, api.fingerprint(JSON.stringify([{x:1,y:2,color:'white'}]),1,2,3,4));
assert.equal(api.fingerprint('[]',1,2,3,4),'');
console.log('PASS: nearest match, unchanged areas, root boundary, async cancellation, stale callbacks, failures and local fingerprints');
