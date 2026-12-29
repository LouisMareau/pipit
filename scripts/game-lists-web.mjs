#!/usr/bin/env node
// Browser check of the public game list page, on made-up lists: every console,
// search, a repaired game, text meant to do harm, the lists that are empty or
// cannot be had, phone widths, the link from the library and back, and what
// opens without a connection. It builds the site itself, under /pipit/ as on GitHub Pages, into
// build/game-lists, and serves it so that it can change or withhold the lists.
// Muted headless Chrome over the DevTools protocol.
//
//   node scripts/game-lists-web.mjs
//
// Needs build/wasm (npm run wasm in web/) and Node 22.18 or later. Screenshots
// go to build/game-lists.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import "../web/tests/resolve-ts.mjs";
import { launch, sleep } from "./lib/cdp.mjs";

// After the line above, which lets Node read the app's TypeScript.
const { CONSOLES } = await import("../web/src/features/gamelist/entry.ts");
const { CONSOLE_WORDS } = await import("../web/src/features/gamelist/form.ts");
const { buildLists } = await import("../web/src/features/gamelist/list.ts");
const { LIGHTS } = await import("../web/src/features/gamelist/rules.ts");

const BASE = "/pipit/";
const repo = resolve(fileURLToPath(new URL("..", import.meta.url)));
const out = join(repo, "build", "game-lists");
const site = join(out, "web");
rmSync(out, { recursive: true, force: true });
execFileSync(process.execPath, ["node_modules/vite/bin/vite.js", "build", "--outDir", site, "--logLevel", "warn"], {
  cwd: join(repo, "web"),
  env: { ...process.env, PIPIT_BASE: BASE },
  stdio: "inherit",
});

// The site, as GitHub Pages serves it -----------------------------------------

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".webmanifest": "application/manifest+json", ".svg": "image/svg+xml", ".png": "image/png" };
/** What each console's list address answers: `body`, and `status`, `type` and `delay` when not the usual. */
let lists = {};
let requested = [];

function serve(request, response) {
  const { pathname } = new URL(request.url, "http://x");
  requested.push(pathname);
  const list = /^\/pipit\/list\/(\w+)\.json$/.exec(pathname);
  if (list) {
    const { body, status = 200, type = "application/json", delay = 0 } = lists[list[1]] ?? { body: "Not found", status: 404, type: "text/html" };
    // GitHub Pages lets browsers keep any file for ten minutes.
    setTimeout(() => response.writeHead(status, { "content-type": type, "cache-control": "max-age=600" }).end(body), delay);
    return;
  }
  let file = join(site, pathname.slice(BASE.length));
  if (!pathname.startsWith(BASE) || !existsSync(file)) return void response.writeHead(404).end("Not found");
  if (statSync(file).isDirectory()) {
    if (!pathname.endsWith("/")) return void response.writeHead(301, { location: `${pathname}/` }).end();
    file = join(file, "index.html");
  }
  response.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" }).end(readFileSync(file));
}

let server;
const start = (port) =>
  new Promise((done, fail) => {
    server = createServer(serve).on("error", fail).listen(port, "127.0.0.1", () => done(server.address().port));
  });
const stop = () =>
  new Promise((done) => {
    server.close(done);
    server.closeAllConnections();
  });
const port = await start(0);
const root = `http://127.0.0.1:${port}${BASE}`;

const asFile = (console, games) => ({ body: JSON.stringify({ schema: 1, console, games }) });
const answer = (more = {}) => ({ answer: "yes", at: "2026-12-28T10:00:00Z", version: "0.1.0", line: "Fine.", ...more });
const game = (more = {}) => ({ name: "MADEUP", number: "ZZTE", fingerprint: "20a1c5e80b97", light: "works", counts: { yes: 2, no: 0, crashed: 0 }, answers: [answer()], ...more });
const sample = buildLists(JSON.parse(readFileSync(join(repo, "web/tests/fixtures/issues.json"), "utf8"))).lists;
const useSample = () => {
  lists = Object.fromEntries(CONSOLES.map((console) => [console, { body: JSON.stringify(sample[console]) }]));
};

