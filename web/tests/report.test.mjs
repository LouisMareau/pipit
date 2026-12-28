// The problem report (src/features/gamelist/report.ts), and its way through an
// entry and GitHub's address (entry.ts, form.ts, github.ts). Every run and
// entry here is made up, and nothing is opened or sent. Run with `npm test`.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { CAPS, parseEntry } from "../src/features/gamelist/entry.ts";
import { FIELDS } from "../src/features/gamelist/form.ts";
import { MAX_ADDRESS, MAX_SIGN_IN, newEntryUrl, signInAddress } from "../src/features/gamelist/github.ts";
import { fitReport, problemReport } from "../src/features/gamelist/report.ts";
import { summarise } from "../src/features/gamelist/rules.ts";
import { sender } from "../src/features/sender.ts";

const U32 = 0xffffffff;

const run = (more = {}) => ({ requests: [], more: 0, stop: null, version: "0.1.0", linked: false, ...more });
const request = (kind, number = 0, count = 1, unit = 0) => ({ kind, unit, number, count });
const linesOf = (console, more) => problemReport(console, run(more)).split("\n");
/** The lines after the first four. */
const after = (console, more) => linesOf(console, more).slice(4);
/** As many requests as a core keeps, each making as long a line as there is. */
const fullRecord = () => Array.from({ length: 32 }, (_, i) => request(9, U32 - i, U32, 1));

const entry = (more = {}) => ({
  schema: 1,
  console: "gba",
  name: "TEST QUEST",
  number: "TEST",
  fingerprint: "0123456789ab",
  version: "0.1.0+20261226075436.49136f3",
  answer: "no",
  line: "Fine.",
  ...more,
});
const carried = (url) => new URL(url).searchParams.get("report");

/** The report in the address, once the address is known to fit and the preview to say the same. */
function sentReport(made) {
  const url = newEntryUrl(made);
  assert.ok(url.length <= MAX_ADDRESS, `${url.length}`);
  assert.ok(signInAddress(url).length <= MAX_SIGN_IN, `${signInAddress(url).length}`);
  const { fields } = sender.preview(made);
  assert.deepEqual(fields.map(({ value }) => value), FIELDS.map(({ id }) => new URL(url).searchParams.get(id) ?? ""));
  return carried(url);
}

test("the whole report of a crash", () => {
  const crashed = run({
    requests: [request(3, 0, 3), request(1, 0x2a)],
    stop: { how: "crashed", at: "crates/gba/src/dma.rs:120" },
  });
  assert.equal(
    problemReport("gba", crashed),
    [
      "Pipit report 1",
      "Stopped: Pipit crashed at crates/gba/src/dma.rs:120",
      "Played: alone",
      "Unanswered requests: 2",
      "bios-call 0x2A x1",
      "undefined-thumb x3",
    ].join("\n"),
  );
});

test("a run with nothing to tell says so, and so does a game never played", () => {
  assert.deepEqual(linesOf("gba"), ["Pipit report 1", "Stopped: no, Pipit kept running", "Played: alone", "Unanswered requests: none"]);
  assert.equal(problemReport("gba", null), "Pipit report 1\nNo record: the game has not been played since Pipit started keeping one.");
});

test("each way a run can stop, and playing together", () => {
  const stopped = (stop) => linesOf("gba", { stop })[1];
  assert.equal(stopped({ how: "froze" }), "Stopped: Pipit stopped answering");
  assert.equal(stopped({ how: "crashed", at: "outside" }), "Stopped: Pipit crashed outside its own code");
  assert.equal(stopped({ how: "crashed", at: null }), "Stopped: Pipit crashed, place unknown");
  assert.equal(linesOf("gba", { linked: true })[2], "Played: linked");
});

test("every kind the cores know has its words, the most useful first", () => {
  const requests = Array.from({ length: 11 }, (_, i) => request(i + 1, 6));
  assert.deepEqual(after("gbc", { requests }), [
    "cartridge 0x06 x1",
    "bios-call 0x06 x1",
    // Without their number, whatever it is: it could only be a piece of the game.
    "undefined-arm x1",
    "undefined-thumb x1",
    "illegal-instruction x1",
    "card-command 0x06 x1",
    "save-command 0x06 x1",
    "3d-command 0x06 x1",
    "firmware-command 0x06 x1",
    "register 0x06 x1",
    "microphone 0x06 x1",
  ]);
});

test("the report's kinds are the ones of the core's list", () => {
  const source = readFileSync(new URL("../../crates/common/src/unanswered.rs", import.meta.url), "utf8");
  const codes = [...source.matchAll(/pub const \w+: u8 = (\d+);/g)].map(([, code]) => Number(code));
  assert.ok(codes.length >= 11);
  for (const code of codes) assert.doesNotMatch(after("gba", { requests: [request(code)] })[0], /^kind-/, `${code}`);
});

