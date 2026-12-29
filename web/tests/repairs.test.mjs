// "Please test again": which repairs are recorded and which answers count
// after one (src/features/gamelist/repairs.ts and rules.ts), and the command
// that records them (scripts/repaired.mjs). Every entry and repair here is
// made up, and the repository's own repairs.txt is never written. Run with
// `npm test`.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { ANSWERS_MAX, buildLists } from "../src/features/gamelist/list.ts";
import { indexList, lightOf } from "../src/features/gamelist/lookup.ts";
import { readList } from "../src/features/gamelist/page.ts";
import { hasRepair, parseRepairs } from "../src/features/gamelist/repairs.ts";
import { summarise } from "../src/features/gamelist/rules.ts";
import { buildVersion } from "../src/features/version.ts";
import { MADE_UP_LIGHTS, madeUpIssues } from "../scripts/lib/made-up.mjs";
import { runScript } from "./fake-github.mjs";

const FILE = "20a1c5e80b97";
const HACK = "77d0c5e80b97";
const OLD = "0.1.0+20261226000000.aaaaaaa";
const REPAIR = "0.1.0+20261227000000.bbbbbbb";
const NEW = "0.1.0+20261228000000.ccccccc";
const DIRTY = "0.1.0+20261229000000.ccccccc-dirty";
const LOCAL = "0.1.0+20261229000000.local";
const REPAIRS = new Map([[FILE, REPAIR]]);

const scratch = mkdtempSync(join(tmpdir(), "pipit-repairs-"));
after(() => rmSync(scratch, { recursive: true, force: true }));
let files = 0;
const newFile = () => join(scratch, `${++files}.txt`);
const fileOf = (text) => {
  const path = newFile();
  writeFileSync(path, text);
  return path;
};

let seq = 1;
/** An account's answer from a Pipit version; each is sent a second after the one before. */
const report = (account, answer, version, fingerprint = FILE) => ({
  account,
  at: new Date(Date.UTC(2026, 11, 30) + seq * 1000).toISOString(),
  seq: seq++,
  entry: { schema: 1, console: "gba", name: "MADEUP RACER", number: "ZZTE", fingerprint, version, answer, line: "" },
});

/** The light, the yes, no and crashed counts, and `before`, of the one game in `reports`. */
function only(reports, repairs = REPAIRS) {
  const { games } = summarise(reports, repairs);
  assert.equal(games.length, 1);
  const [{ light, counts, repair }] = games;
  return [light, counts.yes, counts.no, counts.crashed, repair?.before];
}

test("without a repair nothing changes", () => {
  const reports = [report(1, "yes", OLD), report(2, "crashed", LOCAL)];
  assert.deepEqual(only(reports, new Map()), ["mixed", 1, 0, 1, undefined]);
  assert.deepEqual(summarise(reports, new Map([[HACK, REPAIR]])), summarise(reports));
  assert.ok(!("repair" in summarise(reports).games[0]));
});

test("a repaired game asks to be tested again, whatever was answered before", () => {
  for (const answer of ["yes", "no", "crashed"]) {
    assert.deepEqual(only([report(1, answer, OLD), report(2, answer, OLD)]), ["retest", 0, 0, 0, 2], answer);
  }
  assert.deepEqual(summarise([report(1, "no", OLD)], REPAIRS).games[0].repair, { version: REPAIR, before: 1 });
});

test("the first answer from a Pipit with the repair gives the usual light again", () => {
  const before = [report(1, "crashed", OLD), report(2, "crashed", OLD)];
  assert.deepEqual(only([...before, report(3, "yes", NEW)]), ["second", 1, 0, 0, 2]);
  assert.deepEqual(only([...before, report(3, "yes", REPAIR)]), ["second", 1, 0, 0, 2], "the very build with the repair");
  assert.deepEqual(only([...before, report(1, "yes", NEW), report(2, "yes", NEW)]), ["works", 2, 0, 0, 0]);
  assert.deepEqual(only([...before, report(1, "no", NEW)]), ["problems", 0, 1, 0, 1]);
});

test("a build with uncommitted changes, or without git, counts neither way", () => {
  for (const version of [DIRTY, LOCAL, "0.2", "my own build"]) {
    for (const answer of ["yes", "crashed"]) {
      assert.deepEqual(only([report(1, answer, version)]), ["retest", 0, 0, 0, 1], version);
      assert.deepEqual(only([report(1, answer, version), report(2, "yes", NEW)]), ["second", 1, 0, 0, 1], version);
    }
  }
});

