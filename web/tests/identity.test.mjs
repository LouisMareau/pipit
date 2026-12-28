// A game's name and number from its header, and which games are the same
// (src/features/gamelist/identity.ts). Every header here is made up. Run with
// `npm test`.

import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { fileFingerprint, headerIdentity, receivedHeader, sameGame } from "../src/features/gamelist/identity.ts";

/** A blank ROM with `parts` ([offset, text or bytes]) written in. */
function rom(parts, size = 0x200) {
  const bytes = new Uint8Array(size);
  for (const [at, part] of parts) bytes.set(typeof part === "string" ? new TextEncoder().encode(part) : part, at);
  return bytes;
}

test("Game Boy Color with a manufacturer code: 11 letters and the code", () => {
  const bytes = rom([[0x134, "TEST_QUESTSABCE"], [0x143, [0x80]], [0x14b, [0x33]]]);
  assert.deepEqual(headerIdentity("gbc", bytes), { name: "TEST_QUESTS", number: "ABCE" });
  // A shorter name is padded with 00 before the code.
  const short = rom([[0x134, "QUEST"], [0x13f, "ABCE"], [0x143, [0xc0]], [0x14b, [0x33]]]);
  assert.deepEqual(headerIdentity("gbc", short), { name: "QUEST", number: "ABCE" });
});

test("Game Boy Color without a code: 15 letters and the header checksum", () => {
  const old = headerIdentity("gbc", rom([[0x134, "TEST_QUESTSABCE"], [0x143, [0x80]], [0x14b, [0x01]]]));
  assert.equal(old.name, "TEST_QUESTSABCE");
  assert.match(old.number, /^H-[0-9A-F]{2}$/);
  // Four bytes that are not a code, and a code with no name before it.
  assert.equal(headerIdentity("gbc", rom([[0x134, "TEST QUEST abcd"], [0x143, [0x80]], [0x14b, [0x33]]])).name, "TEST QUEST abcd");
  assert.match(headerIdentity("gbc", rom([[0x13f, "ABCE"], [0x143, [0x80]], [0x14b, [0x33]]])).number, /^H-/);
});

test("Game Boy without Color: 16 letters, never a code", () => {
  const { name, number } = headerIdentity("gbc", rom([[0x134, "SIXTEEN LETTERSX"], [0x14b, [0x33]]]));
  assert.equal(name, "SIXTEEN LETTERSX");
  assert.match(number, /^H-/);
});

test("the Game Boy checksum is computed, not read", () => {
  // 25 zero bytes: 0 - 25 = E7h.
  assert.deepEqual(headerIdentity("gbc", rom([])), { name: "", number: "H-E7" });
  assert.equal(headerIdentity("gbc", rom([[0x14d, [0x42]]])).number, "H-E7");
  // The version byte counts, and one digit is padded.
  assert.equal(headerIdentity("gbc", rom([[0x14c, [0xe0]]])).number, "H-07");
});

test("Advance and DS: 12 letters and the game code, each at its own place", () => {
  assert.deepEqual(headerIdentity("gba", rom([[0xa0, "TWELVELETTERABCE"]])), { name: "TWELVELETTER", number: "ABCE" });
  assert.deepEqual(headerIdentity("nds", rom([[0, "TWELVELETTERABCE"]])), { name: "TWELVELETTER", number: "ABCE" });
  for (const code of ["####", [0, 0, 0, 0], "abce", "AB E"]) {
    assert.equal(headerIdentity("nds", rom([[0, "HOMEBREW"], [12, code]])).number, "", String(code));
    assert.equal(headerIdentity("gba", rom([[0xa0, "HOMEBREW"], [0xac, code]])).number, "", String(code));
  }
});

test("a PlayStation program names nothing, whatever its bytes", () => {
  assert.deepEqual(headerIdentity("ps1", new Uint8Array(4096).fill(0x41)), { name: "", number: "" });
});

test("names keep lower case, and lose junk, double spaces and padding", () => {
  assert.equal(headerIdentity("gba", rom([[0xa0, "  My  Game "]])).name, "My Game");
  assert.equal(headerIdentity("gba", rom([[0xa0, [0x41, 0x01, 0xff, 0x0a, 0x42, 0x00, 0x43]]])).name, "AB");
});

