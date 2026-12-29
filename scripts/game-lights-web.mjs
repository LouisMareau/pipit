#!/usr/bin/env node
// Browser check of the lights on the library's game cards, on made-up lists and
// small programs of our own: a light on each console, a ROM hack beside its
// original, a repaired game, every request the app makes, offline with a saved list and with
// none, a phone's width, and a stand-in for the desktop app. It builds the site
// itself, under /pipit/ as on GitHub Pages, into build/game-lights, and serves
// it so that it can change or withhold the lists. Muted headless Chrome over
// the DevTools protocol; no game is started.
//
//   node scripts/game-lights-web.mjs
//
// Needs build/wasm (npm run wasm in web/) and Node 22.18 or later. Screenshots
// go to build/game-lights.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import "../web/tests/resolve-ts.mjs";
import { launch, sleep } from "./lib/cdp.mjs";
import { ps1Demo } from "./lib/ps1-demo.mjs";

// After resolve-ts.mjs, which lets Node read the app's TypeScript.
const { PUBLISHED_SITE } = await import("../web/src/features/gamelist/address.ts");
const { CONSOLES } = await import("../web/src/features/gamelist/entry.ts");
const { fileFingerprint } = await import("../web/src/features/gamelist/identity.ts");
const { buildLists } = await import("../web/src/features/gamelist/list.ts");
const { LIGHTS } = await import("../web/src/features/gamelist/rules.ts");
const { libraryEntry, madeUpIssues } = await import("../web/scripts/lib/made-up.mjs");

const BASE = "/pipit/";
const repo = resolve(fileURLToPath(new URL("..", import.meta.url)));
const out = join(repo, "build", "game-lights");
const site = join(out, "web");
const roms = join(out, "roms");
rmSync(out, { recursive: true, force: true });
execFileSync(process.execPath, ["node_modules/vite/bin/vite.js", "build", "--outDir", site, "--logLevel", "warn"], {
  cwd: join(repo, "web"),
  env: { ...process.env, PIPIT_BASE: BASE },
  stdio: "inherit",
});

// The games --------------------------------------------------------------------

execFileSync(process.execPath, [join(repo, "scripts", "make-report-roms.mjs"), roms], { stdio: "ignore" });
/** A copy of a program with other bytes at `at`. */
const variant = (from, to, at, bytes) => {
  const rom = readFileSync(join(roms, from));
  rom.set(bytes, at);
  writeFileSync(join(roms, to), rom);
};
// The same name and number in the header, and one byte of the game changed.
variant("normal.gba", "hack.gba", 0x1ff, [1]);
const MARKUP = "<img src=x>";
variant("normal.gba", "markup.gba", 0xa0, Buffer.from(MARKUP.padEnd(12, "\0")));
writeFileSync(join(roms, "demo.exe"), ps1Demo());

const FILES = {
  gbc: ["normal.gbc", "ask.gbc"],
  gba: ["normal.gba", "hack.gba", "markup.gba", "crash.gba"],
  nds: ["normal.nds", "ask.nds"],
  ps1: ["demo.exe"],
};
/** The light each game gets; the others are not on any list. */
const FIRST = { "normal.gbc": "works", "normal.gba": "works", "hack.gba": "problems", "markup.gba": "mixed", "normal.nds": "second" };
/** Other answers: the original is off the list, and its hack stays on it. */
const SECOND = { "normal.gbc": "problems", "ask.gbc": "second", "hack.gba": "mixed", "normal.nds": "works" };
const entryOf = (file) => libraryEntry(file, readFileSync(join(roms, file)));
const asGames = (lights, version) => Object.entries(lights).map(([file, light]) => ({ entry: entryOf(file), light, version }));
const listsFor = (lights) => buildLists(madeUpIssues(asGames(lights))).lists;
/** What must never leave: each game's name, fingerprint, hash and file name. */
const SECRETS = Object.values(FILES).flat().filter((file) => file !== "demo.exe").flatMap((file) => {
  const { id, header } = entryOf(file);
  return [header.name, fileFingerprint(id), file, ...(header.number.length > 0 ? [header.number] : [])];
}).concat("demo.exe").map((text) => text.toLowerCase());

// The site, as GitHub Pages serves it -------------------------------------------

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".webmanifest": "application/manifest+json", ".svg": "image/svg+xml", ".png": "image/png" };
/** What the list addresses answer: a list per console, or nothing for a 404. */
let lists = {};
let delay = 0;
/** Every request the server got, the service worker's own included. */
const received = [];
/** Those since a check last emptied it. */
let served = [];

