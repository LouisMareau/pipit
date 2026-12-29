// What an entry holds and how entries become lights
// (src/features/gamelist/entry.ts and rules.ts), and the command that prints
// them (scripts/game-lights.mjs). Every entry here is made up. Run with
// `npm test`.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { CAPS, cleanLine, lineLength, parseEntry } from "../src/features/gamelist/entry.ts";
import { groupKey, LIGHTS, lightFor, summarise } from "../src/features/gamelist/rules.ts";

const entry = (more = {}) => ({
  schema: 1,
  console: "gbc",
  name: "TEST QUEST",
  number: "H-3C",
  fingerprint: "0123456789ab",
  version: "0.1.0+20261226075436.49136f3",
  answer: "yes",
  line: "Fine.",
  ...more,
});

let nextSeq = 1;
const report = (account, answer, { entry: fields, ...more } = {}) => ({
  account,
  at: "2026-12-26T10:00:00Z",
  seq: nextSeq++,
  entry: entry({ answer, ...fields }),
  ...more,
});

/** The light and the yes, no and crashed counts of the one game in `reports`. */
function only(...reports) {
  const { games } = summarise(reports);
  assert.equal(games.length, 1);
  const [{ light, counts }] = games;
  return [light, counts.yes, counts.no, counts.crashed];
}

test("parseEntry keeps a good entry, and only the fields it knows", () => {
  assert.deepEqual(parseEntry(entry()), entry());
  assert.deepEqual(parseEntry({ ...entry(), later: "x", account: 3 }), entry());
  for (const console of ["gbc", "gba", "nds"]) assert.equal(parseEntry(entry({ console })).console, console);
  for (const answer of ["yes", "no", "crashed"]) assert.equal(parseEntry(entry({ answer })).answer, answer);
});

test("parseEntry: the line may be missing, and one of name and number empty", () => {
  assert.equal(parseEntry(entry({ line: undefined })).line, "");
  assert.equal(parseEntry(entry({ name: "" })).name, "");
  assert.equal(parseEntry(entry({ number: "" })).number, "");
  assert.equal(parseEntry(entry({ name: " ", number: "" })), null);
  assert.equal(parseEntry(entry({ name: " TEST " })).name, "TEST");
});

test("parseEntry refuses anything malformed, without throwing", () => {
  for (const bad of [undefined, null, 0, "yes", true, [], {}, [entry()]]) assert.equal(parseEntry(bad), null);
  const wrong = {
    schema: [0, 2, "1", null, undefined],
    console: ["GBC", "snes", "ps1", "constructor", "", 1, null, undefined, ["gbc"]],
    name: [1, null, undefined, {}, "CAFÉ", "A\nB", "A\u0000", "A\u202eB"],
    number: [1, null, undefined, [], "№1", "A\tB"],
    version: ["", " ", 1, null, undefined, "0.1.0\n", "0.1.0é"],
    answer: ["Yes", "maybe", "toString", "", true, null, undefined],
    line: [1, null, {}, ["Fine."]],
  };
  for (const [field, values] of Object.entries(wrong)) {
    for (const value of values) assert.equal(parseEntry(entry({ [field]: value })), null, `${field}: ${JSON.stringify(value)}`);
  }
});

test("the fingerprint may be missing, but not be anything else", () => {
  assert.equal(parseEntry(entry({ fingerprint: undefined })).fingerprint, "");
  assert.equal(parseEntry(entry({ fingerprint: "" })).fingerprint, "");
  for (const bad of ["0123456789a", "0123456789abc", "0123456789AB", "0123456789ag", " 0123456789ab", "0123456789ab\n", 1, null, []]) {
    assert.equal(parseEntry(entry({ fingerprint: bad })), null, JSON.stringify(bad));
  }
});

test("name, number and version: at the cap is kept, one over is refused", () => {
  assert.deepEqual(CAPS, { name: 16, number: 8, version: 48, line: 200, report: 1500 });
  for (const field of ["name", "number", "version"]) {
    const full = "X".repeat(CAPS[field]);
    assert.equal(parseEntry(entry({ [field]: full }))[field], full);
    assert.equal(parseEntry(entry({ [field]: `${full}X` })), null);
  }
});

test("the line is cut at 200 characters, never inside an emoji", () => {
  assert.equal(cleanLine("x".repeat(200)), "x".repeat(200));
  assert.equal(cleanLine("x".repeat(201)), "x".repeat(200));
  assert.equal(cleanLine(`${"x".repeat(199)}🎮🎮`), `${"x".repeat(199)}🎮`);
  assert.equal(cleanLine(`${"x".repeat(200)}🎮`), "x".repeat(200));
  assert.equal(cleanLine("🎮".repeat(201)), "🎮".repeat(200));
  // A cut after a space leaves none at the end.
  assert.equal(cleanLine(`${"x".repeat(199)} y`), "x".repeat(199));
  assert.equal(parseEntry(entry({ line: "x".repeat(999) })).line, "x".repeat(200));
});