test("blank, all-FF and truncated files never throw", () => {
  for (const system of ["gbc", "gba", "nds"]) {
    for (const size of [0, 1, 0xa5, 0x13a, 0x200]) {
      for (const fill of [0, 0xff]) {
        const { name, number } = headerIdentity(system, new Uint8Array(size).fill(fill));
        assert.equal(name, "");
        assert.match(number, system === "gbc" ? /^H-[0-9A-F]{2}$/ : /^$/);
      }
    }
  }
  assert.deepEqual(headerIdentity("gba", rom([[0xa0, "CUT"]], 0xa3)), { name: "CUT", number: "" });
});

test("receivedHeader cleans and caps, and ignores anything else", () => {
  assert.deepEqual(receivedHeader({ name: "GAME", number: "ABCE", more: 1 }), { name: "GAME", number: "ABCE" });
  assert.deepEqual(receivedHeader({ name: " A\n‮B  C\u0000D", number: "\tH-0A" }), { name: "AB C", number: "H-0A" });
  assert.deepEqual(receivedHeader({ name: "x".repeat(99), number: "9".repeat(99) }), { name: "x".repeat(16), number: "9".repeat(8) });
  for (const bad of [undefined, null, "GAME", 3, [], {}, { name: "GAME" }, { name: 1, number: "ABCE" }]) {
    assert.equal(receivedHeader(bad), undefined);
  }
});

test("a file's fingerprint tells a hack from the original with the same header", () => {
  // As storage.ts computes a library entry's id.
  const fingerprint = (bytes) => fileFingerprint(createHash("sha1").update(bytes).digest("hex"));
  const parts = [[0xa0, "TEST QUEST"], [0xac, "ZZTE"]];
  const original = rom(parts);
  const hack = rom([...parts, [0x1ff, [1]]]);
  assert.deepEqual(headerIdentity("gba", original), headerIdentity("gba", hack));
  assert.equal(fingerprint(original), fingerprint(rom(parts)));
  assert.notEqual(fingerprint(original), fingerprint(hack));
  // The published SHA-1 of "abc" is a9993e36 4706816a ba3e2571 7850c26c 9cd0d89d.
  assert.equal(fingerprint("abc"), "a9993e364706");
});

const game = (name, number, more = {}) => ({ system: "gbc", title: "t", gameCode: "c", header: { name, number }, ...more });

test("sameGame: with a header on both sides, the header decides", () => {
  assert.ok(sameGame(game("GAME", "ABCE"), game("GAME", "ABCE", { title: "other", gameCode: "x" })));
  assert.ok(!sameGame(game("GAME", "ABCE"), game("GAME", "ABCF")));
  assert.ok(!sameGame(game("GAME", "ABCE"), game("OTHER", "ABCE")));
  assert.ok(!sameGame(game("GAME", "ABCE"), game("GAME", "ABCE", { system: "gba" })));
});

test("sameGame: a homebrew build may change its checksum, if it has a name", () => {
  assert.ok(sameGame(game("GAME", "H-01"), game("GAME", "H-02")));
  assert.ok(!sameGame(game("GAME", "H-01"), game("GAME", "ABCE")));
  assert.ok(!sameGame(game("", "H-01"), game("", "H-02")));
  assert.ok(sameGame(game("", "H-01"), game("", "H-01")));
});

test("sameGame: an empty identity is no game's", () => {
  assert.ok(!sameGame(game("", ""), game("", "")));
});

test("sameGame: without a header on one side, the old title and code decide", () => {
  const old = { system: "gbc", title: "t", gameCode: "c" };
  assert.ok(sameGame(game("GAME", "ABCE"), old));
  assert.ok(sameGame(old, game("GAME", "ABCE")));
  assert.ok(!sameGame(game("GAME", "ABCE"), { ...old, title: "u" }));
  assert.ok(!sameGame(game("GAME", "ABCE"), { ...old, gameCode: "d" }));
  // Entries from before the Game Boy core name no console: Advance games.
  assert.ok(sameGame({ title: "t", gameCode: "c" }, { ...old, system: "gba" }));
  assert.ok(!sameGame({ title: "t", gameCode: "c" }, old));
});