test("within a kind the most frequent comes first, and the record is left as it was", () => {
  const requests = [request(1, 0x30, 2), request(1, 0x2b, 9), request(1, 0x2a, 2)];
  const before = structuredClone(requests);
  assert.deepEqual(after("gba", { requests }), ["bios-call 0x2B x9", "bios-call 0x2A x2", "bios-call 0x30 x2"]);
  assert.deepEqual(requests, before);
});

test("a DS request says which processor asked", () => {
  const requests = [request(1, 0x1d, 2, 0), request(1, 0x1d, 1, 1), request(3, 0, 1, 1)];
  assert.deepEqual(after("nds", { requests }), ["bios-call 0x1D (ARM9) x2", "bios-call 0x1D (ARM7) x1", "undefined-thumb (ARM7) x1"]);
});

test("a console and kinds not known today are reported all the same", () => {
  for (const console of ["ps1", "later", "constructor", ""]) {
    assert.deepEqual(after(console, { requests: [request(40, 0x1234, 3, 2), request(32), request(1, 0x2a)] }), [
      "bios-call 0x2A x1",
      "kind-40 0x1234 (unit 2) x3",
      "kind-32 0x00 x1",
    ]);
  }
  // Entries are another matter: the list takes only the consoles it knows.
  assert.equal(parseEntry(entry({ console: "later", report: problemReport("later", run()) })), null);
});

test("requests that did not fit the core's list are counted", () => {
  assert.deepEqual(after("gba", { requests: [request(1, 0x2a)], more: 7 }), ["bios-call 0x2A x1", "(7 more did not fit the record)"]);
});

test("the fullest record is cut to what an entry holds, and says so", () => {
  const text = problemReport("nds", run({ requests: fullRecord(), more: U32, stop: { how: "froze" } }));
  assert.ok(text.length <= CAPS.report && text.length > CAPS.report - 100, `${text.length}`);
  const lines = text.split("\n");
  assert.equal(lines[3], "Unanswered requests: 32");
  assert.equal(lines.at(-2), `(${U32} more did not fit the record)`);
  const left = Number(lines.at(-1).match(/^\((\d+) lines? left out to fit the address\)$/)[1]);
  assert.equal(lines.length - 6 + left, 32);
  assert.match(text, /^[\x20-\x7e\n]*$/);
  assert.equal(parseEntry(entry({ report: text })).report, text);
});

test("a cut takes the last requests first, and adds to an earlier cut", () => {
  const text = problemReport("gba", run({ requests: [request(6, 2), request(1, 0x2a), request(5, 3)], more: 1 }));
  const once = fitReport(text, (shorter) => !shorter.includes("register"));
  assert.deepEqual(once.split("\n").slice(4), [
    "cartridge 0x03 x1",
    "bios-call 0x2A x1",
    "(1 more did not fit the record)",
    "(1 line left out to fit the address)",
  ]);
  const twice = fitReport(once, (shorter) => !shorter.includes("bios-call"));
  assert.deepEqual(twice.split("\n").slice(4), ["cartridge 0x03 x1", "(1 more did not fit the record)", "(2 lines left out to fit the address)"]);
  assert.equal(fitReport(text, () => true), text);
  assert.equal(fitReport(text, () => false), "");
  assert.equal(fitReport("", () => false), "");
});

test("a usual report arrives whole, between the answer and the line", () => {
  const report = problemReport("gba", run({ requests: [request(1, 0x2a), request(6, 2)], stop: { how: "crashed", at: "crates/gba/src/dma.rs:120" } }));
  const made = entry({ answer: "crashed", report });
  assert.equal(sentReport(made), report);
  assert.deepEqual([...new URL(newEntryUrl(made)).searchParams.keys()].slice(-3), ["answer", "report", "line"]);
});

test("the longest entry with the fullest record fits the address: only requests are cut", () => {
  for (const char of ["&", "%", "X"]) {
    for (const line of ["🎮".repeat(CAPS.line), "é+&".repeat(66)]) {
      const longest = entry({
        console: "nds",
        name: char.repeat(CAPS.name),
        number: char.repeat(CAPS.number),
        version: char.repeat(CAPS.version),
        answer: "crashed",
        line,
        report: problemReport("nds", run({ requests: fullRecord(), more: U32, stop: { how: "crashed", at: "crates/nds/src/memory/arm9.rs:12345" }, linked: true })),
      });
      const report = sentReport(longest);
      const lines = report.split("\n");
      assert.deepEqual(lines.slice(0, 4), [
        "Pipit report 1",
        "Stopped: Pipit crashed at crates/nds/src/memory/arm9.rs:12345",
        "Played: linked",
        "Unanswered requests: 32",
      ]);
      assert.equal(lines.at(-2), `(${U32} more did not fit the record)`);
      const left = Number(lines.at(-1).match(/^\((\d+) lines left out to fit the address\)$/)[1]);
      assert.ok(left < 32, "some requests are still there");
      // Every request is either shown or counted as left out.
      assert.equal(lines.length - 6 + left, 32);
      const sent = new URL(newEntryUrl(longest)).searchParams;
      assert.equal(sent.get("line"), line);
      assert.equal(sent.get("game-name"), longest.name);
      assert.equal(sent.get("game-number"), longest.number);
      assert.equal(sent.get("pipit-version"), longest.version);
    }
  }
});