// The browser ------------------------------------------------------------------

const browser = await launch("about:blank", { mute: true });
const { send, evaluate, logs } = browser;
const dialogs = [];
browser.onEvent(({ method, params }) => {
  if (method !== "Page.javascriptDialogOpening") return;
  dialogs.push(params.message);
  void send("Page.handleJavaScriptDialog", { accept: true });
});

let failures = 0;
let part = "";
const check = (label, ok, detail) => {
  console.log(`${ok ? "PASS" : "FAIL"} [${part}] ${label}${ok || detail === undefined ? "" : `: ${JSON.stringify(detail)}`}`);
  if (!ok) failures++;
};
const waitFor = async (expression, label) => {
  for (let i = 0; i < 100; i++) {
    // Between two pages there may be nothing to evaluate in.
    if (await evaluate(expression).catch(() => false)) return true;
    await sleep(50);
  }
  check(label, false, await evaluate("location.href + ' ' + document.title").catch(String));
  return false;
};
const LIST_PAGE = "!!document.querySelector('#consoles [aria-current]')";
const LOADED = `${LIST_PAGE} && !document.getElementById('status').textContent.startsWith('Loading')`;
const APP = "!!document.querySelector('.library')";
/** Opens an address of the site afresh, even when only its hash differs from the last. */
const open = async (path, ready = LOADED) => {
  await send("Page.navigate", { url: "about:blank" });
  await waitFor("location.href === 'about:blank'", "leaves the last page");
  await send("Page.navigate", { url: root + path });
  return waitFor(ready, `opens ${path || "the app"}`);
};
const width = (pixels) => send("Emulation.setDeviceMetricsOverride", { width: pixels, height: 740, deviceScaleFactor: 2, mobile: true });
const picture = async (name) => writeFileSync(join(out, `${name}.png`), await browser.screenshot());
const type = (text) =>
  evaluate(`(() => { const field = document.getElementById("search"); field.value = ${JSON.stringify(text)}; field.dispatchEvent(new Event("input")); })()`);
const openRows = async () => {
  await evaluate("document.querySelectorAll('#games summary').forEach((summary) => summary.click())");
  await waitFor("[...document.querySelectorAll('#games details')].every((row) => row.querySelector('.answers'))", "rows open");
};
const see = () =>
  evaluate(`({
    path: location.pathname + location.hash,
    tab: document.querySelector("#consoles [aria-current]").textContent,
    status: document.getElementById("status").textContent,
    retry: !document.getElementById("retry").hidden,
    skipped: document.getElementById("skipped").hidden ? "" : document.getElementById("skipped").textContent,
    names: [...document.querySelectorAll("#games .name")].map((name) => name.textContent),
    lights: [...document.querySelectorAll("#games .light")].map((light) => [light.textContent, light.querySelector(".dot").style.backgroundColor]),
  })`);
const rgb = (hex) => `rgb(${[1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)).join(", ")})`;
const NOT_LOADED = /could not be loaded/;
const NOT_READ = /could not be read/;

// The checks -------------------------------------------------------------------

