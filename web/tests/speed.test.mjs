import assert from "node:assert/strict";
import { test } from "node:test";
import { ps1Scene, SCENE, sumOf } from "../../scripts/lib/ps1-scene.mjs";
import { report, slowFrame, timesOf } from "../src/features/speed.ts";

test("the slow frame is the one that 95 of 100 do not exceed", () => {
  const frames = Array.from({ length: 600 }, (_, i) => 600 - i);
  assert.deepEqual(timesOf(frames, 1200), { median: 300, slow: 570, worst: 600, mean: 2 });
  assert.deepEqual(timesOf([7], 7), { median: 7, slow: 7, worst: 7, mean: 7 });
});

const measured = {
  frames: 600, warmUp: 120, rate: 59.83, clockStep: 0.1, undrawnMean: 3, work: [312270.4, 4451, 747, 153766, 28220],
  flatOut: { median: 4, slow: 5, worst: 9, mean: 4.5 }, paced: { median: 6, slow: 8.25, worst: 12, mean: 6.5 },
};
const around = { scene: "Scene, version 1", version: "0.1.0", date: "2026-12-28", device: [["Browser", "Test"]], hidden: false };

test("the result leads with the slower way, and gives the split", () => {
  assert.equal(slowFrame(measured), 8.25);
  const text = report(measured, around);
  assert.match(text, /^Pipit speed check: slow frame 8\.25 ms\n/);
  assert.match(text, /software picture 1\.50 ms, processor, 3D unit and the rest 3\.00 ms/);
  assert.match(text, /312,270 instructions, 4,451 3D commands, 747 triangles, 153,766 pixels \(28,220 blended\)/);
  assert.doesNotMatch(text, /DOES NOT COUNT/);
  assert.match(report(measured, { ...around, hidden: true }), /DOES NOT COUNT/);
});

test("the scene has the recorded bytes: a change needs a new version", () => {
  assert.equal(sumOf(ps1Scene()), SCENE.sum);
});