test("a report at the cap fits every address, whatever it is made of", () => {
  for (const text of ["%".repeat(CAPS.report), "%\n".repeat(CAPS.report / 2), "a & b = c # + % ?\n".repeat(80)]) {
    sentReport(entry({ line: "🎮".repeat(CAPS.line), report: text }));
  }
});

test("without a report, an entry and its address are as they were", () => {
  const plain = newEntryUrl(entry());
  assert.equal(new URL(plain).searchParams.has("report"), false);
  assert.ok(!("report" in parseEntry(entry())));
  for (const report of [undefined, null, "", " \n", 1, {}, ["text"], "x".repeat(CAPS.report + 1)]) {
    assert.deepEqual(parseEntry(entry({ report })), parseEntry(entry()), JSON.stringify(report));
    assert.equal(newEntryUrl(entry({ report })), plain);
  }
});

test("a Yes carries no report", () => {
  const report = problemReport("gba", run());
  assert.ok(!("report" in parseEntry(entry({ answer: "yes", report }))));
  assert.equal(newEntryUrl(entry({ answer: "yes", report })), newEntryUrl(entry({ answer: "yes" })));
  for (const answer of ["no", "crashed"]) assert.equal(parseEntry(entry({ answer, report })).report, report);
});

test("a report keeps printable ASCII and line breaks only", () => {
  assert.equal(parseEntry(entry({ report: " a\r\nb\rc\u0000\u001b\u202e\u2028é🎮\td \n" })).report, "a\nb\ncd");
  assert.equal(parseEntry(entry({ report: "x".repeat(CAPS.report) })).report.length, CAPS.report);
  const special = "a+b & c=d # 100% ? \"q\" 'q' <b> `code` \\ /\n&labels=x&title=y %26";
  assert.equal(sentReport(entry({ report: special })), special);
});

test("the light is the same with a report and without", () => {
  const report = problemReport("gba", run({ requests: fullRecord(), stop: { how: "froze" } }));
  const summary = (more) =>
    summarise(["yes", "no", "crashed", "yes"].map((answer, i) => ({ account: i + 1, at: "2026-12-28T10:00:00Z", seq: i + 1, entry: entry({ answer, ...more }) })));
  assert.deepEqual(summary({ report }), summary({}));
  assert.deepEqual(summary({ report: 7 }), summary({}));
  assert.equal(summary({}).games[0].light, "mixed");
});

test("nothing else a caller holds reaches the report or the address", () => {
  const secret = {
    fileName: "secret.gba",
    path: "C:\\Games\\secret",
    title: "secret",
    save: new Uint8Array([0x5e]),
    bios: "secret",
    bytes: "secret",
    opcode: "secret",
    message: "secret",
  };
  const requests = [request(1, 0x2a), request(2, 0, 4)];
  const at = "crates/gba/src/dma.rs:120";
  const clean = problemReport("gba", run({ requests, stop: { how: "crashed", at } }));
  const full = run({ requests: requests.map((r) => ({ ...r, ...secret })), stop: { how: "crashed", at, ...secret }, ...secret });
  assert.equal(problemReport("gba", full), clean);
  assert.equal(newEntryUrl(entry({ ...secret, report: clean })), newEntryUrl(entry({ report: clean })));
  // Text where a number belongs, as a damaged browser storage could hold, becomes a number.
  const damaged = problemReport("gba", run({ requests: [request("secret", "secret", "secret", "secret")], more: "secret" }));
  assert.equal(damaged.split("\n")[4], "kind-0 0x00 x0");
  assert.doesNotMatch(damaged, /secret/);
});

test("a crash names no place but a line of Pipit's own source", () => {
  for (const at of [
    "C:\\Users\\someone\\pipit\\crates\\gba\\src\\dma.rs:120",
    "/home/someone/pipit/crates/gba/src/dma.rs:120",
    "crates/gba/src/dma.rs",
    "crates/gba/src/dma.rs:120 index 7",
    "crates/gba/src/dma.rs:120\nsecret",
    "crates/../../someone/src/a.rs:1",
    `crates/gba/src/${"a".repeat(200)}.rs:1`,
    "secret.gba",
    "",
  ]) {
    assert.equal(linesOf("gba", { stop: { how: "crashed", at } })[1], "Stopped: Pipit crashed outside its own code", at);
  }
});