part = "lists";
useSample();
await width(360);
for (const console of CONSOLES) {
  await open(`games/#${console}`);
  const { tab, status, names, lights } = await see();
  const games = sample[console].games;
  check(`${console}: its tab, games and lights`,
    tab === CONSOLE_WORDS[console] &&
      status === (games.length === 1 ? "1 game" : `${games.length} games`) &&
      JSON.stringify(names) === JSON.stringify(games.map(({ name }) => name)) &&
      JSON.stringify(lights) === JSON.stringify(games.map(({ light }) => [LIGHTS[light].name, rgb(LIGHTS[light].colour)])),
    { tab, status, names, lights });
  await openRows();
  const lines = await evaluate("[...document.querySelectorAll('#games .line')].map((line) => line.textContent)");
  const sent = games.flatMap(({ answers }) => answers.map(({ line }) => line)).filter(Boolean);
  check(`${console}: every line, as it was written`, JSON.stringify(lines) === JSON.stringify(sent), lines);
  await picture(console);
}
for (const path of ["games/", "games/#ps1"]) {
  await open(path);
  check(`${path} opens the first console`, (await see()).tab === CONSOLE_WORDS.gba);
}
const heavy = requested.filter((path) => /\.wasm$|worker|\/sw\.js|workbox/.test(path));
check("loads no emulator and no service worker", heavy.length === 0, heavy);
check("installs no service worker", (await evaluate("navigator.serviceWorker.getRegistrations().then((all) => all.length)")) === 0);

part = "search";
lists.gba = asFile("gba", [game({ name: "Paper Boats", number: "ZZAA" }), game({ name: "RACER", number: "ZZBB" })]);
await open("games/#gba");
for (const [text, names, status] of [
  ["paper", ["Paper Boats"], "1 of 2 games"],
  ["zzbb", ["RACER"], "1 of 2 games"],
  ["", ["Paper Boats", "RACER"], "2 games"],
  ["nothing", [], `No game matches your search in ${CONSOLE_WORDS.gba}.`],
]) {
  await type(text);
  const seen = await see();
  check(`"${text}"`, JSON.stringify(seen.names) === JSON.stringify(names) && seen.status === status, seen);
}
await evaluate("document.querySelector('#consoles [href=\"#nds\"]').click()");
await waitFor(`${LOADED} && location.hash === "#nds"`, "changes tab");
check("the words stay when the tab changes", (await evaluate("document.getElementById('search').value")) === "nothing");

part = "repaired";
const REPAIR = "0.1.0+20261227000000.abcdef0";
const OLDER = "0.1.0+20261226000000.1234567";
const none = { yes: 0, no: 0, crashed: 0 };
lists.gba = asFile("gba", [
  game({ name: "A", light: "retest", counts: none, repair: { version: REPAIR, before: 60 }, answers: [answer({ version: OLDER, answer: "crashed" }), answer({ version: `${REPAIR}-dirty` }), answer({ version: null })] }),
  game({ name: "B", light: "second", counts: { ...none, yes: 1 }, repair: { version: REPAIR, before: 1 }, answers: [answer({ version: REPAIR }), answer({ version: OLDER, at: "2026-12-27T10:00:00Z" })] }),
  game({ name: "C" }),
]);
await open("games/#gba");
await openRows();
const repaired = await see();
check("the light asks to test again", JSON.stringify(repaired.lights[0]) === JSON.stringify([LIGHTS.retest.name, rgb(LIGHTS.retest.colour)]), repaired.lights);
const rowTexts = await evaluate(`[...document.querySelectorAll("#games > li")].map((row) => ({
  notes: [...row.querySelectorAll("details > p")].map((note) => note.textContent),
  marks: [...row.querySelectorAll(".about")].map((about) => about.textContent.includes("before the repair")),
}))`);
const FILE_NOTE = `File ${game().fingerprint}`;
const wanted = [
  { notes: [`Repaired in ${REPAIR}. 60 answers from before do not count.`, "Newest 3 of 60 answers", FILE_NOTE], marks: [true, true, true] },
  { notes: [`Repaired in ${REPAIR}. 1 answer from before does not count.`, FILE_NOTE], marks: [false, true] },
  // Two counted, one listed (see `game`).
  { notes: ["Newest 1 of 2 answers", FILE_NOTE], marks: [false] },
];
check("an opened row says since when, and which answers are from before", JSON.stringify(rowTexts) === JSON.stringify(wanted), rowTexts);
await picture("repaired");