test("an account's answer from after the repair stands, even when it sends one from an older Pipit later", () => {
  const good = report(1, "yes", NEW);
  for (const version of [OLD, DIRTY]) {
    const later = report(1, "crashed", version);
    assert.deepEqual(only([good, later]), ["second", 1, 0, 0, 0]);
    assert.deepEqual(only([later, good]), ["second", 1, 0, 0, 0]);
  }
  assert.deepEqual(only([good, report(1, "no", NEW)]), ["problems", 0, 1, 0, 0], "of two after it, the later");
});

test("a repair of one game leaves a hack of it alone, and the other way round", () => {
  const reports = [report(1, "crashed", OLD), report(2, "yes", OLD, HACK), report(3, "yes", OLD, ""), report(4, "yes", OLD, HACK)];
  const lights = (repairs) => Object.fromEntries(summarise(reports, repairs).games.map(({ fingerprint, light }) => [fingerprint, light]));
  assert.deepEqual(lights(REPAIRS), { [FILE]: "retest", [HACK]: "works", "": "second" });
  assert.deepEqual(lights(new Map([[HACK, REPAIR]])), { [FILE]: "problems", [HACK]: "retest", "": "second" });
});

test("a repair of a file nobody answered about lists nothing", () => {
  assert.deepEqual(summarise([], REPAIRS).games, []);
});

test("the record: comments, blank lines and line endings; the latest of several repairs wins", () => {
  const lines = [`${FILE} ${REPAIR} froze`, `${FILE}\t${NEW}`, `${FILE}  ${OLD}  an older one`, `  ${HACK} ${OLD}  `];
  for (const end of ["\n", "\r\n"]) {
    for (const order of [lines, lines.toReversed()]) {
      const { repairs, skipped } = parseRepairs(["\ufeff# a comment", "", ...order, "   # another", ""].join(end));
      assert.deepEqual([...repairs].sort(), [[FILE, NEW], [HACK, OLD]]);
      assert.deepEqual(skipped, []);
    }
  }
  assert.deepEqual(parseRepairs(""), { repairs: new Map(), skipped: [] });
});

test("a broken line is skipped by its number, and the others stay", () => {
  const bad = ["nonsense", FILE, `${FILE.toUpperCase()} ${NEW}`, `${FILE}0 ${NEW}`, `20a1 ${NEW}`, `${FILE} 0.1.0`, `${FILE} ${DIRTY}`, `${FILE} ${LOCAL}`, `${NEW} ${FILE}`, `__proto__ ${NEW}`];
  const { repairs, skipped } = parseRepairs([...bad, `${FILE} ${REPAIR} good`].join("\n"));
  assert.deepEqual([...repairs], [[FILE, REPAIR]]);
  assert.deepEqual(skipped, bad.map((_, i) => i + 1));
});

test("the repository's own record can be read", () => {
  assert.deepEqual(parseRepairs(readFileSync("../repairs.txt", "utf8")).skipped, []);
});

/** A library game and its made-up issues. */
const owned = { id: FILE.padEnd(40, "0"), system: "gba", header: { name: "MADEUP RACER", number: "ZZTE" } };
const throughFile = (list) => readList("gba", JSON.parse(JSON.stringify(list)));

test("the published list carries the repair to the page and to the game's card", () => {
  const { lists } = buildLists(madeUpIssues([{ entry: owned, light: "mixed", version: OLD }]), REPAIRS);
  const page = throughFile(lists.gba);
  const [game] = page.games;
  assert.deepEqual([game.light, game.counts, game.repair], ["retest", { yes: 0, no: 0, crashed: 0 }, { version: REPAIR, before: 2 }]);
  // Older answers stay readable, and the page can tell which they are.
  assert.deepEqual(game.answers.map(({ version }) => hasRepair(version, REPAIR)), [false, false]);
  assert.equal(lightOf({ gba: indexList("gba", page) }, owned).light, "retest");
  assert.ok(!MADE_UP_LIGHTS.includes("retest"));
  assert.equal(hasRepair(null, REPAIR), false, "a version the list could not keep");
});