function serve(request, response) {
  const { method, url, headers } = request;
  let body = "";
  request.on("data", (part) => (body += part));
  const got = { method, url, headers, get body() { return body; } };
  received.push(got);
  served.push(got);
  const { pathname } = new URL(url, "http://x");
  const list = /^\/pipit\/list\/(\w+)\.json$/.exec(pathname);
  if (list) {
    const answer = lists[list[1]];
    setTimeout(() => {
      if (answer) response.writeHead(200, { "content-type": "application/json", "cache-control": "max-age=600" }).end(JSON.stringify(answer));
      else response.writeHead(404, { "content-type": "text/html" }).end("Not found");
    }, delay);
    return;
  }
  let file = join(site, pathname.slice(BASE.length));
  if (!pathname.startsWith(BASE) || !existsSync(file)) return void response.writeHead(404).end("Not found");
  if (statSync(file).isDirectory()) file = join(file, "index.html");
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

// The browser --------------------------------------------------------------------

const browser = await launch("about:blank", { mute: true });
const { send, evaluate, logs } = browser;
/** Every request the page made, wherever it went. */
const asked = [];
const dialogs = [];
let published = {};
browser.onEvent(({ method, params }) => {
  if (method === "Network.requestWillBeSent") asked.push(params.request);
  if (method === "Page.javascriptDialogOpening") {
    dialogs.push(params.message);
    void send("Page.handleJavaScriptDialog", { accept: true });
  }
  // The published site, for the desktop app: answered here, never asked.
  if (method === "Fetch.requestPaused") {
    const list = published[/\/list\/(\w+)\.json$/.exec(params.request.url)?.[1]];
    void send("Fetch.fulfillRequest", {
      requestId: params.requestId,
      responseCode: list ? 200 : 404,
      responseHeaders: [{ name: "access-control-allow-origin", value: "*" }, { name: "content-type", value: "application/json" }],
      body: Buffer.from(JSON.stringify(list ?? null)).toString("base64"),
    });
  }
});
await send("Network.enable");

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
  check(label, false);
  return false;
};
const CARDS = Object.values(FILES).flat().length;
const open = async (cards) => {
  await send("Page.navigate", { url: "about:blank" });
  await waitFor("location.href === 'about:blank'", "leaves the last page");
  await send("Page.navigate", { url: root });
  // Without games each console says so, which shows that the library is drawn.
  await waitFor(`document.querySelectorAll(".rom-list[data-system] .rom").length === ${cards} && document.querySelectorAll(".rom-list[data-system] > li").length >= 4`, "the library opens");
};
/** Time for the lists to be asked for, answered, kept and painted. */
const settle = () => sleep(600);
const width = (pixels) => send("Emulation.setDeviceMetricsOverride", { width: pixels, height: 900, deviceScaleFactor: 2, mobile: true });
const picture = async (name) => writeFileSync(join(out, `${name}.png`), await browser.screenshot());
const tab = (name) => evaluate(`document.querySelector('.tab[data-tab="${name}"]').click()`);
const rgb = (hex) => `rgb(${[1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)).join(", ")})`;
/** Each card's light, by console and the name of its file: its words and colour, or null. */
const shown = () =>
  evaluate(`Object.fromEntries([...document.querySelectorAll(".rom-list[data-system] .rom")].map((card) => {
    const light = card.querySelectorAll(".rom-main > .rom-light");
    return [card.closest("ul").dataset.system + " " + card.querySelector(".rom-name").textContent,
      light.length === 0 ? null : [...light].flatMap((one) => [one.textContent, one.querySelector(".rom-light-dot").style.backgroundColor])];
  }))`);
/** `lights` as `shown` gives them. */
const expected = (lights) =>
  Object.fromEntries(
    Object.entries(FILES).flatMap(([system, files]) =>
      files.map((file) => [`${system} ${file.replace(/\.\w+$/, "")}`, lights[file] ? [LIGHTS[lights[file]].name, rgb(LIGHTS[lights[file]].colour)] : null]),
    ),
  );
