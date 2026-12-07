// The hosted game screen's rules (src/features/hosted.ts): layout, input
// mapping and the phases of a hosted run. Run with `npm test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { fitBox, forwardsKey, hostedStatus, hostedStep, padChanges, padCodes, sameRect } from "../src/features/hosted.ts";
import { Key } from "../src/types.ts";

test("fitBox: a 4:3 box centred in the area, in whole pixels", () => {
  // Wide area: height-bound, bars left and right.
  assert.deepEqual(fitBox({ x: 0, y: 50, width: 1000, height: 480 }), { x: 180, y: 50, width: 640, height: 480 });
  // Tall area: width-bound, bars above and below.
  assert.deepEqual(fitBox({ x: 10, y: 0, width: 400, height: 900 }), { x: 10, y: 300, width: 400, height: 300 });
  // Fractional areas round to whole pixels and never overflow.
  const box = fitBox({ x: 0.4, y: 0.6, width: 333.3, height: 251.7 });
  assert.ok(Number.isInteger(box.x) && Number.isInteger(box.y) && Number.isInteger(box.width) && Number.isInteger(box.height));
  assert.ok(box.width <= 333.3 && box.height <= 251.7);
  assert.ok(Math.abs(box.width / box.height - 4 / 3) < 0.01);
});

test("fitBox: an empty area gives an empty box", () => {
  assert.deepEqual(fitBox({ x: 5, y: 7, width: 0, height: 300 }), { x: 5, y: 7, width: 0, height: 0 });
  assert.deepEqual(fitBox({ x: 0, y: 0, width: 300, height: -1 }), { x: 0, y: 0, width: 0, height: 0 });
});

test("sameRect compares every side and refuses null", () => {
  const a = { x: 1, y: 2, width: 3, height: 4 };
  assert.ok(sameRect(a, { ...a }));
  assert.ok(!sameRect(a, { ...a, height: 5 }));
  assert.ok(!sameRect(null, a));
});

test("pad buttons map to the game's keys", () => {
  assert.deepEqual([...padCodes(Key.A | Key.Up)].sort(), ["ArrowUp", "KeyC"]);
  assert.deepEqual([...padCodes(Key.B)], ["KeyX"]);
  assert.deepEqual([...padCodes(Key.Start)], ["Escape"]);
  assert.deepEqual([...padCodes(0)], []);
  // Y has no key in the game.
  assert.deepEqual([...padCodes(Key.Y)], []);
});

test("padChanges presses and releases only what changed, releases first", () => {
  assert.deepEqual(padChanges(0, Key.A), [{ code: "KeyC", down: true }]);
  assert.deepEqual(padChanges(Key.A, Key.A | Key.Left), [{ code: "ArrowLeft", down: true }]);
  assert.deepEqual(padChanges(Key.A | Key.Left, Key.B), [
    { code: "KeyC", down: false },
    { code: "ArrowLeft", down: false },
    { code: "KeyX", down: true },
  ]);
  assert.deepEqual(padChanges(Key.Right, Key.Right), []);
});

test("padChanges keeps a shared key down while either button holds it", () => {
  // Select and X both give Z.
  assert.deepEqual(padChanges(0, Key.Select), [{ code: "KeyZ", down: true }]);
  assert.deepEqual(padChanges(Key.Select, Key.Select | Key.X), []);
  assert.deepEqual(padChanges(Key.Select | Key.X, Key.X), []);
  assert.deepEqual(padChanges(Key.X, 0), [{ code: "KeyZ", down: false }]);
});

test("forwardsKey: plain keys go to the game; Tab, Alt, Windows keys and repeats do not", () => {
  const key = (code, extra = {}) => ({ code, altKey: false, metaKey: false, repeat: false, ...extra });
  assert.ok(forwardsKey(key("ArrowDown")));
  assert.ok(forwardsKey(key("Escape")));
  assert.ok(forwardsKey(key("KeyC")));
  assert.ok(forwardsKey(key("ShiftLeft")));
  assert.ok(!forwardsKey(key("Tab")));
  assert.ok(!forwardsKey(key("Enter", { altKey: true })));
  assert.ok(!forwardsKey(key("AltLeft", { altKey: true })));
  assert.ok(!forwardsKey(key("MetaLeft", { metaKey: true })));
  assert.ok(!forwardsKey(key("KeyC", { repeat: true })));
  assert.ok(!forwardsKey(key("")));
});

