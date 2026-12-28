#!/usr/bin/env node
// Browser check of "Send a report" on a built web app: Pipit's report on a game,
// offered in the window of "Does this game work?" after No or Crashed. Only our own
// test programs are played. `window.open` is replaced by a recorder and every address
// outside the test server is blocked, so nothing is ever opened or sent.
// Muted headless Chrome over the DevTools protocol.
//
//   node scripts/make-report-roms.mjs
//   node scripts/game-report-web.mjs [web dir]
//
// Default: build/web (npm run build in web/). Screenshots go to build/game-report.

import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./lib/cdp.mjs";

const repo = resolve(fileURLToPath(new URL("..", import.meta.url)));
const web = resolve(process.argv[2] ?? join(repo, "build", "web"));
const roms = join(repo, "build", "report-roms");
const out = join(repo, "build", "game-report");
for (const [path, how] of [[join(web, "index.html"), "npm run build in web/"], [join(roms, "crash.nds"), "node scripts/make-report-roms.mjs"]]) {
  if (existsSync(path)) continue;
  console.error(`${path} is missing: run ${how} first`);
  process.exit(2);
}
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".svg": "image/svg+xml", ".png": "image/png", ".webmanifest": "application/manifest+json" };
const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  let file = path.startsWith("/rom/") ? join(roms, path.slice(5)) : join(web, path);
  if (!existsSync(file) || statSync(file).isDirectory()) file = join(web, "index.html");
  res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" }).end(readFileSync(file));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const origin = `http://127.0.0.1:${server.address().port}`;

const { send, onEvent, screenshot, logs, close } = await launch("about:blank", { width: 900, height: 900, mute: true });
let requests = [];
onEvent((msg) => {
  if (msg.method === "Network.requestWillBeSent") requests.push(msg.params.request.url);
  if (msg.method === "Network.webSocketCreated") requests.push(msg.params.url);
});
let failures = 0;
const check = (label, ok, detail = "") => {
  console.log(`${ok ? "PASS" : "FAIL"} ${label}${detail && !ok ? `: ${detail}` : ""}`);
  if (!ok) failures++;
};
const evaluate = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
};
const waitFor = async (expression, label, seconds = 15) => {
  for (let i = 0; i < seconds * 20; i++) {
    if (await evaluate(expression).catch(() => false)) return;
    await sleep(50);
  }
  throw new Error(`timed out waiting for ${label}`);
};
const shot = async (name) => writeFileSync(join(out, `${name}.png`), await screenshot());
const KEYS = { Tab: 9, Enter: 13, Escape: 27, Space: 32, ArrowLeft: 37, ArrowRight: 39 };
const press = async (code, modifiers = 0) => {
  const text = code === "Enter" ? "\r" : code === "Space" ? " " : undefined;
  const event = { code, key: code === "Space" ? " " : code, windowsVirtualKeyCode: KEYS[code], modifiers };
  await send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", ...event, text });
  await send("Input.dispatchKeyEvent", { type: "keyUp", ...event });
  await sleep(60);
};
/** A real mouse click in the middle of an element. */
const click = async (selector) => {
  const at = await evaluate(`(() => {
    const el = [...document.querySelectorAll(${JSON.stringify(selector)})].find((e) => e.getClientRects().length > 0);
    if (!el) return null;
    el.scrollIntoView({ block: "nearest" });
    const r = el.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  })()`);
  if (!at) throw new Error(`nothing to click at ${selector}`);
  for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, ...at, button: "left", clickCount: 1 });
  await sleep(60);
};
const size = (width, height) => send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });

