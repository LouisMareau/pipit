// What the game list pages show (src/features/gamelist/page.ts), on made-up
// lists. Run with `npm test`.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { CONSOLES } from "../src/features/gamelist/entry.ts";
import { buildLists } from "../src/features/gamelist/list.ts";
import { readList, searchGames } from "../src/features/gamelist/page.ts";
import { LIGHTS } from "../src/features/gamelist/rules.ts";

const answer = (more = {}) => ({
  answer: "yes",
  at: "2026-12-28T10:00:00Z",
  version: "0.1.0+20261226075436.49136f3",
  line: "Fine.",
  ...more,
});

const game = (more = {}) => ({
  name: "MADEUP RACER",
  number: "ZZTE",
  fingerprint: "20a1c5e80b97",
  light: "second",
  counts: { yes: 1, no: 0, crashed: 0 },
  answers: [answer()],
  ...more,
});

const list = (games, more = {}) => ({ schema: 1, console: "gba", games, ...more });

/** The page's list, for a file that must be readable. */
function read(games) {
  const result = readList("gba", list(games));
  assert.notEqual(result, "unreadable");
  return result;
}

test("each light is kept, and has a name and a colour", () => {
  for (const light of Object.keys(LIGHTS)) {
    const [shown] = read([game({ light })]).games;
    assert.equal(shown.light, light);
    assert.ok(LIGHTS[shown.light].name);
    assert.match(LIGHTS[shown.light].colour, /^#[0-9a-f]{6}$/);
  }
});

test("an empty list is a list, for every console", () => {
  for (const console of CONSOLES) {
    assert.deepEqual(readList(console, list([], { console })), { games: [], skipped: 0 });
  }
});

test("anything that is not this console's list is unreadable", () => {
  const bad = [
    undefined,
    null,
    "<!doctype html>",
    7,
    [],
    {},
    list([game()], { schema: 2 }),
    list([game()], { schema: "1" }),
    list([game()], { console: "nds" }),
    list([], { console: "nds" }),
    list([game()], { console: "ps1" }),
    list([game()], { console: undefined }),
    list(undefined),
    list({}),
    list([null]),
    list([game({ light: "blue" }), "game"]),
  ];
  for (const value of bad) assert.equal(readList("gba", value), "unreadable", JSON.stringify(value));
});

test("a broken game is left out and counted, and the others stay", () => {
  const bad = [
    null,
    "game",
    [],
    game({ name: 7 }),
    game({ number: undefined }),
    game({ fingerprint: null }),
    game({ name: "", number: "" }),
    game({ light: "blue" }),
    game({ light: "toString" }),
    game({ light: "__proto__" }),
    game({ light: ["works"] }),
    game({ counts: null }),
    game({ counts: { yes: 1, no: 0 } }),
    game({ counts: { yes: -1, no: 0, crashed: 0 } }),
    game({ counts: { yes: 1.5, no: 0, crashed: 0 } }),
    game({ counts: { yes: "1", no: 0, crashed: 0 } }),
    game({ answers: null }),
    game({ answers: {} }),
  ];
  for (const value of bad) {
    const { games, skipped } = read([game({ name: "A" }), value, game({ name: "B" })]);
    assert.deepEqual([games.map(({ name }) => name), skipped], [["A", "B"], 1], JSON.stringify(value));
  }
});

test("a broken answer is left out, and its game stays with the others", () => {
  const bad = [
    null,
    "yes",
    answer({ answer: "maybe" }),
    answer({ answer: "toString" }),
    answer({ at: "yesterday" }),
    answer({ at: "1" }),
    answer({ at: 1798452000000 }),
    answer({ at: "2026-13-45T10:00:00Z" }),
    answer({ line: null }),
    answer({ version: undefined }),
    answer({ version: 1 }),
  ];
  for (const value of bad) {
    const { games, skipped } = read([game({ answers: [answer({ line: "one" }), value, answer({ line: "two" })] })]);
    assert.deepEqual([games[0].answers.map(({ line }) => line), skipped], [["one", "two"], 0], JSON.stringify(value));
  }
  const { games, skipped } = read([game({ answers: bad })]);
  assert.deepEqual([games[0].answers, games[0].counts.yes, skipped], [[], 1, 0]);
});

test("unknown fields are dropped, and an unknown version is kept as null", () => {
  const sent = game({ extra: 1, counts: { yes: 1, no: 0, crashed: 0, maybe: 4 }, answers: [answer({ version: null, account: 5 })] });
  const result = readList("gba", list([sent], { later: true }));
  assert.deepEqual(result, { games: [{ ...game({ answers: [answer({ version: null })] }), shared: false }], skipped: 0 });
});

test("games go by name ignoring case, then number and fingerprint, the nameless last", () => {
  const sent = [
    ["", "AAAA", "1"],
    ["beta", "ZZTE", "1"],
    ["Alpha", "ZZTP", "1"],
    ["GAMMA", "", "1"],
    ["Alpha", "ZZTE", "2"],
    ["Alpha", "ZZTE", "1"],
  ];
  const { games } = read(sent.map(([name, number, fingerprint]) => game({ name, number, fingerprint })));
  assert.deepEqual(
    games.map(({ name, number, fingerprint, shared }) => [name, number, fingerprint, shared]),
    [
      ["Alpha", "ZZTE", "1", true],
      ["Alpha", "ZZTE", "2", true],
      ["Alpha", "ZZTP", "1", false],
      ["beta", "ZZTE", "1", false],
      ["GAMMA", "", "1", false],
      ["", "AAAA", "1", false],
    ],
  );
});

test("answers go newest first, whatever their time zone", () => {
  const ats = ["2026-12-26T10:00:00Z", "2026-12-28T10:00:00Z", "2026-12-28T11:30:00+02:00"];
  const { games } = read([game({ answers: ats.map((at) => answer({ at })) })]);
  assert.deepEqual(games[0].answers.map(({ at }) => at), [ats[1], ats[2], ats[0]]);
});

test("search finds every word in the name or the number, ignoring case", () => {
  const { games } = read([
    game({ name: "Paper Boats", number: "" }),
    game({ name: "MADEUP RACER", number: "ZZTE", answers: [answer({ line: "boats" })] }),
    game({ name: "MADEUP QUEST", number: "ZZQP", fingerprint: "abcdefabcdef" }),
  ]);
  const found = (query) => searchGames(games, query).map(({ name }) => name);
  assert.deepEqual(found("paper"), ["Paper Boats"]);
  assert.deepEqual(found("BOATS"), ["Paper Boats"], "players' lines are not searched");
  assert.deepEqual(found("zzte"), ["MADEUP RACER"]);
  assert.deepEqual(found("  zzqp   made "), ["MADEUP QUEST"]);
  assert.deepEqual(found("madeup"), ["MADEUP QUEST", "MADEUP RACER"]);
  for (const all of ["", "   "]) assert.equal(found(all).length, 3);
  for (const none of ["racer zzqp", "abcdef", ".*", "\\"]) assert.deepEqual(found(none), [], none);
});

test("hostile text comes out as it went in", () => {
  const hostile = [
    "<script>alert(1)</script>",
    '"><img src=x onerror=alert(1)>',
    "javascript:alert(1)",
    "${{ github.token }}",
    "&lt;b&gt; &amp;",
    "\u202eesrever \u05e9\u05dc\u05d5\u05dd",
    "  spaces\nand lines  ",
    "__proto__",
    "x".repeat(10_000),
  ];
  for (const text of hostile) {
    const { games } = read([game({ name: text, number: text, fingerprint: text, answers: [answer({ version: text, line: text })] })]);
    const [{ name, number, fingerprint, answers }] = games;
    for (const shown of [name, number, fingerprint, answers[0].version, answers[0].line]) assert.equal(shown, text);
    assert.equal(searchGames(games, text).length, 1);
  }
});

test("the lists the job makes of the sample are read whole", () => {
  const { lists } = buildLists(JSON.parse(readFileSync("tests/fixtures/issues.json", "utf8")));
  for (const console of CONSOLES) {
    const published = JSON.parse(JSON.stringify(lists[console]));
    const { games, skipped } = readList(console, published);
    assert.equal(skipped, 0);
    assert.ok(games.length > 0, console);
    assert.equal(games.length, published.games.length);
    for (const { shared, ...shown } of games) {
      const sent = published.games.find(({ fingerprint, name, number }) =>
        fingerprint === shown.fingerprint && name === shown.name && number === shown.number);
      assert.deepEqual(shown, sent);
    }
  }
});

test("the page's part loads neither the job's code nor anything of Node or the emulator", () => {
  const loaded = new Set();
  const visit = (file) => {
    if (loaded.has(file)) return;
    loaded.add(file);
    const source = readFileSync(`src/features/gamelist/${file}.ts`, "utf8");
    for (const [, from] of source.matchAll(/^(?:import|export) (?!type )[^;]*?from "([^"]+)";/gm)) {
      // The version's rules are not only the lists'.
      assert.match(from, /^\.\/\w+$|^\.\.\/version$/, `${file}.ts imports ${from}`);
      visit(from.replace(/^\.\//, ""));
    }
  };
  visit("page");
  assert.deepEqual([...loaded].sort(), ["../version", "entry", "identity", "page", "repairs", "rules"]);
});
