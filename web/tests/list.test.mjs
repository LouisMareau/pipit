// How GitHub's issues become the published lists (src/features/gamelist/
// issue.ts, links.ts and list.ts). Every issue here is made up, in the shape
// GitHub's API gives them, and nothing is fetched. Run with `npm test`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { parseEntry } from "../src/features/gamelist/entry.ts";
import { formFields } from "../src/features/gamelist/form.ts";
import { DROP_REASONS, readIssue } from "../src/features/gamelist/issue.ts";
import { hasLink } from "../src/features/gamelist/links.ts";
import { ANSWERS_MAX, buildLists } from "../src/features/gamelist/list.ts";

const VERSION = "0.1.0+20261226075436.49136f3";
const FENCE = "```";

const entry = (more = {}) => ({
  schema: 1,
  console: "gba",
  name: "MADEUP RACER",
  number: "ZZTE",
  fingerprint: "20a1c5e80b97",
  version: VERSION,
  answer: "yes",
  line: "Fine.",
  ...more,
});

/**
 * The text GitHub makes of a sent form, without a problem report. `fence: false`
 * leaves the player's line outside a code block.
 */
function bodyOf(fields, { fence = true } = {}) {
  return formFields(fields)
    .filter(({ id }) => id !== "report")
    .map(({ id, heading, value }) => {
      const shown = value === "" ? "_No response_" : id === "line" && fence ? `${FENCE}text\n${value}\n${FENCE}` : value;
      return `### ${heading}\n\n${shown}`;
    })
    .join("\n\n");
}

// Numbers that cannot turn up in the output by chance.
const ACCOUNT = 900_000_000;
let nextNumber = 700_000_001;

/** An issue from `account`; `fields` change its entry, `more` the issue itself. */
function issue(account, fields = {}, more = {}) {
  const number = nextNumber++;
  return {
    number,
    title: "Whatever the title says",
    state: "open",
    created_at: "2026-12-28T10:00:00Z",
    user: { id: ACCOUNT + account, login: `made-up-login-${account}` },
    labels: [{ name: "game report" }],
    body: bodyOf(entry(fields)),
    ...more,
  };
}

/** The numbers of the dropped issues, only the reasons that have some. */
const drops = ({ dropped }) => Object.fromEntries(Object.entries(dropped).filter(([, numbers]) => numbers.length));

/** The light and the yes, no and crashed counts of the one Advance game in `issues`. */
function only(...issues) {
  const { games } = buildLists(issues).lists.gba;
  assert.equal(games.length, 1);
  const [{ light, counts }] = games;
  return [light, counts.yes, counts.no, counts.crashed];
}

/** The player's line after its way through GitHub, as the list holds it. */
function lineThrough(line) {
  const { lists, dropped } = buildLists([issue(1, { line })]);
  assert.equal(lists.gba.games.length, 1, `${line.slice(0, 80)}: ${JSON.stringify(dropped)}`);
  return lists.gba.games[0].answers[0].line;
}

test("a sent form reads back to the same entry", () => {
  const entries = [
    entry(),
    entry({ console: "gbc", name: "TEST QUEST", number: "H-3C", answer: "no", line: "No sound 🎮" }),
    entry({ console: "nds", number: "", fingerprint: "", answer: "crashed", line: "" }),
    entry({ name: "" }),
  ];
  for (const sent of entries) {
    assert.deepEqual(parseEntry(sent), sent);
    for (const fence of [true, false]) {
      const body = bodyOf(sent, { fence });
      for (const text of [body, body.replaceAll("\n", "\r\n"), `\n\n${body}\n\n`]) {
        const { entry: read } = readIssue(issue(1, {}, { body: text }));
        assert.deepEqual(read, sent, JSON.stringify(text));
      }
    }
  }
});

test("an empty code block, or one that says there is no response, is an empty line", () => {
  const head = bodyOf(entry({ line: "" })).replace(/_No response_$/, "");
  for (const line of [`${FENCE}text\n${FENCE}`, `${FENCE}text\n\n${FENCE}`, `${FENCE}text\n_No response_\n${FENCE}`, ""]) {
    assert.equal(readIssue(issue(1, {}, { body: head + line })).entry.line, "", JSON.stringify(line));
  }
});

