// The PlayStation's controller: Pipit's keys in the console's order, and bindings
// of its own that leave the other consoles' alone.

import assert from "node:assert/strict";
import { test } from "node:test";
import { consoleKeys } from "../src/features/pad.ts";
import { refusedSave } from "../src/features/saves.ts";
import { DEFAULT_KEYBOARD, DEFAULT_MAPPING, HANDHELD_SCHEME, Key, PS1_SCHEME, schemeOf } from "../src/types.ts";
import { actionLabel } from "../src/ui/icons.ts";

test("each button has its own bit of the pad, and L3 and R3 none", () => {
  const order = ["Select", null, null, "Start", "Up", "Right", "Down", "Left", "L2", "R2", "L", "R", "X", "A", "B", "Y"];
  order.forEach((key, bit) => key && assert.equal(consoleKeys("ps1", Key[key]), 1 << bit, key));
  assert.equal(consoleKeys("ps1", Object.values(Key).reduce((a, b) => a | b)), 0xffff & ~0b110);
  assert.equal(consoleKeys("ps1", 0), 0);
});

test("the other consoles get their keys as they are, without L2 and R2", () => {
  for (const system of ["gba", "gbc", "nds", undefined]) {
    assert.equal(consoleKeys(system, Key.A | Key.Y | Key.L2 | Key.R2), Key.A | Key.Y);
  }
});

test("the PlayStation's buttons are bound where the console has them", () => {
  const { buttons } = PS1_SCHEME.controller;
  // The browser's numbers for the lower, right, left and upper button.
  assert.deepEqual([buttons.B, buttons.A, buttons.Y, buttons.X], [0, 1, 2, 3]);
  assert.deepEqual(["B", "A", "Y", "X"].map((k) => PS1_SCHEME.labels[k]), ["Cross", "Circle", "Square", "Triangle"]);
});

for (const [name, scheme] of [["handheld", HANDHELD_SCHEME], ["PlayStation", PS1_SCHEME]]) {
  test(`${name}: no key or button is bound twice, and everything listed has a name`, () => {
    const keys = scheme.actions.map((action) => scheme.keyboard[action]);
    assert.ok(keys.every(Boolean));
    assert.equal(new Set(keys).size, keys.length);
    const buttons = Object.values(scheme.controller.buttons);
    assert.equal(new Set(buttons).size, buttons.length);
    for (const action of scheme.actions) assert.ok(scheme.labels[action]);
  });
}

test("the other consoles' bindings are as they were", () => {
  assert.equal(schemeOf("nds"), HANDHELD_SCHEME);
  assert.equal(schemeOf("ps1"), PS1_SCHEME);
  assert.ok(!HANDHELD_SCHEME.actions.includes("L2") && !HANDHELD_SCHEME.actions.includes("R2"));
  assert.deepEqual([DEFAULT_MAPPING.buttons.A, DEFAULT_MAPPING.buttons.B, DEFAULT_MAPPING.buttons.FastForward], [0, 1, 7]);
  assert.deepEqual([DEFAULT_KEYBOARD.L2, DEFAULT_KEYBOARD.R2], ["", ""]);
});

test("only the PlayStation's round buttons have a picture", () => {
  assert.match(actionLabel(PS1_SCHEME, "B"), /^<svg.*<\/svg> Cross$/);
  assert.equal(actionLabel(PS1_SCHEME, "L2"), "L2");
  assert.equal(actionLabel(HANDHELD_SCHEME, "B"), "B");
});

test("a memory card has one size; other saves have many", () => {
  assert.equal(refusedSave(new ArrayBuffer(131072), "ps1"), null);
  assert.match(refusedSave(new ArrayBuffer(512), "ps1"), /not a PlayStation memory card/);
  assert.equal(refusedSave(new ArrayBuffer(512), "gba"), null);
});
