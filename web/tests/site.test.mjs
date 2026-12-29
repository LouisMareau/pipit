// How the app and the game lists become one site (scripts/kept-build.mjs and
// site-list.mjs, src/features/gamelist/address.ts), on made-up folders and
// against a fake GitHub. Run with `npm test`.

import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { LIST_PATH, listAddress, pageAddress, pagePath } from "../src/features/gamelist/address.ts";
import { pageUrl, runOnGithub, runScript } from "./fake-github.mjs";

const SAMPLE = "tests/fixtures/issues.json";
const LISTS = ["gba.json", "gbc.json", "nds.json"];

const scratch = mkdtempSync(join(tmpdir(), "pipit-site-"));
after(() => rmSync(scratch, { recursive: true, force: true }));
let made = 0;

/** A folder holding `files` (path to text). */
function folderOf(files) {
  const folder = join(scratch, String(++made));
  mkdirSync(folder);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(join(folder, path, ".."), { recursive: true });
    writeFileSync(join(folder, path), text);
  }
  return folder;
}

/** Every file under `folder` with its text. */
function filesIn(folder) {
  const files = readdirSync(folder, { recursive: true, withFileTypes: true }).filter((file) => file.isFile());
  return Object.fromEntries(
    files.map((file) => {
      const path = join(file.parentPath, file.name);
      return [path.slice(folder.length + 1).replaceAll("\\", "/"), readFileSync(path, "utf8")];
    }),
  );
}

const app = (version) => ({ "index.html": `app ${version}`, "sw.js": `worker ${version}`, "assets/pipit.wasm": `core ${version}` });

test("a site is the app as it was built, with the three lists", async () => {
  // A new app and a new entry go through this alike; neither build holds a list.
  for (const version of ["1", "2"]) {
    const site = folderOf(app(version));
    const { status, output } = await runScript("site-list.mjs", [SAMPLE, site]);
    assert.equal(status, 0, output);
    const files = filesIn(site);
    for (const list of LISTS) {
      assert.equal(JSON.parse(files[`list/${list}`]).schema, 1);
      delete files[`list/${list}`];
    }
    assert.deepEqual(files, app(version));
  }
});

test("lists that came with the build are replaced as a whole", async () => {
  const site = folderOf({ ...app("1"), "list/gba.json": "older", "list/gone.json": "older" });
  assert.equal((await runScript("site-list.mjs", [SAMPLE, site])).status, 0);
  assert.deepEqual(readdirSync(join(site, "list")).sort(), LISTS);
  assert.equal(JSON.parse(readFileSync(join(site, "list/gba.json"), "utf8")).console, "gba");
});

test("before the first entry, the app gets three empty lists", async () => {
  const site = folderOf(app("1"));
  const { status, output } = await runOnGithub("site-list.mjs", ["--github", site], () => ({ body: [] }));
  assert.equal(status, 0, output);
  for (const list of LISTS) assert.deepEqual(JSON.parse(readFileSync(join(site, "list", list), "utf8")).games, []);
});

test("without a built app, or when GitHub cannot be read, it fails and changes nothing", async () => {
  const noApp = { "sw.js": "worker", "list/gba.json": "older" };
  const older = { ...app("1"), "list/gba.json": "older" };
  const broken = (page, origin) => (page === 1 ? { next: pageUrl(origin, 2) } : { status: 500 });
  for (const [files, run] of [
    [noApp, (site) => runScript("site-list.mjs", [SAMPLE, site])],
    [{}, (site) => runScript("site-list.mjs", [SAMPLE, site])],
    [older, (site) => runOnGithub("site-list.mjs", ["--github", site], broken)],
    [older, (site) => runScript("site-list.mjs", [SAMPLE, site, "more"])],
  ]) {
    const site = folderOf(files);
    assert.equal((await run(site)).status, 1);
    assert.deepEqual(filesIn(site), files);
  }
});

test("a list's address follows where the app is served from, and the service worker leaves it alone", () => {
  assert.equal(listAddress("/", "gba"), "/list/gba.json");
  assert.equal(listAddress("/pipit/", "nds"), "/pipit/list/nds.json");
  for (const base of ["/", "/pipit/", "/list/"]) {
    for (const console of ["gbc", "gba", "nds"]) {
      assert.match(listAddress(base, console), LIST_PATH);
      assert.match(`${listAddress(base, console)}?again`, LIST_PATH);
    }
    // Every other address still opens the app, offline too.
    for (const path of ["", "index.html", "?link=local"]) assert.doesNotMatch(base + path, LIST_PATH);
  }
});