part = "hostile text";
const HOSTILE = [
  '<img src="x" onerror="window.harmed=1;alert(1)">',
  "<script>window.harmed=1;alert(1)</script>",
  '"><svg onload=alert(1)><a href="https://example.com">x</a>',
  "</span></li><style>body{display:none}</style>",
  "javascript:alert(1)",
  "https://example.com/rom.zip",
  "&lt;b&gt; ${{ github.token }}",
  "\u202egnp.\u05e9\u05dc\u05d5\u05dd",
  "W".repeat(3000),
];
const hostile = (text) => game({ name: text, number: text, fingerprint: text, repair: { version: text, before: 1 }, answers: [answer({ version: text, line: text })] });
// Twice each, with another fingerprint, so that closed rows show theirs too.
lists.gba = asFile("gba", HOSTILE.flatMap((text) => [hostile(text), { ...hostile(text), fingerprint: `${text}2` }]));
logs.length = 0;
for (const pixels of [360, 320]) {
  await width(pixels);
  await open("games/#gba");
  await openRows();
  const [content, view] = await evaluate("[document.documentElement.scrollWidth, innerWidth]");
  check(`${pixels} px wide: no sideways scroll`, content <= view && view === pixels, { content, view });
}
await picture("hostile-320");
const shown = await evaluate(`[...document.querySelectorAll("#games > li")].map((row) =>
  [".name", ".number", ".about .sent", ".line"].map((part) => row.querySelector(part).textContent).concat(row.querySelector("details > p:last-child").textContent))`);
const missing = HOSTILE.filter((text) => ![text, `${text}2`].every((print) =>
  shown.some((row) => row.slice(0, 4).every((part) => part === text) && row[4] === `File ${print}`)));
check("every field reads exactly as sent", shown.length === HOSTILE.length * 2 && missing.length === 0, missing.map((text) => text.slice(0, 60)));
const made = await evaluate(`(() => {
  const all = [...document.querySelectorAll("#games *")];
  return {
    tags: [...new Set(all.map((element) => element.localName))].sort(),
    attributes: [...new Set(all.flatMap((element) => [...element.attributes].map(({ name, value }) => name + "=" + value)))].sort(),
    harmed: window.harmed ?? null,
  };
})()`);
const TAGS = ["details", "div", "li", "p", "span", "strong", "summary", "ul"];
check("only the page's own elements are there", made.tags.every((tag) => TAGS.includes(tag)), made.tags);
const known = /^(?:class=[a-z ]+|dir=auto|open=|style=background-color: rgb\([\d, ]+\);)$/;
check("no attribute holds any of it", made.attributes.every((attribute) => known.test(attribute)), made.attributes.filter((a) => !known.test(a)));
check("nothing ran", made.harmed === null && dialogs.length === 0 && logs.length === 0, { dialogs, logs });
await width(360);

part = "states";
for (const [what, list, status, retry] of [
  ["empty list", asFile("gba", []), /^No answers yet for Game Boy Advance\./, false],
  ["no list (404)", undefined, NOT_LOADED, true],
  ["broken JSON", { body: '{"schema":1,"console":"gba","games":[' }, NOT_READ, true],
  ["the app instead of a list", { body: "<!doctype html><title>Pipit</title>", type: "text/html" }, NOT_READ, true],
  ["another console's list", asFile("nds", [game()]), NOT_READ, true],
]) {
  lists.gba = list;
  await open("games/#gba");
  const seen = await see();
  check(what, status.test(seen.status) && seen.retry === retry && seen.names.length === 0, seen);
}
lists.gba = asFile("gba", [game(), game({ light: "toString" }), null]);
await evaluate("document.getElementById('retry').click()");
await waitFor(`${LOADED} && document.querySelectorAll("#games > li").length === 1`, "tries again");
const partial = await see();
check("Try again shows the list, and counts broken entries", !partial.retry && partial.skipped === "2 entries could not be shown.", partial);
lists.gba = { ...asFile("gba", [game({ name: "SLOW" })]), delay: 600 };
await open("games/#gba", LIST_PAGE);
check("loading", (await see()).status === "Loading the list…");
await evaluate("location.hash = '#nds'");
await sleep(900);
const late = await see();
check("a late list does not replace the tab now open", late.tab === CONSOLE_WORDS.nds && !late.names.includes("SLOW"), late);