const sorted = (value) => JSON.stringify(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)));
const checkLights = async (label, lights) => {
  const seen = await shown();
  check(label, sorted(seen) === sorted(expected(lights)), seen);
};
/** Nothing told the player, or thrown. The browser itself logs a list it could not get; that is no message of Pipit's. */
const checkQuiet = async (label) => {
  const told = await evaluate("[...document.querySelectorAll('.toast, [role=alert]')].map((one) => one.textContent.trim()).filter(Boolean)");
  const wrong = logs.filter((line) => !/^error: Failed to load resource/.test(line) || !line.includes("/list/"));
  check(label, told.length === 0 && wrong.length === 0 && dialogs.length === 0, { told, wrong, dialogs });
  logs.length = 0;
};
/** The list requests the server got since `served` was emptied, without what differs from one connection to the next. */
const listRequests = () =>
  JSON.stringify(served.filter(({ url }) => url.includes("/list/")).map(({ method, url, headers, body }) => ({ method, url, headers, body })).sort((a, b) => (a.url < b.url ? -1 : 1)));

// The checks -----------------------------------------------------------------------

part = "no list";
await width(360);
await open(0);
await settle();
await checkQuiet("an empty library and no list: no error");
served = [];
await open(0);
await settle();
const whenEmpty = listRequests();
check("an empty library asks for the three lists", JSON.parse(whenEmpty).map(({ url }) => url).join() === [...CONSOLES].sort().map((console) => `${BASE}list/${console}.json`).join(), whenEmpty);
served = [];
const { root: page } = await send("DOM.getDocument");
let added = 0;
for (const [system, files] of Object.entries(FILES)) {
  const { nodeId } = await send("DOM.querySelector", { nodeId: page.nodeId, selector: `[data-panel="${system}"] input[type=file]` });
  await send("DOM.setFileInputFiles", { nodeId, files: files.map((file) => join(roms, file)) });
  added += files.length;
  await waitFor(`document.querySelectorAll(".rom").length === ${added}`, `adds the ${system} games`);
}
await settle();
check("adding games asks for nothing", served.length === 0, served.map(({ url }) => url));
await checkLights("no game has a light", {});
await checkQuiet("no error with games");

part = "offline, never had a list";
await waitFor("navigator.serviceWorker.controller !== null", "the service worker takes over");
await stop();
await open(CARDS);
await settle();
await checkLights("the library opens, without lights", {});
await checkQuiet("no error");
await start(port);

part = "lights";
lists = listsFor(FIRST);
served = [];
await open(CARDS);
await waitFor("document.querySelectorAll('.rom-light').length >= 5", "lights appear");
await settle();
await checkLights("each listed game has its own light and words; the others and PlayStation have none", FIRST);
check("a full library sends the very same requests as an empty one", listRequests() === whenEmpty, { full: listRequests(), whenEmpty });
const { nodes } = await send("Accessibility.getFullAXTree");
const spoken = nodes.filter(({ role }) => role?.value === "button").map(({ name }) => name?.value ?? "");
check("the light is read out with its game", spoken.some((text) => text.startsWith("normal") && text.includes(LIGHTS.works.name)), spoken);
const names = await evaluate("[...document.querySelectorAll('.rom-meta')].map((meta) => meta.textContent)");
check("a name with markup stays text", names.some((text) => text.startsWith(MARKUP)) && (await evaluate("document.querySelectorAll('.rom img').length")) === 0, names);
await checkQuiet("no error");

part = "phone";
for (const pixels of [360, 320]) {
  await width(pixels);
  for (const system of CONSOLES) {
    await tab(system);
    const { content, view, outside } = await evaluate(`({
      content: document.documentElement.scrollWidth,
      view: innerWidth,
      outside: [...document.querySelectorAll('[data-panel="${system}"] .rom')].filter((card) => {
        const edge = card.getBoundingClientRect();
        const main = card.querySelector(".rom-main").getBoundingClientRect();
        const light = card.querySelector(".rom-light")?.getBoundingClientRect();
        const others = [...card.children].filter((one) => !one.matches(".rom-main") && one.getClientRects().length);
        return others.some((one) => one.getBoundingClientRect().right > edge.right + 1) ||
          (light && (light.height === 0 || light.right > main.right || light.bottom > main.bottom));
      }).length,
    })`);
    check(`${pixels} px wide, ${system}: everything fits`, content <= view && view === pixels && outside === 0, { content, view, outside });
    await picture(`${system}-${pixels}`);
  }
}
await width(360);
await tab("gba");