test("a problem report between the answer and the line is ignored, there or not, and never published", () => {
  const line = "### In your own words";
  const reports = ["_No response_", `${FENCE}text\nPipit report 1\nDevice: SECRET-DEVICE\nhttps://example.com\n${FENCE}`];
  for (const answer of ["yes", "crashed"]) {
    const sent = entry({ answer });
    const without = bodyOf(sent);
    for (const report of reports) {
      const body = without.replace(line, () => `### Pipit report\n\n${report}\n\n${line}`);
      for (const text of [without, body, body.replaceAll("\n", "\r\n")]) {
        const one = issue(1, {}, { body: text });
        assert.deepEqual(readIssue(one).entry, sent, JSON.stringify(text));
        assert.doesNotMatch(JSON.stringify(buildLists([one]).lists), /SECRET-DEVICE/);
      }
    }
  }
  // Its heading inside the player's line is only text, like any other.
  assert.equal(lineThrough("Fine.\n### Pipit report\nHi"), "Fine. ### Pipit report Hi");
});

test("only the block around the line is taken off, not one the player wrote", () => {
  assert.equal(lineThrough("a\n```\nb\n```"), "a ``` b ```");
  const body = bodyOf(entry({ line: `${FENCE}text\nnever closed` }), { fence: false });
  assert.equal(readIssue(issue(1, {}, { body })).entry.line, "```text never closed");
});

test("who, when and which number come from the issue, never from its text", () => {
  const line = "account: 5, at: 2001-01-01T00:00:00Z, number: 3";
  const sent = issue(1, { line }, { title: "account 5" });
  const { account, at, seq } = readIssue(sent);
  assert.deepEqual([account, at, seq], [ACCOUNT + 1, "2026-12-28T10:00:00Z", sent.number]);
});

test("all four lights, and a second account turns a game green", () => {
  assert.deepEqual(only(issue(1)), ["second", 1, 0, 0]);
  assert.deepEqual(only(issue(1), issue(2)), ["works", 2, 0, 0]);
  assert.deepEqual(only(issue(1), issue(2, { answer: "no" }), issue(3, { answer: "crashed" })), ["mixed", 1, 1, 1]);
  assert.deepEqual(only(issue(1, { answer: "crashed" })), ["problems", 0, 0, 1]);
});

test("an edited entry counts as it now reads", () => {
  const before = issue(1);
  const after = { ...before, body: bodyOf(entry({ answer: "crashed", line: "Not any more." })) };
  assert.deepEqual(only(before), ["second", 1, 0, 0]);
  assert.deepEqual(only(after), ["problems", 0, 0, 1]);
});

test("a repeated account counts once, with its later entry", () => {
  const first = issue(1);
  const later = issue(1, { answer: "no", line: "Later." }, { created_at: "2026-12-28T11:00:00Z" });
  for (const issues of [[first, later], [later, first]]) {
    assert.deepEqual(only(...issues), ["problems", 0, 1, 0]);
    assert.deepEqual(buildLists(issues).lists.gba.games[0].answers.map(({ line }) => line), ["Later."]);
  }
});

test("the label removes an entry, and the account's older one counts again", () => {
  const older = issue(1);
  const later = { answer: "no" };
  for (const label of [{ name: "not listed" }, { name: "Not Listed" }, "not listed", "NOT LISTED"]) {
    const removed = issue(1, later, { created_at: "2026-12-28T11:00:00Z", labels: ["game report", label] });
    assert.deepEqual(only(older, removed), ["second", 1, 0, 0]);
    assert.deepEqual(drops(buildLists([older, removed])), { removed: [removed.number] });
  }
  // The words alone, and other labels, remove nothing.
  assert.deepEqual(only(issue(1, { line: "not listed" }, { labels: ["listed", { name: null }, null] })), ["second", 1, 0, 0]);
});

test("a closed entry, or one without labels, still counts", () => {
  for (const more of [{ state: "closed" }, { labels: [] }, { labels: undefined }]) {
    assert.deepEqual(only(issue(1, {}, more)), ["second", 1, 0, 0]);
  }
});

