// What is remembered of a run (src/features/gamelist/run.ts) and the judgement that
// the emulator froze (src/platform/watchdog.ts). Run with `npm test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { readUnanswered, sourcePlace } from "../src/features/gamelist/run.ts";
import { Watchdog } from "../src/platform/watchdog.ts";

test("the core's list is read as its words are laid out", () => {
  const words = new Uint32Array(2 + 3 * 32);
  assert.deepEqual(readUnanswered(words), { requests: [], more: 0 });
  words.set([2, 7, 0x101, 0x2a, 3, 0x006, 0x02, 0xffffffff]);
  assert.deepEqual(readUnanswered(words), {
    requests: [
      { kind: 1, unit: 1, number: 0x2a, count: 3 },
      { kind: 6, unit: 0, number: 2, count: 0xffffffff },
    ],
    more: 7,
  });
});

test("a console without a list, or a damaged one, reads as far as it goes", () => {
  assert.deepEqual(readUnanswered([]), { requests: [], more: 0 });
  assert.equal(readUnanswered([1000, 0, 1, 2, 3]).requests.length, 1);
});

test("only Pipit's own source is named", () => {
  assert.equal(sourcePlace("crates/gba/src/dma.rs", 120), "crates/gba/src/dma.rs:120");
  assert.equal(sourcePlace("crates\\nds\\src\\memory\\arm9.rs", 7), "crates/nds/src/memory/arm9.rs:7");
  for (const file of [
    "C:\\Users\\someone\\.cargo\\registry\\src\\index-1\\bincode-1.3.3\\src\\lib.rs",
    "/home/someone/pipit/crates/gba/src/dma.rs",
    "/rustc/0123abcd/library/core/src/slice/index.rs",
    "crates/../../someone/src/a.rs",
    "crates/gba/src/dma.rs\nmore",
    "",
  ]) {
    assert.equal(sourcePlace(file, 1), "outside", file);
  }
});

/** Ticks once a second from `from` to `to`; the second it was called frozen, or null. */
function frozenAt(dog, from, to, visible = () => true) {
  for (let s = from; s <= to; s++) if (dog.tick(s * 1000, visible(s))) return s;
  return null;
}

test("five seconds without an answer is a freeze", () => {
  const dog = new Watchdog();
  dog.reset(0);
  assert.equal(frozenAt(dog, 1, 10), null, "nothing was asked for");
  dog.asked(10_000);
  dog.asked(13_000);
  assert.equal(frozenAt(dog, 11, 30), 15, "counted from the first question");
});

test("answers, pauses and hidden pages start the count again", () => {
  const dog = new Watchdog();
  dog.reset(0);
  dog.asked(0);
  assert.equal(frozenAt(dog, 1, 4), null);
  dog.answered();
  dog.asked(4000);
  assert.equal(frozenAt(dog, 5, 8), null);
  dog.reset(8000);
  assert.equal(frozenAt(dog, 9, 30), null, "paused: nothing is owed");
  dog.asked(30_000);
  assert.equal(frozenAt(dog, 31, 60, (s) => s > 50), 55, "hidden until 50 s");
});

test("a page that was held up itself does not blame the emulator", () => {
  const dog = new Watchdog();
  dog.reset(0);
  dog.asked(500);
  assert.equal(dog.tick(1000, true), false);
  assert.equal(dog.tick(60_000, true), false);
  assert.equal(frozenAt(dog, 61, 80), 65);
});

test("a program that has stopped owes no frames until another one loads or a state brings it back", () => {
  const dog = new Watchdog();
  dog.reset(0);
  dog.asked(0);
  dog.answered(true);
  dog.asked(1000);
  assert.equal(frozenAt(dog, 1, 20), null);
  dog.reset(20_000);
  dog.asked(20_000);
  assert.equal(frozenAt(dog, 21, 40), null, "a pause changes nothing");
  dog.answered();
  dog.asked(40_000);
  assert.equal(frozenAt(dog, 41, 60), 45);
});