/** Runs events through hostedStep from idle. */
function run(...events) {
  return events.reduce(hostedStep, { phase: "idle" });
}

test("a launch goes starting, then playing once the window is in", () => {
  assert.deepEqual(run({ type: "launch" }), { phase: "starting", runId: null });
  assert.deepEqual(run({ type: "launch" }, { type: "launched", runId: "r1" }), { phase: "starting", runId: "r1" });
  assert.deepEqual(run({ type: "launch" }, { type: "launched", runId: "r1" }, { type: "attached", runId: "r1", attached: true }), {
    phase: "playing",
    runId: "r1",
  });
});

test("the start-up true, false, true ends playing; the last report wins", () => {
  const s = run(
    { type: "launch" },
    { type: "launched", runId: "r1" },
    { type: "attached", runId: "r1", attached: true },
    { type: "attached", runId: "r1", attached: false },
  );
  assert.deepEqual(s, { phase: "starting", runId: "r1" });
  assert.deepEqual(hostedStep(s, { type: "attached", runId: "r1", attached: true }), { phase: "playing", runId: "r1" });
});

test("window reports before the launch's answer are kept until the run id is known", () => {
  const s = run(
    { type: "launch" },
    { type: "attached", runId: "r1", attached: true },
    { type: "attached", runId: "r1", attached: false },
    { type: "attached", runId: "r1", attached: true },
    { type: "launched", runId: "r1" },
  );
  assert.deepEqual(s, { phase: "playing", runId: "r1" });
  // A report about another run is not ours.
  assert.deepEqual(run({ type: "launch" }, { type: "attached", runId: "other", attached: true }, { type: "launched", runId: "r1" }), {
    phase: "starting",
    runId: "r1",
  });
  // A run that ended before the answer closes the screen.
  assert.deepEqual(run({ type: "launch" }, { type: "exited", runId: "r1" }, { type: "launched", runId: "r1" }), { phase: "idle" });
});

test("a failed launch goes back to idle", () => {
  assert.deepEqual(run({ type: "launch" }, { type: "launch-failed" }), { phase: "idle" });
});

test("an exit or a crash of our run closes; another run's exit does not", () => {
  const playing = run({ type: "launch" }, { type: "launched", runId: "r1" }, { type: "attached", runId: "r1", attached: true });
  assert.deepEqual(hostedStep(playing, { type: "exited", runId: "r2" }), playing);
  assert.deepEqual(hostedStep(playing, { type: "exited", runId: "r1" }), { phase: "idle" });
  // While still starting too (the game crashed before its window came).
  assert.deepEqual(run({ type: "launch" }, { type: "launched", runId: "r1" }, { type: "exited", runId: "r1" }), { phase: "idle" });
});

test("stop waits for the exit; a failed stop goes back to playing", () => {
  const playing = run({ type: "launch" }, { type: "launched", runId: "r1" }, { type: "attached", runId: "r1", attached: true });
  const stopping = hostedStep(playing, { type: "stop" });
  assert.deepEqual(stopping, { phase: "stopping", runId: "r1" });
  // The window going away while stopping does not reopen "starting".
  assert.deepEqual(hostedStep(stopping, { type: "attached", runId: "r1", attached: false }), stopping);
  assert.deepEqual(hostedStep(stopping, { type: "exited", runId: "r1" }), { phase: "idle" });
  assert.deepEqual(hostedStep(stopping, { type: "stop-failed" }), playing);
  // Nothing to stop before the run id is known.
  assert.deepEqual(run({ type: "launch" }, { type: "stop" }), { phase: "starting", runId: null });
});

test("a second launch while one is shown changes nothing", () => {
  const playing = run({ type: "launch" }, { type: "launched", runId: "r1" }, { type: "attached", runId: "r1", attached: true });
  assert.equal(hostedStep(playing, { type: "launch" }), playing);
  assert.equal(hostedStep(playing, { type: "launched", runId: "r2" }), playing);
});

test("the status line speaks while starting and stopping only", () => {
  assert.equal(hostedStatus({ phase: "starting", runId: null }, "IF2"), "Starting IF2…");
  assert.equal(hostedStatus({ phase: "stopping", runId: "r1" }, "IF2"), "Stopping IF2…");
  assert.equal(hostedStatus({ phase: "playing", runId: "r1" }, "IF2"), null);
  assert.equal(hostedStatus({ phase: "idle" }, "IF2"), null);
});
