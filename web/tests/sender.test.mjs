// How a finished entry is worded, addressed and handed to GitHub
// (src/features/gamelist/form.ts and github.ts, src/features/sender.ts), and
// that GitHub's form has the same fields. Every entry here is made up, and
// nothing is opened or sent: `window` is a fake. Run with `npm test`.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { afterEach, test } from "node:test";
import { CAPS } from "../src/features/gamelist/entry.ts";
import { ANSWER_WORDS, CONSOLE_WORDS, FIELDS, formTitle, fromWords } from "../src/features/gamelist/form.ts";
import { newEntryUrl } from "../src/features/gamelist/github.ts";
import { sender } from "../src/features/sender.ts";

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

const params = (url) => [...new URL(url).searchParams];
const param = (url, name) => new URL(url).searchParams.get(name);

const yaml = readFileSync(new URL("../../.github/ISSUE_TEMPLATE/game-report.yml", import.meta.url), "utf8");
/** The form's fields; its first part, up to the first `- type:`, is its head, and the `markdown` one has no id. */
const formParts = yaml.split(/^ {2}- type: /m).slice(1);
const formInputs = formParts
  .filter((part) => !part.startsWith("markdown"))
  .map((part) => ({
    type: part.match(/^\w+/)[0],
    id: part.match(/^ {4}id: (.+)$/m)?.[1],
    heading: part.match(/^ {6}label: (.+)$/m)?.[1],
    required: /^ {6}required: true$/m.test(part),
  }));

test("GitHub's form has the table's fields, in its order", () => {
  assert.deepEqual(
    formInputs.map(({ id, heading }) => ({ id, heading })),
    FIELDS.map(({ id, heading }) => ({ id, heading })),
  );
  // GitHub fills in text fields only, and a line that comes last cannot pass for another field.
  assert.deepEqual(formInputs.map(({ type }) => type), ["input", "input", "input", "input", "input", "input", "textarea", "textarea"]);
  assert.equal(formInputs.at(-1).id, "line");
  // A name or a number may be empty, and so may the fingerprint, the report and the line.
  assert.deepEqual(formInputs.filter(({ required }) => required).map(({ id }) => id), ["console", "pipit-version", "answer"]);
});

test("GitHub's form says what a sender must know", () => {
  const [notice] = formParts;
  assert.match(notice, /needs a free GitHub account/);
  assert.match(notice, /This entry and your GitHub name are public/);
  assert.match(notice, /Entries that ask for games, or link to them, are removed/);
});

test("the address holds the form, the title and the entry's fields, and nothing else", () => {
  const url = newEntryUrl(entry());
  assert.ok(url.startsWith("https://github.com/LouisMareau/pipit/issues/new?"));
  assert.deepEqual(params(url), [
    ["template", "game-report.yml"],
    ["title", "Game report: TEST QUEST (H-3C, GBC): Yes"],
    ["console", "Game Boy / Color"],
    ["game-name", "TEST QUEST"],
    ["game-number", "H-3C"],
    ["file-fingerprint", "0123456789ab"],
    ["pipit-version", "0.1.0+20261226075436.49136f3"],
    ["answer", "Yes"],
    ["line", "Fine."],
  ]);
  const ids = formInputs.map(({ id }) => id);
  for (const [name] of params(url).slice(2)) assert.ok(ids.includes(name), name);
});

test("empty fields are left out of the address", () => {
  const names = (more) => params(newEntryUrl(entry(more))).map(([name]) => name);
  assert.deepEqual(names({ name: "", line: "" }), ["template", "title", "console", "game-number", "file-fingerprint", "pipit-version", "answer"]);
  assert.deepEqual(names({ number: "", fingerprint: "", line: undefined }), ["template", "title", "console", "game-name", "pipit-version", "answer"]);
});

test("the title does without an empty name or number", () => {
  assert.equal(formTitle(entry({ name: "", console: "nds", answer: "no" })), "Game report: Untitled (H-3C, NDS): No");
  assert.equal(formTitle(entry({ number: "", console: "gba", answer: "crashed" })), "Game report: TEST QUEST (GBA): Crashed");
});

test("every console and answer can be read back from its wording", () => {
  for (const console of ["gbc", "gba", "nds"]) {
    assert.equal(fromWords(CONSOLE_WORDS, param(newEntryUrl(entry({ console })), "console")), console);
  }
  for (const answer of ["yes", "no", "crashed"]) {
    assert.equal(fromWords(ANSWER_WORDS, param(newEntryUrl(entry({ answer })), "answer")), answer);
  }
  assert.equal(fromWords(ANSWER_WORDS, " YES "), "yes");
  for (const text of ["", "maybe", "toString"]) assert.equal(fromWords(ANSWER_WORDS, text), null);
});

test("special characters survive in every field that can hold them", () => {
  const lines = [
    "a+b & c=d # 100% ? \"q\" 'q' <b> `code` \\ /",
    "%26 %2B &labels=x&title=y",
    "Ça marche, très bien",
    "👩‍👩‍👧 works 🎮",
    "يعمل جيدا",
    "### Console",
    "a@b.example",
  ];
  for (const line of lines) {
    const url = newEntryUrl(entry({ line }));
    assert.equal(param(url, "line"), line);
    assert.equal(params(url).length, 9, line);
  }
  const url = newEntryUrl(entry({ name: "A&B+C=D#E%20?\"'<", number: "&=+#%?<`" }));
  assert.equal(param(url, "game-name"), "A&B+C=D#E%20?\"'<");
  assert.equal(param(url, "game-number"), "&=+#%?<`");
});