test("what is not an entry is dropped, each under its reason", () => {
  const body = bodyOf(entry());
  const cases = {
    "not-entry": [
      issue(1, {}, { pull_request: { url: "" } }),
      issue(1, {}, { body: null }),
      issue(1, {}, { body: "" }),
      issue(1, {}, { body: "The sound crackles in the menu." }),
      issue(1, {}, { body: `Hello\n\n${body}` }),
      // A plain report is not an entry, whatever else is on it.
      issue(1, {}, { body: "A bug.", labels: ["not listed"], user: null }),
    ],
    "no-account": [issue(1, {}, { user: null }), issue(1, {}, { user: { id: 10137, login: "ghost" } }), issue(1, {}, { user: {} })],
    broken: [
      issue(1, {}, { body: "### Console" }),
      issue(1, {}, { body: body.replace("### Game number", "### Number") }),
      issue(1, {}, { body: body.replace("### Game name", "### X").replace("### Game number", "### Game name").replace("### X", "### Game number") }),
      issue(1, {}, { body: body.replace("Game Boy Advance", "Game Boy Advanced") }),
      issue(1, {}, { body: body.replace("Yes", "Perhaps") }),
      issue(1, { name: "X".repeat(17) }),
      issue(1, { name: "", number: "" }),
      issue(1, { fingerprint: "not one" }),
      issue(1, { version: "" }),
      issue(1, {}, { created_at: "yesterday" }),
      issue(1, {}, { created_at: null }),
      issue(1, {}, { user: { id: -1 } }),
    ],
    link: [issue(1, { line: "Get it at example.com" }), issue(1, { name: "ROMS.COM" }), issue(1, { number: "A.COM" })],
  };
  for (const [reason, issues] of Object.entries(cases)) {
    for (const one of issues) {
      const result = buildLists([one]);
      assert.deepEqual(drops(result), { [reason]: [one.number] }, JSON.stringify(one));
      assert.deepEqual(result.lists.gba.games, []);
    }
  }
});

test("a broken issue is counted, and the others stay", () => {
  const throwing = { number: 5, get body() { throw new Error("unforeseen"); } };
  const broken = issue(3, {}, { body: "### Console\n\nGame Boy Advance" });
  const issues = [issue(1), broken, throwing, issue(2)];
  assert.deepEqual(only(...issues), ["works", 2, 0, 0]);
  assert.deepEqual(drops(buildLists(issues)), { broken: [broken.number, 5] });
  // Not even an object: GitHub would never send these.
  assert.deepEqual(drops(buildLists([null, "text", 7, []])), { "not-entry": [null, null, null, null] });
});

test("links are found in many spellings", () => {
  const links = [
    "https://example.test",
    "HTTP://EXAMPLE",
    "hxxp://example",
    "mailto:someone",
    "magnet:?xt=urn",
    "www.example",
    "example.zz/file",
    "see example.com.",
    "Example.Org",
    "(files.example.io)",
    "my-files.xyz",
    "192.0.2.1/file",
    "192.0.2.1:8080",
    // Disguised.
    "example[.]com",
    "example [ . ] com",
    "example(.)com",
    "example{.}com",
    "example[dot]com",
    "example (dot) com",
    "example {DOT} com",
    "example dot com",
    "example  DOT  com",
    "files dot example dot net",
    "exam\u200bple\u200b.\u200bcom",
    "example.c\u00adom",
    "ｅｘａｍｐｌｅ．ｃｏｍ",
    "example。com",
    "example｡com",
    "https\u200b:\u2060//example",
  ];
  for (const text of links) {
    assert.equal(hasLink(text), true, text);
    const one = issue(1, { line: `Works. ${text}` });
    assert.deepEqual(drops(buildLists([one])), { link: [one.number] }, text);
  }
});

test("ordinary text is not a link", () => {
  const texts = [
    "",
    "Fine since v1.2",
    "Froze at 9 a.m./p.m.",
    "Some sounds, e.g. the jump, are off",
    "Works great.It does",
    "Loading... then fine",
    "Yes/no, 10/10, 60 fps",
    "The dot matrix look is right",
    "Compare it: better",
    "Version 1.2.3.4 of the hack",
    "Great.Community made",
    `Played in ${VERSION}`,
  ];
  for (const text of texts) {
    assert.equal(hasLink(text), false, text);
    assert.equal(lineThrough(text), text);
  }
});

test("a link after the 200th character still drops the entry", () => {
  const one = issue(1, { line: `${"x ".repeat(150)}example.com` });
  assert.deepEqual(drops(buildLists([one])), { link: [one.number] });
});

test("an entry dropped for a link leaves the account's older one in place", () => {
  const linked = issue(1, { answer: "no", line: "www.example.com" }, { created_at: "2026-12-28T11:00:00Z" });
  assert.deepEqual(only(issue(1), linked), ["second", 1, 0, 0]);
});

test("a very long body does not stall the job", () => {
  const long = (text) => text.repeat(Math.ceil(65_000 / text.length));
  const lines = ["a.a.a.", "`", "```\n", " ", "( ", " dot ", "1.", "www", "a-", "### Console\n", "### In your own words\n", "\u200b", "ﷺ"].map(long);
  const started = performance.now();
  for (const line of lines) {
    for (const fence of [true, false]) buildLists([issue(1, {}, { body: bodyOf(entry({ line }), { fence }) })]);
  }
  buildLists(lines.map((body) => issue(1, {}, { body })));
  // It takes a small part of this; a pattern that backtracks would take minutes.
  assert.ok(performance.now() - started < 10_000);
});

