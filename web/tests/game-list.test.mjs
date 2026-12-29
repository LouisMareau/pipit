// The command that writes the published lists (scripts/game-list.mjs), run on
// the made-up sample and against a fake GitHub on this computer. It never
// calls the real one. Run with `npm test`.

import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { formFields } from "../src/features/gamelist/form.ts";
import { pageUrl, runOnGithub, runScript, TOKEN } from "./fake-github.mjs";

const SAMPLE = "tests/fixtures/issues.json";
const FILES = ["gba.json", "gbc.json", "nds.json"];
const EMPTY = Object.fromEntries(FILES.map((file) => [file, { schema: 1, console: file.slice(0, 3), games: [] }]));

const scratch = mkdtempSync(join(tmpdir(), "pipit-list-"));
after(() => rmSync(scratch, { recursive: true, force: true }));
let folders = 0;
/** A folder that does not exist yet, inside one that does not either. */
const newFolder = () => join(scratch, String(++folders), "list");

/** A made-up repairs.txt. */
function recordOf(text) {
  const path = join(scratch, `repairs-${++folders}.txt`);
  writeFileSync(path, text);
  return path;
}

const run = (args, env) => runScript("game-list.mjs", args, env);
const runGithub = (answer, folder) => runOnGithub("game-list.mjs", ["--github", folder], answer);

function written(folder) {
  assert.deepEqual(readdirSync(folder).sort(), FILES);
  return Object.fromEntries(FILES.map((file) => [file, JSON.parse(readFileSync(join(folder, file), "utf8"))]));
}

/** A made-up issue holding an entry with this line. */
function issue(number, line = "Fine.", more = {}) {
  const entry = {
    schema: 1,
    console: "gba",
    name: "MADEUP RACER",
    number: "ZZTE",
    fingerprint: "20a1c5e80b97",
    version: "0.1.0+20261226075436.49136f3",
    answer: "yes",
    line,
  };
  const body = formFields(entry).map(({ heading, value }) => `### ${heading}\n\n${value || "_No response_"}`).join("\n\n");
  return { number, created_at: "2026-12-28T10:00:00Z", user: { id: 1000 + number, login: "made-up" }, labels: [], body, ...more };
}

test("the sample gives three lists with all four lights, and one issue or more left out for each reason", async () => {
  const folder = newFolder();
  // Not the repository's own record, which grows.
  const { status, output } = await run([SAMPLE, folder, "--repairs", recordOf("# none\n")]);
  assert.equal(status, 0, output);
  const lists = written(folder);
  const lights = Object.values(lists).flatMap(({ games }) => games.map(({ name, number, light }) => `${name} ${number}: ${light}`));
  assert.deepEqual(lights.sort(), ["MADEUP RACER ZZTE: second", "MADEUP RACER ZZTP: mixed", "PAPER BOATS : problems", "TEST QUEST H-3C: works"]);
  assert.deepEqual(output.trimEnd().split("\n"), [
    "Repaired games: 0",
    "Issues read: 13",
    "gbc.json: games 1",
    "gba.json: games 2",
    "nds.json: games 1",
    "Left out, not-entry: 2 (#8, #9)",
    "Left out, removed: 1 (#10)",
    "Left out, no-account: 1 (#11)",
    "Left out, broken: 1 (#12)",
    "Left out, link: 1 (#13)",
  ]);
});

test("the same issues give the same files, and replace older ones", async () => {
  const [one, two] = [newFolder(), newFolder()];
  mkdirSync(two, { recursive: true });
  for (const file of FILES) writeFileSync(join(two, file), "x".repeat(99_999));
  for (const folder of [one, two]) assert.equal((await run([SAMPLE, folder])).status, 0);
  for (const file of FILES) assert.deepEqual(readFileSync(join(two, file)), readFileSync(join(one, file)), file);
});

test("from GitHub: every page is read, with the token and nothing but reading", async () => {
  const folder = newFolder();
  const { status, output, requests } = await runGithub(
    (page, origin) => ({ body: [issue(page)], next: page < 3 ? pageUrl(origin, page + 1) : undefined }),
    folder,
  );
  assert.equal(status, 0, output);
  const [game] = written(folder)["gba.json"].games;
  assert.deepEqual([game.light, game.counts.yes], ["works", 3]);
  assert.equal(requests.length, 3);
  assert.equal(requests[0].url.pathname, "/repos/made-up/repo/issues");
  assert.deepEqual(Object.fromEntries(requests[0].url.searchParams), { state: "all", sort: "created", direction: "asc", per_page: "100" });
  for (const { method, headers } of requests) assert.deepEqual([method, headers.authorization], ["GET", `Bearer ${TOKEN}`]);
});

test("no issues, or issues switched off: three empty lists", async () => {
  for (const answer of [{ body: [] }, { status: 410, body: { message: "Issues are disabled" } }]) {
    const folder = newFolder();
    const { status, output } = await runGithub(() => answer, folder);
    assert.equal(status, 0, output);
    assert.deepEqual(written(folder), EMPTY);
  }
});