/** An artifact as GitHub's API gives it, from a run of our own `main`. */
const artifact = (run, day, { run: more = {}, ...rest } = {}) => ({
  id: run + 5000,
  name: "pipit-app",
  expired: false,
  created_at: `2026-12-${day}T10:00:00Z`,
  workflow_run: { id: run, repository_id: 1, head_repository_id: 1, head_branch: "main", ...more },
  ...rest,
});

/** What kept-build.mjs hands to the next step when GitHub lists `pages`. */
async function keptBuild(pages, ...args) {
  const output = join(scratch, `output-${++made}`);
  writeFileSync(output, "");
  const answer = (page, origin) => ({
    body: { total_count: pages.flat().length, artifacts: pages[page - 1] },
    next: page < pages.length ? pageUrl(origin, page + 1) : undefined,
  });
  const result = await runOnGithub("kept-build.mjs", args, answer, { GITHUB_OUTPUT: output });
  return { ...result, handed: readFileSync(output, "utf8") };
}

test("the newest kept build is found, on whatever page and in whatever order", async () => {
  const pages = [[artifact(11, "20"), artifact(13, "26")], [artifact(14, "28"), artifact(12, "22")]];
  for (const order of [pages, pages.toReversed()]) {
    const { status, output, handed, requests } = await keptBuild(order, "--required");
    assert.equal(status, 0, output);
    assert.equal(handed, "run_id=14\n");
    assert.equal(requests.length, 2);
    assert.equal(requests[0].url.pathname, "/repos/made-up/repo/actions/artifacts");
    assert.equal(requests[0].url.searchParams.get("name"), "pipit-app");
  }
});

test("a build that expired, or that is not from our own main, is never taken", async () => {
  const refused = [
    artifact(21, "29", { expired: true }),
    artifact(22, "29", { name: "ps1-tests" }),
    artifact(23, "29", { created_at: "soon" }),
    artifact(24, "29", { workflow_run: null }),
    artifact(25, "29", { run: { head_branch: "try" } }),
    // A pull request from a fork's own `main`.
    artifact(26, "29", { run: { head_repository_id: 2 } }),
    artifact(27, "29", { run: { repository_id: undefined, head_repository_id: undefined } }),
    artifact("28\nrun_id=1", "29"),
    null,
  ];
  assert.equal((await keptBuild([[...refused, artifact(11, "20")]])).handed, "run_id=11\n");
  // None left: an entry then builds the app, and a publish must fail.
  for (const list of [[], refused]) {
    const none = await keptBuild([list]);
    assert.deepEqual([none.status, none.handed], [0, "run_id=\n"], none.output);
    const required = await keptBuild([list], "--required");
    assert.deepEqual([required.status, required.handed], [1, ""]);
  }
});

test("when the builds cannot be read, it fails instead of saying there is none", async () => {
  const output = join(scratch, "unread");
  writeFileSync(output, "");
  for (const answer of [{ status: 403 }, { body: [] }, { body: { artifacts: "none" } }, { body: "{" }]) {
    const { status } = await runOnGithub("kept-build.mjs", [], () => answer, { GITHUB_OUTPUT: output });
    assert.equal(status, 1, JSON.stringify(answer));
  }
  assert.equal((await runOnGithub("kept-build.mjs", ["--needed"], () => ({}), { GITHUB_OUTPUT: output })).status, 1);
  assert.equal(readFileSync(output, "utf8"), "");
});

test("the list page's address is told apart from the app's and the lists', wherever it is served from", () => {
  for (const base of ["/", "/pipit/", "/a.b+c/"]) {
    const path = pagePath(base);
    assert.equal(pageAddress(base, "nds"), `${base}games/#nds`);
    for (const own of ["games", "games/", "games/index.html", "games?x", "games/?x"]) assert.match(base + own, path);
    for (const other of ["", "index.html", "?link=games", "gamesx", "games/other", "list/gba.json", "x/games/"]) {
      assert.doesNotMatch(base + other, path);
    }
  }
  assert.doesNotMatch("/aXb+c/games/", pagePath("/a.b+c/"));
});