const D = ".report-dialog";
const REPORT = `${D} [data-action=report]`;
const SEND = `${D} [data-action=send]`;
const IN_LIBRARY = `document.querySelector(".player").classList.contains("hidden")`;
const isOpen = () => evaluate(`!document.querySelector("${D}").classList.contains("hidden")`);
const step = () => evaluate(`[...document.querySelectorAll("${D} [data-step]")].filter((e) => e.offsetParent).map((e) => e.dataset.step).join()`);
const about = () => evaluate(`document.querySelector("${D} .report-about").textContent`);
const fields = () => evaluate(`Object.fromEntries([...document.querySelectorAll("${D} dt")].map((t) => [t.textContent, t.nextElementSibling.textContent]))`);
const offered = () => evaluate(`document.querySelector("${REPORT}").offsetParent !== null`);
const answer = (value) => click(`${D} input[value=${value}]`);
const opened = () => evaluate("window.openedPages");
const typeLine = async (line) => {
  await evaluate(`document.querySelector("${D} input[type=text]").focus()`);
  await send("Input.insertText", { text: line });
};
/** The review with the report, which appears once the kept run has been read. */
const report = async (value) => {
  if (value) await answer(value);
  await click(REPORT);
  await waitFor(`document.querySelector("${D} [data-step=review]").offsetParent`, "the review");
  return (await fields())["Pipit report"];
};
/** The files' names say nothing about the game: they must never show or go out. */
const fileOf = (name) => `odd-file-${name}`;
const showTab = (name) => click(`.tab[data-tab=${name.split(".")[1]}]`);
const row = (name) => `[...document.querySelectorAll(".rom")].find((r) => r.querySelector(".rom-name").textContent === "${fileOf(name).split(".")[0]}" && r.closest("[data-system=${name.split(".")[1]}]"))`;
const askCard = async (name) => {
  await showTab(name);
  await evaluate(`${row(name)}.querySelector(".rom-ask").focus(); ${row(name)}.querySelector(".rom-ask").click()`);
};
const askMenu = async () => {
  if (await evaluate("document.querySelector('.menu').classList.contains('hidden')")) await click('[data-action="menu"]');
  await click('.menu [data-action="ask-works"]');
};
const start = async (name, frames = 20) => {
  await showTab(name);
  await evaluate(`frames_ = 0; ${row(name)}.querySelector(".rom-main").click()`);
  await waitFor(`!${IN_LIBRARY} && frames_ > ${frames}`, name);
};
const leave = async () => {
  await click('.player [data-action="back"]');
  await waitFor(IN_LIBRARY, "the library");
};

await send("Network.enable");
await send("Network.setBlockedURLs", { urls: ["*://github.com/*", "*://*.github.com/*"] });
// Pages the app opens, and frames it draws of the game started last.
await send("Page.addScriptToEvaluateOnNewDocument", {
  source: `window.openedPages = []; window.open = (url) => { openedPages.push(url); return {}; };
    window.frames_ = 0; { const p = CanvasRenderingContext2D.prototype, put = p.putImageData; p.putImageData = function (...a) { frames_++; return put.apply(this, a); }; }`,
});
await size(900, 900);
await send("Page.navigate", { url: `${origin}/?link=local` });
await waitFor("!!window.pipit", "the app");
const NAMES = ["ask", "normal", "crash"].flatMap((name) => ["gba", "gbc", "nds"].map((system) => `${name}.${system}`));
const ids = await evaluate(`(async () => {
  const ids = {};
  for (const name of ${JSON.stringify(NAMES)}) ids[name] = (await pipit.addRom("odd-file-" + name, await (await fetch("/rom/" + name)).arrayBuffer())).id;
  await pipit.refreshLibrary();
  return ids;
})()`);
await sleep(1000);

const ASKED = {
  gba: ["bios-call 0x2A x1", "register 0x02 x1"],
  gbc: ["illegal-instruction x1", "register 0x56 x1"],
  nds: ["bios-call 0x1D (ARM9) x1"],
};
const text = (stopped, asked) => ["Pipit report 1", `Stopped: ${stopped}`, "Played: alone", `Unanswered requests: ${asked.length || "none"}`, ...asked].join("\n");
const RAN = "no, Pipit kept running";
const NEVER_PLAYED = "Pipit report 1\nNo record: the game has not been played since Pipit started keeping one.";
const place = (shown) => /^Stopped: Pipit crashed at (crates\/wasm\/src\/lib\.rs:\d+)$/m.exec(shown)?.[1];

/** From the shown review: one click, one page, whose address carries the shown text and nothing more. */
const sendsWhatIsShown = async (label, line = "") => {
  await evaluate("openedPages.length = 0");
  const shown = await fields();
  check(`${label}: no request and no page before the click`, requests.length === 0, requests.join(" "));
  await click(SEND);
  const pages = await opened();
  const query = new URL(pages[0] ?? "http://none").searchParams;
  const ids = { Title: "title", Console: "console", "Game name": "game-name", "Game number": "game-number", "File fingerprint": "file-fingerprint", "Pipit version": "pipit-version", "Does it work?": "answer", "Pipit report": "report", "In your own words": "line" };
  const same = Object.entries(ids).every(([heading, id]) => shown[heading] === (query.get(id) ?? "none"));
  check(`${label}: one click opens one page, which carries exactly the shown text`, pages.length === 1 && same && query.has("report") && [...query.keys()].every((k) => k === "template" || Object.values(ids).includes(k)), JSON.stringify([shown, pages]));
  check(`${label}: with the player's line, and no file name`, (query.get("line") ?? "") === line && !/odd-file/i.test(decodeURIComponent(pages[0] ?? "")));
  check(`${label}: no request after the click either`, requests.length === 0, requests.join(" "));
};