test("the length of a line is counted as it is cut: cleaned, and an emoji once", () => {
  assert.equal(lineLength(""), 0);
  assert.equal(lineLength("  a \n b\u200b  "), 3);
  assert.equal(lineLength("🎮".repeat(200)), CAPS.line);
  assert.equal(lineLength("x".repeat(250)), 250);
});

test("the line loses control and text-reordering characters", () => {
  assert.equal(cleanLine("  one\r\ntwo\tthree\u0000four\u007ffive\u0085six\u2028seven\u2029 "), "one two three four five six seven");
  assert.equal(cleanLine("a\u061c\u200b\u200e\u200f\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069\ufeffb"), "ab");
  // Halves of an emoji go; whole ones, joined ones included, stay.
  assert.equal(cleanLine("a\ud83cb\udfaec"), "a b c");
  assert.equal(cleanLine("👩\u200d🚀 ok"), "👩\u200d🚀 ok");
  // One form for each accented letter, even when something hid between its parts.
  assert.equal(cleanLine("e\u0301"), "é");
  assert.equal(cleanLine("e\u200b\u0301"), "é");
  assert.equal(cleanLine(" \u200b\n "), "");
  // Markup is only text here: whoever shows it must not read it as HTML.
  assert.equal(cleanLine("<b>hi</b>"), "<b>hi</b>");
});

test("every row of the light table", () => {
  const rows = [
    [[0, 0, 0], null],
    [[1, 0, 0], "second"],
    [[2, 0, 0], "works"],
    [[9, 0, 0], "works"],
    [[1, 1, 0], "mixed"],
    [[1, 0, 1], "mixed"],
    [[9, 1, 0], "mixed"],
    [[9, 0, 1], "mixed"],
    [[0, 1, 0], "problems"],
    [[0, 0, 1], "problems"],
    [[0, 2, 3], "problems"],
  ];
  for (const [[yes, no, crashed], light] of rows) assert.equal(lightFor({ yes, no, crashed }), light, `${yes}/${no}/${crashed}`);
});