part = "links";
useSample();
await open("", APP);
const linkOf = async (tab) => {
  await evaluate(`document.querySelector('.tab[data-tab="${tab}"]').click()`);
  return evaluate("document.querySelector('.games-link').getAttribute('href')");
};
for (const [tab, console] of [["gba", "gba"], ["gbc", "gbc"], ["nds", "nds"], ["ps1", "gba"], ["other", "gba"]]) {
  const href = await linkOf(tab);
  check(`the ${tab} tab links to the ${console} list`, href === `${BASE}games/#${console}`, href);
}
check("the library still fits a phone", await evaluate("document.querySelector('.library').scrollWidth <= innerWidth"));
await linkOf("gbc");
await picture("library");
await evaluate("document.querySelector('.games-link').click()");
await waitFor(LOADED, "the link opens the lists");
check("the link opens that console's list", (await see()).tab === CONSOLE_WORDS.gbc);
await evaluate("document.querySelector('.back').click()");
check("Open Pipit goes back to the app", await waitFor(`${APP} && location.pathname === "${BASE}"`, "goes back"));

part = "offline";
await waitFor("navigator.serviceWorker.controller !== null", "the service worker takes over");
// Seen once with a connection, so that an old copy exists to be shown by mistake.
await open("games/#gba");
check("with a connection, the list shows", (await see()).names.length === sample.gba.games.length);
await stop();
await open("", APP);
check("the app opens", await evaluate(APP));
const wasm = requested.find((path) => path.endsWith(".wasm")) ?? (await evaluate(`caches.keys()
  .then((names) => Promise.all(names.map((name) => caches.open(name).then((cache) => cache.keys()))))
  .then((stored) => stored.flat().map(({ url }) => new URL(url).pathname).find((path) => path.endsWith(".wasm")))`));
check("the emulator is there", await evaluate(`fetch(${JSON.stringify(wasm ?? "none.wasm")}).then(({ ok }) => ok, () => false)`), wasm);
for (const [path, end, console] of [["games", "games/", "gba"], ["games/", "games/", "gba"], ["games/#nds", "games/#nds", "nds"], ["games#nds", "games/#nds", "nds"]]) {
  if (!(await open(path))) continue;
  const seen = await see();
  check(`${path} opens the list page, which says it cannot load the list`,
    seen.path === BASE + end && seen.tab === CONSOLE_WORDS[console] && NOT_LOADED.test(seen.status) && seen.names.length === 0, seen);
}
const kept = await evaluate(`caches.keys()
  .then((names) => Promise.all(names.map((name) => caches.open(name).then((cache) => cache.keys()))))
  .then((stored) => stored.flat().map(({ url }) => url).filter((url) => url.includes("/list/")))`);
check("no list is stored", kept.length === 0, kept);
await start(port);
lists.gba = asFile("gba", [game({ name: "NEWER" })]);
await open("games/#gba");
check("with the connection back, the new list shows", JSON.stringify((await see()).names) === '["NEWER"]', await see());

part = "desktop app";
const { identifier } = await send("Page.addScriptToEvaluateOnNewDocument", {
  source: "window.__TAURI_INTERNALS__ = { invoke: () => Promise.reject(new Error('no shell')), transformCallback: () => 0 };",
});
await open("", APP);
check("the library has no link", (await evaluate("document.querySelector('.games-link')")) === null);
await send("Page.removeScriptToEvaluateOnNewDocument", { identifier });

console.log("Safari was not tested: this check drives Chrome or Edge only.");
console.log(failures ? `${failures} check(s) failed` : "all checks passed");
process.exit(failures ? 1 : 0);