// A game that was never played, and when the button is there.
await askCard("normal.gbc");
const seen = [await offered()];
for (const value of ["no", "yes", "crashed"]) {
  await answer(value);
  seen.push(await offered());
}
check("the button is offered after No and Crashed only", JSON.stringify(seen) === "[false,true,false,true]", JSON.stringify(seen));
check("a game never played: the report and the window say there is no record", (await report("no")) === NEVER_PLAYED && (await about()).includes("no record of this game yet"));
await press("Escape");

// Each console: the program that asks for what Pipit lacks, and the one that does not.
for (const system of ["gba", "gbc", "nds"]) {
  await start(`ask.${system}`);
  await sleep(200);
  requests = [];
  await askMenu();
  await evaluate("openedPages.length = 0");
  const shown = await report("no");
  check(`${system}, while playing: the report lists what was asked for`, shown === text(RAN, ASKED[system]), shown);
  check(`${system}, while playing: nothing is opened by reading it`, (await step()) === "review" && (await opened()).length === 0);
  await shot(`ask-${system}`);
  await click(`${D} [data-action=back]`);
  const line = 'It stays blue & "quiet" é \u{1F3AE}';
  await typeLine(line);
  await report();
  await sendsWhatIsShown(`${system}, while playing`, line);
  await press("Escape");
  await leave();
  await askCard(`ask.${system}`);
  check(`${system}, from the card: the same report`, (await report("no")) === shown);
  await press("Escape");

  await start(`normal.${system}`);
  await askMenu();
  const none = await report("no");
  check(`${system}: a normal program's report lists none, and the window says so`, none === text(RAN, []) && (await about()).includes("noted nothing"), none);
  await press("Escape");
  await leave();

  await start(`crash.${system}`, 5);
  await waitFor(IN_LIBRARY, "the crash");
  await evaluate("document.querySelectorAll('.toast').forEach((t) => t.remove())");
  requests = [];
  await askCard(`crash.${system}`);
  const crash = await report("crashed");
  check(`${system}: after a crash the report says where, and what was asked for`, crash === text(`Pipit crashed at ${place(crash)}`, ASKED[system]), crash);
  await shot(`crash-${system}`);
  await sendsWhatIsShown(`${system}, after a crash`);
  await press("Escape");
  await askCard(`normal.${system}`);
  check(`${system}: another game's report has nothing of it`, (await report("crashed")) === text(RAN, []));
  await press("Escape");
}

// Going back to Yes, or on without the report, drops it.
await askCard("ask.gba");
await report("no");
await click(`${D} [data-action=back]`);
check("Back keeps the answer and still offers the report", (await step()) === "ask" && (await offered()) && (await evaluate(`document.querySelector("${D} :checked").value`)) === "no");
for (const value of ["yes", "no"]) {
  await answer(value);
  await click(`${D} [type=submit]`);
  const shown = await fields();
  await evaluate("openedPages.length = 0");
  await click(SEND);
  const [url] = await opened();
  check(`Next after ${value}: no report is shown or carried`, shown["Pipit report"] === "none" && !new URL(url).searchParams.has("report") && (await about()) === "", JSON.stringify(shown));
  await click(`${D} [data-action=back]`);
}
await press("Escape");

// Played again after its crash and left in time: Crashed is about the crash, No about the last run.
await start("crash.gba", 5);
await leave();
await askCard("crash.gba");
check("played again since: Crashed still reports the crash", place(await report("crashed")) !== undefined);
await click(`${D} [data-action=back]`);
check("played again since: No reports the last run", (await report("no")) === text(RAN, ASKED.gba));
await press("Escape");
// The crash of another Pipit version is not told as this one's, and a run keeps its version.
const editRun = (key, version) =>
  evaluate(`new Promise((done, fail) => { const open = indexedDB.open("pipit"); open.onerror = fail; open.onsuccess = () => {
    const t = open.result.transaction("settings", "readwrite"), s = t.objectStore("settings"), get = s.get("${key}:${ids["crash.gba"]}");
    get.onsuccess = () => { get.result.run.version = "${version}"; s.put(get.result); };
    t.oncomplete = () => { open.result.close(); done(true); }; t.onerror = fail;
  }; })`);