test("the longest entry arrives whole, in an address GitHub accepts", () => {
  const longest = entry({
    console: "gbc",
    name: "&".repeat(CAPS.name),
    number: "&".repeat(CAPS.number),
    version: "&".repeat(CAPS.version),
    answer: "crashed",
    line: "🎮".repeat(CAPS.line),
  });
  const url = newEntryUrl(longest);
  assert.equal(param(url, "line"), longest.line);
  assert.equal(param(url, "pipit-version"), longest.version);
  // Measured: GitHub kept 6,000 characters and failed at 7,000. Someone who is
  // signed out goes through its sign-in page, which encodes the address again.
  assert.ok(url.length <= 4000, `${url.length}`);
  const signIn = `https://github.com/login?return_to=${encodeURIComponent(url)}`;
  assert.ok(signIn.length <= 6000, `${signIn.length}`);
});

test("nothing but the entry's own fields reaches the address or the preview", () => {
  const extra = {
    fileName: "secret.gba",
    path: "C:\\Games\\secret.gba",
    title: "secret",
    save: new Uint8Array([1, 2, 3]),
    bios: new Uint8Array([4, 5, 6]),
    labels: "secret",
    account: "secret",
    header: { rev: 1, name: "secret", number: "secret" },
  };
  assert.equal(newEntryUrl(entry(extra)), newEntryUrl(entry()));
  assert.deepEqual(sender.preview(entry(extra)), sender.preview(entry()));
});

test("what is not an entry is refused", async () => {
  // A whole library entry, whose name is the file's, is not one either.
  const library = { id: "1", name: "secret.gba", title: "TEST", gameCode: "TEST", system: "gba", size: 1 };
  for (const bad of [null, {}, library, entry({ name: "", number: "" }), entry({ version: "" })]) {
    assert.throws(() => newEntryUrl(bad));
    assert.throws(() => sender.preview(bad));
    await assert.rejects(sender.send(bad));
  }
});

/** Puts a fake `window` in place whose `open` records its calls and returns `page`. */
function fakeWindow(page) {
  const calls = [];
  globalThis.window = {
    open: (...args) => {
      calls.push(args);
      return page;
    },
  };
  return calls;
}

afterEach(() => {
  delete globalThis.window;
});

test("the preview shows what the address carries, and opens nothing", () => {
  const calls = fakeWindow({});
  // A line as typed, not cleaned yet.
  const typed = entry({ line: "  two\nlines \u202e", number: "" });
  const { title, fields } = sender.preview(typed);
  const url = newEntryUrl(typed);
  assert.equal(title, param(url, "title"));
  assert.deepEqual(
    fields,
    FIELDS.map(({ id, heading }) => ({ heading, value: param(url, id) ?? "" })),
  );
  assert.equal(calls.length, 0);
});

test("send opens the page once, before anything is awaited", async () => {
  const page = { opener: "Pipit" };
  const calls = fakeWindow(page);
  const delivery = sender.send(entry());
  const link = newEntryUrl(entry());
  assert.deepEqual(calls, [[link, "_blank"]]);
  assert.equal(page.opener, null);
  assert.deepEqual(await delivery, { ok: true, state: "opened", link });
  assert.equal(calls.length, 1);
});

test("a page the browser blocked is reported, with its link", async () => {
  fakeWindow(null);
  assert.deepEqual(await sender.send(entry()), { ok: false, reason: "blocked", link: newEntryUrl(entry()) });
});

/** As `fakeWindow`, inside the desktop app: `answer` is what its shell does with a command. */
function fakeShell(answer) {
  const pages = fakeWindow({});
  const commands = [];
  globalThis.window.__TAURI_INTERNALS__ = {
    invoke: async (command, args) => {
      commands.push([command, args]);
      return answer();
    },
  };
  return { pages, commands };
}

test("in the desktop app the shell opens the page, and the window does not", async () => {
  const { pages, commands } = fakeShell(() => true);
  assert.deepEqual(await sender.send(entry()), { ok: true, state: "opened" });
  assert.deepEqual(commands, [["open_report", { url: newEntryUrl(entry()) }]]);
  assert.equal(pages.length, 0);
});

test("a page the desktop app could not open is reported, with its link", async (t) => {
  t.mock.method(console, "warn", () => {});
  const refusals = [
    { code: "open_failed", message: "no browser" },
    { code: "bad_address", message: "not GitHub" },
    // An older shell, without the command.
    "Command open_report not found",
  ];
  for (const refusal of refusals) {
    const { pages } = fakeShell(() => Promise.reject(refusal));
    assert.deepEqual(await sender.send(entry()), { ok: false, reason: "failed", link: newEntryUrl(entry()) });
    assert.equal(pages.length, 0);
  }
});

// The desktop shell's tests (desktop/src-tauri/src/report.rs) read the same
// file: it must accept these addresses, and knows its fields from them.
test("the addresses the desktop shell is tested with are the ones built here", () => {
  const addresses = JSON.parse(readFileSync(new URL("fixtures/entry-addresses.json", import.meta.url), "utf8"));
  for (const { entry: made, address } of addresses) assert.equal(newEntryUrl(made), address);
  const fullest = addresses.map(({ address }) => address).sort((a, b) => b.length - a.length)[0];
  assert.deepEqual(params(fullest).map(([name]) => name), ["template", "title", ...FIELDS.map(({ id }) => id)]);
});

test("the notice says that an account is needed and what is public", () => {
  assert.match(sender.notice, /free GitHub account/);
  assert.match(sender.notice, /entry and your GitHub name are public/);
});