test("before counts every account, past the answers that are listed", () => {
  const many = Array.from({ length: ANSWERS_MAX + 5 }, () => ({ entry: owned, light: "second", version: OLD }));
  const [game] = buildLists(madeUpIssues(many), REPAIRS).lists.gba.games;
  assert.deepEqual([game.answers.length, game.repair.before], [ANSWERS_MAX, ANSWERS_MAX + 5]);
});

test("an older list without repairs reads as before, and a malformed repair is dropped alone", () => {
  const { lists } = buildLists(madeUpIssues([{ entry: owned, light: "works" }]));
  const plain = throughFile(lists.gba);
  assert.ok(!("repair" in lists.gba.games[0]) && !("repair" in plain.games[0]));
  const bad = [null, "x", [], {}, { version: REPAIR }, { version: DIRTY, before: 1 }, { version: "<b>", before: 1 }, { version: REPAIR, before: -1 }, { version: REPAIR, before: "1" }];
  for (const repair of bad) {
    assert.deepEqual(throughFile({ ...lists.gba, games: [{ ...lists.gba.games[0], repair }] }), plain, JSON.stringify(repair));
  }
});

test("the list commands take a record of repairs, and go on past a broken line", async () => {
  const issues = fileOf(JSON.stringify(madeUpIssues([{ entry: owned, light: "works" }])));
  const record = fileOf(`SECRET-WORDS\n${FILE} ${REPAIR} froze\n`);
  const folder = join(scratch, "lists");
  const { status, output } = await runScript("game-list.mjs", [issues, folder, "--repairs", record]);
  assert.equal(status, 0, output);
  assert.match(output, /^Repaired games: 1\nRepairs left out, broken: line 1$/m);
  assert.doesNotMatch(output, /SECRET-WORDS/);
  assert.equal(JSON.parse(readFileSync(join(folder, "gba.json"), "utf8")).games[0].light, "retest");

  const site = join(scratch, "site");
  assert.equal((await runScript("game-list.mjs", [issues, site])).status, 0);
  writeFileSync(join(site, "index.html"), "app");
  const joined = await runScript("site-list.mjs", ["--repairs", record, issues, site]);
  assert.equal(joined.status, 0, joined.output);
  assert.equal(JSON.parse(readFileSync(join(site, "list", "gba.json"), "utf8")).games[0].light, "retest");

  const none = join(scratch, "none");
  const missing = await runScript("game-list.mjs", [issues, none, "--repairs", newFile()]);
  assert.equal(missing.status, 1);
  assert.ok(!existsSync(none));
});

const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).trim();

test("the command adds the line of a commit, which reads back", async () => {
  const hash = git("rev-parse", "HEAD");
  const time = Number(git("log", "-1", "--no-show-signature", "--format=%ct", hash)) * 1000;
  const { version: release } = JSON.parse(git("show", `${hash}:web/package.json`));
  const version = buildVersion(release, { hash, time, dirty: false }, 0);
  const path = newFile();
  // Without a last line break, the line before must not be joined.
  writeFileSync(path, `${HACK} ${OLD} kept`);
  const { status, output } = await runScript("repaired.mjs", [FILE, "--commit", hash, "Froze", "on the\ntitle screen", "--repairs", path]);
  assert.equal(status, 0, output);
  assert.equal(readFileSync(path, "utf8"), `${HACK} ${OLD} kept\n${FILE}  ${version}  Froze on the title screen\n`);
  assert.deepEqual([...parseRepairs(readFileSync(path, "utf8")).repairs], [[HACK, OLD], [FILE, version]]);

  const fresh = newFile();
  assert.equal((await runScript("repaired.mjs", [FILE, "HEAD by default", "--repairs", fresh])).status, 0);
  assert.deepEqual([...parseRepairs(readFileSync(fresh, "utf8")).repairs], [[FILE, version]]);
});

test("a bad fingerprint, commit or call writes nothing", async () => {
  const path = newFile();
  const bad = [
    [],
    [FILE],
    [FILE, " "],
    [FILE.toUpperCase(), "note"],
    [`${FILE}00`, "note"],
    [FILE, "note", "--commit", "no-such-commit"],
    [FILE, "note", "--commit", "--all"],
    [FILE, "note", "--commit"],
    [FILE, "note", "--comit", "HEAD"],
  ];
  const results = await Promise.all(bad.map((args) => runScript("repaired.mjs", ["--repairs", path, ...args])));
  for (const [i, { status, output }] of results.entries()) assert.ok(status === 1 && output !== "", bad[i].join(" "));
  assert.ok(!existsSync(path));
});