part = "lists arrive late";
lists = listsFor(SECOND);
// A row no game can have, with a light that is markup: left out, and no harm to the others.
lists.gba.games.push({ ...lists.gba.games[0], name: MARKUP, light: "<img src=x>" });
delay = 1500;
await open(CARDS);
await checkLights("the saved lights show at once", FIRST);
await evaluate(`(() => {
  window.card = [...document.querySelectorAll('.rom-list[data-system="gba"] .rom')].find((card) => card.querySelector(".rom-name").textContent === "hack");
  window.toggle = window.card.querySelector(".save-list-toggle");
  window.toggle.focus();
  window.toggle.click();
})()`);
const OPEN = "window.card.isConnected && window.toggle.getAttribute('aria-expanded') === 'true' && document.activeElement === window.toggle";
check("a save list is open before they arrive", (await evaluate(OPEN)) && sorted(await shown()) === sorted(expected(FIRST)));
await waitFor(`window.card.querySelector(".rom-light").textContent === ${JSON.stringify(LIGHTS.mixed.name)}`, "the new lights arrive");
await settle();
await checkLights("the new lights replace the old, and a game taken off the list has none", SECOND);
check("the save list stays open, with the focus", await evaluate(OPEN));
await checkQuiet("no error");
delay = 0;

part = "repaired";
const REPAIRED = "0.1.0+20261227000000.abcdef0";
const repairs = new Map(["normal.gba", "normal.gbc"].map((file) => [fileFingerprint(entryOf(file).id), REPAIRED]));
lists = buildLists(madeUpIssues(asGames(FIRST)), repairs).lists;
await open(CARDS);
await settle();
await checkLights("a repaired game asks to be tested again; its hack and the others keep their lights", { ...FIRST, "normal.gba": "retest", "normal.gbc": "retest" });
await width(320);
await evaluate("[...document.querySelectorAll('[data-panel=gba] .rom')].at(-1).scrollIntoView()");
check("320 px wide: it fits", await evaluate("document.documentElement.scrollWidth <= innerWidth"));
await picture("repaired-320");
await width(360);
lists = buildLists(madeUpIssues([...asGames(FIRST), ...asGames({ "normal.gba": "second" }, REPAIRED)]), repairs).lists;
await open(CARDS);
await settle();
await checkLights("one answer from the repaired Pipit gives the usual light again", { ...FIRST, "normal.gba": "second", "normal.gbc": "retest" });
await checkQuiet("no error");
lists = listsFor(SECOND);
await open(CARDS);
await settle();

part = "offline, with a saved list";
await stop();
await open(CARDS);
await settle();
await checkLights("the last lights show", SECOND);
await checkQuiet("no error");
await start(port);
lists = {};
await open(CARDS);
await settle();
await checkLights("a list that is gone from the site leaves them", SECOND);
await checkQuiet("no error for it");

part = "desktop app";
await send("Fetch.enable", { patterns: [{ urlPattern: `${new URL(PUBLISHED_SITE).origin}/*` }] });
const { identifier } = await send("Page.addScriptToEvaluateOnNewDocument", {
  source: "window.__TAURI_INTERNALS__ = { invoke: () => Promise.reject(new Error('no shell')), transformCallback: () => 0 };",
});
published = listsFor(FIRST);
const before = asked.length;
served = [];
await open(CARDS);
await waitFor(`document.querySelectorAll('.rom-light').length === ${Object.keys(FIRST).length}`, "lights appear");
await checkLights("the lights of the published lists show", FIRST);
const fromSite = asked.slice(before).filter(({ url }) => url.includes("/list/")).map(({ url }) => url).sort();
check("it asks the published site for the three lists, and its own for none",
  fromSite.join() === [...CONSOLES].sort().map((console) => `${PUBLISHED_SITE}list/${console}.json`).join() && listRequests() === "[]", fromSite);
await send("Page.removeScriptToEvaluateOnNewDocument", { identifier });

part = "requests";
const plain = (text) => {
  try {
    return decodeURIComponent(text.replaceAll("+", " ")).toLowerCase();
  } catch {
    return text.toLowerCase();
  }
};
const everything = [...asked, ...received];
const telling = everything.filter((request) => SECRETS.some((secret) => plain(JSON.stringify([request.url, request.headers, request.postData ?? request.body ?? ""])).includes(secret)));
check(`none of ${everything.length} requests names a game, its number, file or fingerprint`, everything.length > 0 && telling.length === 0, telling.map(({ url }) => url));
const away = asked.map(({ url }) => url).filter((url) => /^(https?|wss?):/.test(url) && !url.startsWith(root) && !url.startsWith(`${PUBLISHED_SITE}list/`));
check("nothing else is asked of another site", away.length === 0, away);
check("every request only reads", everything.every(({ method }) => method === "GET"), everything.filter(({ method }) => method !== "GET").map(({ url }) => url));

console.log("The real desktop app and Safari were not run: this check drives Chrome or Edge, with a stand-in for the desktop shell.");
console.log(failures ? `${failures} check(s) failed` : "all checks passed");
process.exit(failures ? 1 : 0);