test("HTML, Markdown, shell and workflow text stays as it was typed", () => {
  const texts = [
    "<script>alert(1)</script><img src=x onerror=alert(1)>",
    "&lt;b&gt; <!-- hidden -->",
    "**bold** [text](target) ![x](y) | a | b | # title",
    '"; rm -rf ~; $(whoami) `id` && echo %PATH% > out | cat',
    "${{ github.token }} ${{ secrets.GITHUB_TOKEN }}",
    "::set-output name=x::y",
    '{"schema":1,"light":"works"} \\u0041 \\n',
    "__proto__ constructor",
  ];
  for (const text of texts) {
    assert.equal(lineThrough(text), text);
    const { lists } = buildLists([issue(1, { line: text })]);
    assert.deepEqual(JSON.parse(JSON.stringify(lists)), lists);
  }
});

test("headings forged inside the player's line stay in the line", () => {
  const forged = ["Fine.", "### Console", "", "DS", "### Does it work?", "", "Crashed", "### In your own words", "", "Hi"].join("\n");
  for (const fence of [true, false]) {
    const { lists } = buildLists([issue(1, {}, { body: bodyOf(entry({ line: forged }), { fence }) })]);
    assert.deepEqual([lists.gbc.games, lists.nds.games], [[], []]);
    const [game] = lists.gba.games;
    assert.equal(game.light, "second");
    assert.equal(game.answers[0].line, "Fine. ### Console DS ### Does it work? Crashed ### In your own words Hi");
  }
  // Closing the code block early does not help either.
  const line = `a\n${FENCE}\n### Does it work?\n\nNo`;
  assert.equal(lineThrough(line), "a ``` ### Does it work? No");
});

test("each console has its list, with exactly the published fields", () => {
  const { lists } = buildLists([
    issue(1),
    issue(2, { answer: "no", line: "", version: "my own build" }, { created_at: "2026-12-28T12:00:00Z" }),
    issue(1, { console: "nds", name: "PAPER BOATS", number: "", fingerprint: "" }),
  ]);
  assert.deepEqual(lists, {
    gbc: { schema: 1, console: "gbc", games: [] },
    gba: {
      schema: 1,
      console: "gba",
      games: [
        {
          name: "MADEUP RACER",
          number: "ZZTE",
          fingerprint: "20a1c5e80b97",
          light: "mixed",
          counts: { yes: 1, no: 1, crashed: 0 },
          answers: [
            // Newest first. What is not a Pipit version is not repeated.
            { answer: "no", at: "2026-12-28T12:00:00Z", version: null, line: "" },
            { answer: "yes", at: "2026-12-28T10:00:00Z", version: VERSION, line: "Fine." },
          ],
        },
      ],
    },
    nds: {
      schema: 1,
      console: "nds",
      games: [
        {
          name: "PAPER BOATS",
          number: "",
          fingerprint: "",
          light: "second",
          counts: { yes: 1, no: 0, crashed: 0 },
          answers: [{ answer: "yes", at: "2026-12-28T10:00:00Z", version: VERSION, line: "Fine." }],
        },
      ],
    },
  });
});

test("the lists hold no account, login or issue number", () => {
  const issues = [issue(1), issue(2, { answer: "no" }), issue(3, { console: "gbc" })];
  const text = JSON.stringify(buildLists(issues).lists);
  for (const { number, user } of issues) {
    for (const secret of [number, user.id, user.login]) assert.ok(!text.includes(String(secret)), String(secret));
  }
  assert.doesNotMatch(text, /"(account|seq|user|login|title|key)"/);
});

test("no issues: an empty list for each console", () => {
  const { lists, dropped } = buildLists([]);
  const empty = (console) => ({ schema: 1, console, games: [] });
  assert.deepEqual(lists, { gbc: empty("gbc"), gba: empty("gba"), nds: empty("nds") });
  assert.deepEqual(dropped, Object.fromEntries(DROP_REASONS.map((reason) => [reason, []])));
});

test("a game lists its 50 newest answers and counts them all", () => {
  const issues = Array.from({ length: ANSWERS_MAX + 1 }, (_, i) =>
    issue(i + 1, { line: `Answer ${i}` }, { created_at: `2026-12-28T10:00:${String(i).padStart(2, "0")}Z` }),
  );
  const [game] = buildLists(issues).lists.gba.games;
  assert.equal(ANSWERS_MAX, 50);
  assert.equal(game.counts.yes, 51);
  assert.deepEqual([game.answers.length, game.answers[0].line, game.answers.at(-1).line], [50, "Answer 50", "Answer 1"]);
});