test("when page two cannot be read, it fails and the lists that were there stay", async () => {
  const text = "STRANGERS-TEXT";
  const bad = [
    { status: 500 },
    { status: 403, body: { message: text } },
    { status: 429 },
    { status: 404 },
    { status: 410 },
    { status: 301, location: "/elsewhere" },
    { body: { message: text } },
    { body: `[{"body":"${text}` },
    { body: "" },
  ];
  for (const second of bad) {
    const folder = newFolder();
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, "gba.json"), "older");
    const { status, output, requests } = await runGithub(
      (page, origin) => (page === 1 ? { body: [issue(1)], next: pageUrl(origin, 2) } : second),
      folder,
    );
    const what = JSON.stringify(second);
    assert.equal(status, 1, what);
    assert.equal(requests.length, 2, what);
    assert.match(output, /page 2/i, what);
    assert.ok(!output.includes(text), what);
    assert.deepEqual(readdirSync(folder), ["gba.json"], what);
    assert.equal(readFileSync(join(folder, "gba.json"), "utf8"), "older", what);
  }
});

test("a failure on the first page, or no server at all, creates nothing", async () => {
  const folder = newFolder();
  assert.equal((await runGithub(() => ({ status: 403 }), folder)).status, 1);
  // Port 1 on this computer: nothing listens there.
  const { status, output } = await run(["--github", folder], { GITHUB_REPOSITORY: "a/b", GITHUB_TOKEN: TOKEN, GITHUB_API_URL: "http://127.0.0.1:1" });
  assert.equal(status, 1);
  assert.match(output, /Cannot read page 1/);
  assert.ok(!existsSync(folder));
});

test("a next page on another server is not asked for, nor one already read", async () => {
  const strangers = [];
  const other = createServer((request, response) => {
    strangers.push(request.url);
    response.end("[]");
  });
  await new Promise((resolve) => other.listen(0, "127.0.0.1", resolve));
  try {
    const folder = newFolder();
    const elsewhere = pageUrl(`http://127.0.0.1:${other.address().port}`, 2);
    const { status, output } = await runGithub(() => ({ body: [issue(1)], next: elsewhere }), folder);
    assert.equal(status, 1);
    assert.match(output, /another server/);
    assert.deepEqual(strangers, []);
    const loop = await runGithub((page, origin) => ({ next: pageUrl(origin, 2) }), folder);
    assert.equal(loop.status, 1);
    assert.equal(loop.requests.length, 2);
    assert.ok(!existsSync(folder));
  } finally {
    other.closeAllConnections();
    await new Promise((resolve) => other.close(resolve));
  }
});

test("hostile text reaches the file as it is, and never the log", async () => {
  const lines = ["<script>alert(1)</script>", "$(whoami) `id` ; rm -rf ~", "${{ github.token }}", "::error::forged", "../../forged.json"];
  const hostile = lines.map((line, i) => issue(i + 1, line, { title: line, user: { id: 2000 + i, login: line } }));
  // Broken ones, whose text must not be quoted either.
  hostile.push(issue(90, "x", { created_at: "::error::forged" }), issue("::error::forged", "x", { user: { id: 3000, login: "made-up" } }), issue(91, "", { body: "::error::forged" }));
  const folder = newFolder();
  const { status, output } = await runGithub(() => ({ body: hostile }), folder);
  assert.equal(status, 0, output);
  const [{ answers }] = written(folder)["gba.json"].games;
  assert.deepEqual(answers.map(({ line }) => line).sort(), [...lines].sort());
  assert.match(output, /^Left out, broken: 2 \(#90, #\?\)$/m);
  assert.match(output, /^Left out, not-entry: 1 \(#91\)$/m);
  for (const text of [...lines, "forged"]) assert.ok(!output.includes(text), text);
});

test("without what it needs, the command says so and writes nothing", async () => {
  const folder = newFolder();
  const github = { GITHUB_REPOSITORY: "a/b", GITHUB_TOKEN: TOKEN, GITHUB_API_URL: "http://127.0.0.1:1" };
  const cases = [
    [[], {}, /Usage/],
    [[SAMPLE], {}, /Usage/],
    [[SAMPLE, folder, "more"], {}, /Usage/],
    [["--gitlab", folder], {}, /Usage/],
    [["tests/fixtures/none.json", folder], {}, /ENOENT/],
    [["index.html", folder], {}, /not a JSON list/],
    [["package.json", folder], {}, /not a JSON list/],
    [["--github", folder], { ...github, GITHUB_REPOSITORY: undefined }, /GITHUB_REPOSITORY/],
    [["--github", folder], { ...github, GITHUB_REPOSITORY: "a/b/../c" }, /GITHUB_REPOSITORY/],
    [["--github", folder], { ...github, GITHUB_TOKEN: undefined }, /GITHUB_TOKEN/],
    [["--github", folder], { ...github, GITHUB_API_URL: "nowhere" }, /GITHUB_API_URL/],
  ];
  for (const [args, env, message] of cases) {
    const { status, output } = await run(args, env);
    assert.equal(status, 1, args.join(" "));
    assert.match(output, message, args.join(" "));
  }
  assert.ok(!existsSync(folder));
});