await editRun("stopped-run", "0.0.1");
await askCard("crash.gba");
check("a crash of an older Pipit gives way to the last run", (await report("crashed")) === text(RAN, ASKED.gba));
await press("Escape");
await editRun("run", "0.0.2");
await askCard("crash.gba");
await report("no");
check("a kept run is sent with the version that ran it", (await fields())["Pipit version"] === "0.0.2");
await click(`${D} [data-action=back]`);
await click(`${D} [type=submit]`);
check("and an answer alone with the version in use", !["0.0.2", undefined].includes((await fields())["Pipit version"]));
await press("Escape");

// By keyboard alone, from the card.
await evaluate("openedPages.length = 0");
await showTab("ask.gba");
await evaluate(`${row("ask.gba")}.querySelector(".rom-ask").focus()`);
await press("Enter");
await press("ArrowRight");
await press("Tab");
await press("Tab");
check("Tab reaches the button from No", await evaluate(`document.activeElement === document.querySelector("${REPORT}")`));
await press("Enter");
await waitFor(`document.querySelector("${D} [data-step=review]").offsetParent`, "the review, by keyboard");
check("Enter opens the report, on its heading", (await fields())["Pipit report"] === text(RAN, ASKED.gba) && (await evaluate("document.activeElement.id")) === "report-heading");
await press("Tab", 8);
await press("Tab", 8);
check("Tab stays inside", await evaluate(`document.querySelector("${D}").contains(document.activeElement)`));
await evaluate(`document.querySelector("${SEND}").focus()`);
await press("Space");
check("Space sends", (await opened()).length === 1);
await press("Escape");
check("Escape closes, back on the card", !(await isOpen()) && (await evaluate("document.activeElement.dataset.action")) === "ask-works");

// Fullscreen, then small screens.
await start("ask.gba");
await send("Page.bringToFront"); // a page behind is refused fullscreen
await click('[data-action="menu"]');
await click('[data-action="fullscreen"]');
await waitFor("document.fullscreenElement !== null", "fullscreen");
await sleep(300);
await askMenu();
const inFull = await report("no");
check("in fullscreen the report shows", inFull === text(RAN, ASKED.gba) && (await evaluate(`(() => { const m = document.querySelector("${D} .modal"), r = m.getBoundingClientRect(); return document.fullscreenElement.contains(m) && m.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); })()`)));
await shot("fullscreen");
await press("Escape");
await evaluate("document.fullscreenElement && document.exitFullscreen()");
await sleep(300);
if (await isOpen()) await press("Escape");
/** Whether every control and value can be scrolled into view, and nothing goes past the sides. */
const fits = `(() => {
  const m = document.querySelector("${D} .modal"), inside = (r) => r.left >= 0 && r.right <= innerWidth && r.top >= -1 && r.bottom <= innerHeight + 1;
  const controls = [...m.querySelectorAll("button, input, h2, dd")].filter((e) => e.offsetParent);
  const reach = controls.every((e) => { e.scrollIntoView({ block: "nearest" }); return inside(e.getBoundingClientRect()); });
  return inside(m.getBoundingClientRect()) && reach && m.scrollWidth <= m.clientWidth && document.documentElement.scrollWidth <= innerWidth;
})()`;
await send("Emulation.setTouchEmulationEnabled", { enabled: true });
for (const [label, w, h] of [["320 wide", 320, 640], ["320 high", 640, 320]]) {
  await size(w, h);
  await sleep(400);
  await askMenu();
  await answer("no");
  const asks = await evaluate(fits);
  await shot(`ask-${label.replace(" ", "-")}`);
  await report();
  check(`${label}: the button and the report fit`, asks && (await evaluate(fits)));
  await shot(`report-${label.replace(" ", "-")}`);
  await press("Escape");
}
await size(900, 900);
await sleep(300);
await leave();

// In the desktop app its shell opens the page: a stand-in for the shell.
await evaluate(`window.shellCalls = []; window.__TAURI_INTERNALS__ = { invoke: async (command, args) => { shellCalls.push([command, args]); return true; } }; openedPages.length = 0`);
await askCard("ask.gba");
const inApp = await report("no");
const quiet = await evaluate("shellCalls.length === 0");
await click(SEND);
const calls = await evaluate("shellCalls");
check("desktop: the click, and only the click, gives the shell the shown report", quiet && calls.length === 1 && calls[0][0] === "open_report" && new URL(calls[0][1].url).searchParams.get("report") === inApp && (await opened()).length === 0, JSON.stringify(calls));
await press("Escape");

const errors = logs.filter((l) => /^(error|exception)/.test(l));
check("no errors in the console", errors.length === 0, errors.slice(0, 3).join(" | "));
console.log(failures ? `${failures} FAILED` : "ALL PASS");
close();
server.close();
process.exit(failures ? 1 : 0);