test("every light has a name and a colour", () => {
  assert.deepEqual(Object.keys(LIGHTS), ["works", "second", "mixed", "problems", "retest"]);
  for (const { name, colour } of Object.values(LIGHTS)) {
    assert.notEqual(name, "");
    assert.match(colour, /^#[0-9a-f]{6}$/);
  }
});

test("green takes two accounts; one account saying yes twice is one", () => {
  assert.deepEqual(only(report(1, "yes"), report(2, "yes")), ["works", 2, 0, 0]);
  assert.deepEqual(only(report(1, "yes"), report(1, "yes")), ["second", 1, 0, 0]);
  assert.deepEqual(only(report(1, "yes"), report(2, "no"), report(3, "crashed")), ["mixed", 1, 1, 1]);
  assert.deepEqual(only(report(1, "no"), report(2, "crashed")), ["problems", 0, 1, 1]);
});

test("an account's latest answer counts, in whatever order they arrive", () => {
  const before = report(1, "crashed", { at: "2026-12-26T10:00:00Z", seq: 9 });
  const after = report(1, "yes", { at: "2026-12-26T10:00:01Z", seq: 3 });
  assert.deepEqual(only(before, after), ["second", 1, 0, 0]);
  assert.deepEqual(only(after, before), ["second", 1, 0, 0]);
  // Times are compared, not their text: 11:30 at +02:00 is 09:30 UTC.
  const zoned = report(1, "no", { at: "2026-12-26T11:30:00+02:00", seq: 10 });
  assert.deepEqual(only(before, zoned), ["problems", 0, 0, 1]);
  // Another version of Pipit is still the same game.
  const updated = report(1, "yes", { at: "2026-12-27T10:00:00Z", entry: { version: "0.2.0+20261227000000.local" } });
  assert.deepEqual(only(before, updated), ["second", 1, 0, 0]);
});

test("two answers sent in the same second: the higher issue number counts", () => {
  const low = report(1, "yes", { seq: 9 });
  const high = report(1, "no", { seq: 10 });
  assert.deepEqual(only(low, high), ["problems", 0, 1, 0]);
  assert.deepEqual(only(high, low), ["problems", 0, 1, 0]);
});

test("a malformed report is counted as skipped and cancels nothing", () => {
  const good = report(1, "yes");
  const later = { at: "2026-12-27T10:00:00Z" };
  const bad = [
    report(1, "maybe", later),
    ...[0, -1, 1.5, "1", null, undefined, NaN].map((account) => report(account, "no", later)),
    ...["", "1", "yesterday", "2026-12-26", "2026-13-45T10:00:00Z", 5, null, undefined].map((at) => report(1, "no", { at })),
    ...[1.5, "1", null, undefined].map((seq) => report(1, "no", { ...later, seq })),
    ...[null, undefined, "report", 7, [], {}, { ...good, entry: null }],
  ];
  for (const one of bad) assert.deepEqual(summarise([one]), { games: [], skipped: 1 }, JSON.stringify(one));
  const { skipped } = summarise([good, ...bad]);
  assert.equal(skipped, bad.length);
  assert.deepEqual(only(good, ...bad), ["second", 1, 0, 0]);
});

test("no report, no line", () => {
  assert.deepEqual(summarise([]), { games: [], skipped: 0 });
});

test("another name, number, console or file is another game: a hack's answers stay its own", () => {
  const original = [report(1, "yes"), report(2, "yes")];
  for (const change of [{ name: "TEST QUEST HACK" }, { name: "Test Quest" }, { number: "H-51" }, { console: "gba" }, { fingerprint: "ba9876543210" }, { fingerprint: "" }]) {
    const { games } = summarise([...original, report(3, "crashed", { entry: change }), report(1, "no", { entry: change })]);
    const lights = Object.fromEntries(games.map(({ key, light }) => [key, light]));
    assert.deepEqual(lights, { [groupKey(entry())]: "works", [groupKey(entry(change))]: "problems" });
  }
  // The parts of a key cannot run into each other.
  assert.notEqual(groupKey(entry({ name: 'A","B', number: "C" })), groupKey(entry({ name: "A", number: 'B","C' })));
});

test("games come sorted by name, number, console, then fingerprint", () => {
  const games = [{ name: "B" }, { name: "A", number: "2" }, { name: "A", number: "1" }, { name: "A", number: "1", console: "gba" }, { name: "B", fingerprint: "000000000000" }];
  const sorted = summarise(games.map((game) => report(1, "yes", { entry: game }))).games;
  assert.deepEqual(
    sorted.map(({ name, number, console, fingerprint }) => `${name} ${number} ${console} ${fingerprint}`),
    ["A 1 gba 0123456789ab", "A 1 gbc 0123456789ab", "A 2 gbc 0123456789ab", "B H-3C gbc 000000000000", "B H-3C gbc 0123456789ab"],
  );
});

/** Runs the command as `npm run lights` does. */
function runLights(...args) {
  const cwd = fileURLToPath(new URL("..", import.meta.url));
  return spawnSync(process.execPath, ["--import", "./tests/resolve-ts.mjs", "scripts/game-lights.mjs", ...args], { cwd, encoding: "utf8" });
}

test("the command prints every game of the sample, all four lights among them", () => {
  const { status, stdout, stderr } = runLights("tests/fixtures/reports.json");
  assert.equal(status, 0, stderr);
  const rows = stdout.trimEnd().split("\n").map((row) => row.split(/ {2,}/));
  assert.deepEqual(rows, [
    ["Console", "Name", "Number", "Fingerprint", "Yes", "No", "Crashed", "Light"],
    ["GBA", "MADEUP RACER", "ZZTE", "20a1c5e80b97", "1", "0", "0", LIGHTS.second.name],
    ["GBA", "MADEUP RACER", "ZZTP", "31b2d6f91ca8", "1", "1", "0", LIGHTS.mixed.name],
    ["DS", "PAPER BOATS", "-", "-", "0", "1", "1", LIGHTS.problems.name],
    ["GBC", "TEST QUEST", "H-3C", "0123456789ab", "2", "0", "0", LIGHTS.works.name],
    ["GBC", "TEST QUEST", "H-3C", "ba9876543210", "0", "0", "1", LIGHTS.problems.name],
    ["GBC", "TEST QUEST HACK", "H-51", "42c3e7fa2db9", "0", "1", "0", LIGHTS.problems.name],
    [""],
    ["Skipped reports (malformed): 2"],
  ]);
});

test("the command fails without a file, and on one it cannot read as a list", () => {
  for (const args of [[], ["tests/fixtures/none.json"], ["index.html"], ["package.json"]]) {
    const { status, stderr } = runLights(...args);
    assert.equal(status, 1, args.join());
    assert.notEqual(stderr, "");
  }
});
