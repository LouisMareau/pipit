#!/usr/bin/env node
// Browser check of "Does this game work?" on a built web app: the button on the
// game cards and in the player's menu, its window by mouse and keyboard, on a
// phone's screen, in fullscreen and offline, in the desktop app (with a stand-in
// for its shell), and that nothing leaves without the click. `window.open` is
// replaced by a recorder and every address outside the test server is blocked,
// so no entry is ever opened or sent.
// Muted headless Chrome over the DevTools protocol.
//
//   node scripts/game-question-web.mjs [web dir] [test roms dir]
//
// Defaults: build/web (npm run build in web/) and tests/roms (scripts/fetch-test-roms.sh).
// Screenshots go to build/game-question.

import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./lib/cdp.mjs";

const repo = resolve(fileURLToPath(new URL("..", import.meta.url)));
const [webArg, romsArg] = process.argv.slice(2);
const web = resolve(webArg ?? join(repo, "build", "web"));
const roms = resolve(romsArg ?? join(repo, "tests", "roms"));
const out = join(repo, "build", "game-question");
if (!existsSync(join(web, "index.html"))) {
  console.error(`no built app in ${web}: run npm run build in web/ first`);
  process.exit(2);
}
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json", ".webmanifest": "application/manifest+json", ".svg": "image/svg+xml", ".png": "image/png" };
// Besides the app, the server hands out the test ROMs, which are added under
// names that say nothing about the game: those must never show or go out.
const ROMS = { "/rom/gba": "gba-tests/ppu/hello.gba", "/rom/gbc": "acid2/cgb-acid2.gbc", "/rom/nds": "nds/WordleDS.nds" };
const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  let file = ROMS[path] ? join(roms, ROMS[path]) : join(web, path === "/" ? "index.html" : path);
  if (!existsSync(file) || statSync(file).isDirectory()) file = join(web, "index.html");
  res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" }).end(readFileSync(file));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const origin = `http://127.0.0.1:${server.address().port}`;

const { send, onEvent, screenshot, logs, close } = await launch("about:blank", { width: 900, height: 900, mute: true });
const requests = [];
onEvent((msg) => {
  if (msg.method === "Network.requestWillBeSent") requests.push(msg.params.request.url);
  if (msg.method === "Network.webSocketCreated") requests.push(msg.params.url);
});

let failures = 0;
const check = (label, ok, detail = "") => {
  console.log(`${ok ? "PASS" : "FAIL"} ${label}${detail ? `: ${detail}` : ""}`);
  if (!ok) failures++;
};
const evaluate = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
};
const waitFor = async (expression, label) => {
  for (let i = 0; i < 75; i++) {
    if (await evaluate(expression).catch(() => false)) return;
    await sleep(200);
  }
  throw new Error(`timed out waiting for ${label}`);
};
const shot = async (name) => writeFileSync(join(out, `${name}.png`), await screenshot());
const KEYS = { Tab: 9, Enter: 13, Escape: 27, Space: 32, ArrowRight: 39, F1: 112 };
/** A real key press, with the text a browser needs to press a button by it. */
const press = async (code, modifiers = 0) => {
  const key = code === "Space" ? " " : code;
  const text = code === "Enter" ? "\r" : code === "Space" ? " " : undefined;
  const event = { code, key, windowsVirtualKeyCode: KEYS[code], modifiers };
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
  for (const type of ["mousePressed", "mouseReleased"]) {
    await send("Input.dispatchMouseEvent", { type, ...at, button: "left", clickCount: 1 });
  }
  await sleep(80);
};
const size = (width, height) => send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });

const D = ".report-dialog";
const isOpen = () => evaluate(`!document.querySelector("${D}").classList.contains("hidden")`);
const step = () => evaluate(`[...document.querySelectorAll("${D} [data-step]")].filter((e) => e.offsetParent).map((e) => e.dataset.step).join()`);
const text = () => evaluate(`document.querySelector("${D}").innerText`);
const focused = () => evaluate(`(() => { const e = document.activeElement; return e.value && e.type === "radio" ? e.value : e.dataset.action || e.id || e.type || e.tagName; })()`);
const inWindow = () => evaluate(`document.querySelector("${D}").contains(document.activeElement)`);
const opened = () => evaluate("window.openedPages");
const shownFields = () => evaluate(`[...document.querySelectorAll("${D} dt")].map((t) => [t.textContent, t.nextElementSibling.textContent])`);
const typeLine = async (line) => {
  await evaluate(`document.querySelector("${D} input[type=text]").focus()`);
  await send("Input.insertText", { text: line });
};
const card = (system) => `.rom-list[data-system=${system}] .rom-ask`;
const answer = (value) => click(`${D} input[value=${value}]`);
const next = () => click(`${D} [type=submit]`);

await send("Network.enable");
await send("Network.setBlockedURLs", { urls: ["*://github.com/*", "*://*.github.com/*"] });
// The recorder: with `openBlocked` it answers as a browser that blocks the page.
await send("Page.addScriptToEvaluateOnNewDocument", {
  source: "window.openedPages = []; window.openBlocked = false; window.open = (url) => { openedPages.push(url); return openBlocked ? null : {}; };",
});
await size(900, 900);
await send("Page.navigate", { url: `${origin}/` });
await waitFor("!!window.pipit", "the app");
await evaluate(`(async () => {
  for (const [path, name] of [["gba", "odd-file-A.gba"], ["gbc", "odd-file-B.gbc"], ["nds", "odd-file-C.nds"]]) {
    await pipit.addRom(name, await (await fetch("/rom/" + path)).arrayBuffer());
  }
  await pipit.addRom("odd-file-D.gba", new Uint8Array(4096).buffer);
  await pipit.refreshLibrary();
})()`);
const library = Object.fromEntries((await evaluate("pipit.listRoms()")).map((r) => [r.name.slice(-1), r]));

// The library's cards.
const cards = await evaluate(`["gba", "gbc", "nds"].map((s) => [...document.querySelectorAll(".rom-list[data-system=" + s + "] .rom")].every((r) => r.querySelector(".rom-ask")) && document.querySelectorAll(".rom-list[data-system=" + s + "] .rom-ask").length)`);
check("the question is on every GBA, Color and DS card", JSON.stringify(cards) === "[2,1,1]", JSON.stringify(cards));
check("it is not in the Other tab", (await evaluate(`document.querySelectorAll("#panel-other .rom-ask").length`)) === 0);
await shot("cards-wide");
await sleep(1500);

// Each console and answer: nothing is requested, and what is shown is what is sent.
const HEADINGS = { console: "Console", "game-name": "Game name", "game-number": "Game number", "file-fingerprint": "File fingerprint", "pipit-version": "Pipit version", answer: "Does it work?", report: "Pipit report", line: "In your own words" };
const cases = [
  { system: "gbc", rom: "B", words: "Game Boy / Color", answer: "yes", line: "" },
  { system: "gba", rom: "A", words: "Game Boy Advance", answer: "no", line: "### Console <b>&amp;</b> + 100% é \u{1F3AE}" },
  { system: "nds", rom: "C", words: "DS", answer: "crashed", line: "x".repeat(250) },
];
for (const c of cases) {
  const { name, number } = library[c.rom].header;
  await click(`.tab[data-tab=${c.system}]`);
  requests.length = 0;
  await evaluate("openedPages.length = 0");
  const index = await evaluate(`[...document.querySelectorAll("${card(c.system)}")].findIndex((b) => b.getAttribute("aria-label").includes("odd-file-${c.rom}"))`);
  await click(`.rom-list[data-system=${c.system}] .rom:nth-child(${index + 1}) .rom-ask`);
  check(`${c.system}: the window opens and asks`, (await isOpen()) && (await step()) === "ask");
  const asked = await text();
  check(`${c.system}: it names the game by its header`, asked.includes(name || "Untitled") && asked.includes(number) && asked.includes(c.words), asked.split("\n")[1] ?? "");
  check(`${c.system}: no answer is picked, and Next waits for one`, await evaluate(`!document.querySelector("${D} :checked") && document.querySelector("${D} [type=submit]").disabled`));
  await answer(c.answer);
  if (c.line) await typeLine(c.line);
  const long = (await text()).includes("Only the first 200 characters are sent.");
  check(`${c.system}: it says when the line is too long`, long === c.line.length > 200);
  await next();
  const review = await text();
  check(`${c.system}: the review shows, with the account and public notice`, (await step()) === "review" && /free GitHub account/.test(review) && /your GitHub name are public/.test(review));
  await shot(`review-${c.system}`);
  await sleep(500);
  check(`${c.system}: no request and no page so far`, requests.length === 0 && (await opened()).length === 0, requests.join(" "));
  const shown = await shownFields();
  await click(`${D} [data-action=send]`);
  const pages = await opened();
  check(`${c.system}: one click opens one page`, pages.length === 1);
  const url = new URL(pages[0]);
  const carried = [["Title", url.searchParams.get("title")], ...Object.entries(HEADINGS).map(([id, heading]) => [heading, url.searchParams.get(id) ?? "none"])];
  check(`${c.system}: the address carries exactly what was shown`, JSON.stringify(shown) === JSON.stringify(carried), JSON.stringify(shown));
  const fingerprint = createHash("sha1").update(readFileSync(join(roms, ROMS[`/rom/${c.system}`]))).digest("hex").slice(0, 12);
  check(`${c.system}: the fingerprint is the file's own`, url.searchParams.get("file-fingerprint") === fingerprint && review.includes(fingerprint), fingerprint);
  const known = ["template", "title", ...Object.keys(HEADINGS)];
  check(`${c.system}: and nothing else`, url.origin + url.pathname === "https://github.com/LouisMareau/pipit/issues/new" && [...url.searchParams.keys()].every((k) => known.includes(k)));
  check(`${c.system}: the line is what the player wrote, cut at 200`, (url.searchParams.get("line") ?? "") === c.line.slice(0, 200));
  check(`${c.system}: the file's name is nowhere`, !/odd-file/i.test(asked + review + decodeURIComponent(pages[0])));
  const after = await text();
  check(`${c.system}: it does not claim the entry was sent`, after.includes("Nothing is published until you submit it there."));
  check(`${c.system}: no request after the click either`, requests.length === 0, requests.join(" "));
  await click(`${D} [data-action=close]`);
  check(`${c.system}: closed, with the focus back on the card`, !(await isOpen()) && (await focused()) === "ask-works");
}

// A hack that keeps the original's name and number.
await evaluate(`(async () => {
  const hack = new Uint8Array(await (await fetch("/rom/gba")).arrayBuffer());
  hack[hack.length - 1] ^= 1;
  await pipit.addRom("odd-file-E.gba", hack.buffer);
  await pipit.refreshLibrary();
})()`);
await click(".tab[data-tab=gba]");
const sent = {};
for (const rom of ["A", "E"]) {
  await evaluate(`[...document.querySelectorAll("${card("gba")}")].find((b) => b.getAttribute("aria-label").includes("odd-file-${rom}")).click()`);
  await answer("yes");
  await next();
  sent[rom] = Object.fromEntries(await shownFields());
  await press("Escape");
}
const differ = Object.keys(sent.A).filter((heading) => sent.A[heading] !== sent.E[heading]);
check("a hack with the same name and number differs by its fingerprint alone", differ.join() === "File fingerprint", differ.join());

// A blocked page, going back, and leaving without sending.
await click(".tab[data-tab=gbc]");
await evaluate("openedPages.length = 0; openBlocked = true");
await click(card("gbc"));
await answer("yes");
await typeLine("kept");
await next();
await click(`${D} [data-action=back]`);
check("Back keeps the answer and the line", await evaluate(`document.querySelector("${D} :checked").value === "yes" && document.querySelector("${D} input[type=text]").value === "kept"`));
await next();
await click(`${D} [data-action=send]`);
const link = await evaluate(`document.querySelector("${D} a")?.href`);
check("a blocked page is told, with a plain link to the same address", (await text()).includes("Your browser did not open the page.") && link === (await opened())[0]);
await press("Escape");
await evaluate("openedPages.length = 0; openBlocked = false");
await click(card("gbc"));
check("the next time starts afresh", await evaluate(`!document.querySelector("${D} :checked") && document.querySelector("${D} input[type=text]").value === "" && !document.querySelector("${D} a")`));
await answer("no");
await next();
await send("Input.dispatchMouseEvent", { type: "mousePressed", x: 5, y: 5, button: "left", clickCount: 1 });
await send("Input.dispatchMouseEvent", { type: "mouseReleased", x: 5, y: 5, button: "left", clickCount: 1 });
check("a click beside the window closes it, and nothing went out", !(await isOpen()) && (await opened()).length === 0);

// A game whose header is empty.
await click(".tab[data-tab=gba]");
await evaluate(`[...document.querySelectorAll("${card("gba")}")].find((b) => b.getAttribute("aria-label").includes("odd-file-D")).click()`);
check("a game without name and number is explained, not asked about", (await step()) === "unknown" && (await text()).includes("does not say its name or number"));
await press("Escape");

// Offline.
await click(".tab[data-tab=gbc]");
await click(card("gbc"));
await answer("yes");
await next();
const network = (offline) => send("Network.emulateNetworkConditions", { offline, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
await network(true);
await waitFor(`document.querySelector("${D} .report-offline").textContent !== ""`, "the offline hint");
check("offline, it says that sending needs a connection", (await text()).includes("Sending needs an internet connection"));
await shot("offline");
await network(false);
await waitFor(`document.querySelector("${D} .report-offline").textContent === ""`, "the hint to go");
check("back online, the hint goes", true);
await press("Escape");

// By keyboard alone.
await evaluate("openedPages.length = 0");
await evaluate(`document.querySelector("${card("gbc")}").focus()`);
await press("Enter");
check("Enter opens the window, on the first answer", (await isOpen()) && (await focused()) === "yes");
await press("ArrowRight");
await press("ArrowRight");
check("arrows pick an answer", (await evaluate(`document.querySelector("${D} :checked").value`)) === "crashed");
const stops = [];
for (let i = 0; i < 6; i++) {
  stops.push(await focused());
  await press("Tab");
}
check("Tab goes round inside the window", stops.join() === "crashed,text,report,submit,close,crashed", stops.join());
await evaluate(`document.querySelector("${D} [data-action=close]").focus()`);
await press("Tab", 8);
check("and backwards", (await focused()) === "submit");
await press("Enter");
check("Enter moves on to the review, on its heading", (await step()) === "review" && (await focused()) === "report-heading");
await press("Tab", 8);
check("Shift+Tab from the heading stays inside", await inWindow());
await evaluate(`document.querySelector("${D} [data-action=send]").focus()`);
await press("Space");
check("Space sends", (await opened()).length === 1);
await press("Escape");
check("Escape closes", !(await isOpen()));

// While playing.
await evaluate(`[...document.querySelectorAll(".rom-list[data-system=gba] .rom")].find((r) => r.innerText.includes("odd-file-A")).querySelector(".rom-main").click()`);
await waitFor("document.querySelector('.toolbar-fps').textContent !== '' || document.querySelector('canvas').width > 0", "the game");
await sleep(1500);
// Frames drawn, counted where the app draws them.
await evaluate(`(() => { window.frames_ = 0; const p = CanvasRenderingContext2D.prototype, put = p.putImageData; p.putImageData = function (...a) { frames_++; return put.apply(this, a); }; })()`);
const runs = async () => {
  const before = await evaluate("frames_");
  await sleep(500);
  return (await evaluate("frames_")) - before;
};
check("the game runs", (await runs()) > 5);
const ask = async () => {
  // The Fullscreen button leaves the menu open.
  if (await evaluate("document.querySelector('.menu').classList.contains('hidden')")) await click('[data-action="menu"]');
  await sleep(300);
  await click('.menu [data-action="ask-works"]');
};
const states = () => evaluate("document.querySelectorAll('[data-action=save-state].has-state').length");
requests.length = 0;
await evaluate("openedPages.length = 0");
await ask();
await sleep(200);
check("the menu's button opens the window and closes the menu", (await isOpen()) && (await evaluate("document.querySelector('.menu').classList.contains('hidden')")));
check("the game waits meanwhile", (await runs()) === 0);
await press("Space");
check("Space picks an answer instead of fast-forwarding", (await evaluate(`document.querySelector("${D} :checked")?.value`)) === "yes" && !(await evaluate("document.querySelector('[data-action=fast]').classList.contains('active')")));
await press("F1", 8);
await sleep(300);
check("the save-state keys do nothing", (await states()) === 0);
await evaluate(`document.querySelector("${D} [type=submit]").focus()`);
await press("Enter");
check("Enter presses the button", (await step()) === "review");
check("no request and no page", requests.length === 0 && (await opened()).length === 0, requests.join(" "));
await press("Escape");
check("Escape closes it, the focus goes to More and the game runs on", !(await isOpen()) && (await focused()) === "menu" && (await runs()) > 5);
await click('[data-action="pause"]');
await ask();
await press("Escape");
check("a game the player had paused stays paused", (await runs()) === 0);
await click('[data-action="pause"]');
check("and runs on when they say so", (await runs()) > 5);

await send("Page.bringToFront"); // a page behind is refused fullscreen
await click('[data-action="menu"]');
await click('[data-action="fullscreen"]');
await waitFor("document.fullscreenElement !== null", "fullscreen");
await ask();
const visible = `(() => { const m = document.querySelector("${D} .modal"), r = m.getBoundingClientRect(); return document.fullscreenElement.contains(m) && m.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); })()`;
check("in fullscreen the window shows", await evaluate(visible));
await shot("fullscreen");
await press("Escape");
await evaluate("document.fullscreenElement && document.exitFullscreen()");
await sleep(300);
if (await isOpen()) await press("Escape");

// Small screens, in the player (portrait and the landscape drawer) and over the library.
/** Whether every control of the window can be scrolled into view, and nothing goes past its sides. */
const fits = `(() => {
  const m = document.querySelector("${D} .modal"), inside = (r) => r.left >= 0 && r.right <= innerWidth && r.top >= -1 && r.bottom <= innerHeight + 1;
  const controls = [...m.querySelectorAll("button, input, h2, dd")].filter((e) => e.offsetParent);
  const reach = controls.every((e) => { e.scrollIntoView({ block: "nearest" }); return inside(e.getBoundingClientRect()); });
  return inside(m.getBoundingClientRect()) && reach && m.scrollWidth <= m.clientWidth && document.documentElement.scrollWidth <= innerWidth;
})()`;
const walk = async (label) => {
  check(`${label}: the question fits`, await evaluate(fits));
  await answer("yes");
  await typeLine("W".repeat(200));
  await next();
  check(`${label}: the review fits`, await evaluate(fits));
  await click(`${D} [data-action=send]`);
  check(`${label}: so does the result`, await evaluate(fits));
  await evaluate(`document.querySelector("${D} .modal").scrollTop = 0`);
  await shot(label.replace(/\W+/g, "-"));
  await press("Escape");
};
await send("Emulation.setTouchEmulationEnabled", { enabled: true });
for (const [label, w, h] of [["player 320 wide", 320, 640], ["player 320 high", 640, 320]]) {
  await size(w, h);
  await sleep(400);
  await ask();
  await walk(label);
  check(`${label}: the focus goes back to the menu button`, (await focused()) === "menu");
}
await size(320, 640);
await sleep(300);
await click('[data-action="back"]');
await waitFor("!document.querySelector('.library').classList.contains('hidden')", "the library");
await click(".tab[data-tab=gba]");
await sleep(500);
await shot("cards-phone");
const row = await evaluate(`(() => {
  const c = document.querySelector(".rom-list[data-system=gba] .rom"), a = c.querySelector(".rom-ask").getBoundingClientRect(), m = c.querySelector(".rom-main").getBoundingClientRect();
  return { under: a.top >= m.bottom - 1, high: a.height, full: a.width >= c.clientWidth - 1, side: document.documentElement.scrollWidth <= innerWidth };
})()`);
check("on a phone the question sits under the game, full width", row.under && row.full && row.high >= 44 && row.side, JSON.stringify(row));
// A long library, scrolled down: the window must show where the player is.
await evaluate("(() => { document.querySelector('.library').style.paddingTop = '2000px'; })()");
await click(".rom-list[data-system=gba] .rom-ask");
// The page scrolls in its body, not in the window.
const scrolled = await evaluate("Math.max(scrollY, document.body.scrollTop)");
const shows = await evaluate(fits);
await shot("scrolled");
check("the window shows on a library scrolled down", scrolled > 500 && shows, `scrolled ${scrolled}, fits ${shows}`);
await press("Escape");

// In the desktop app, whose shell opens the page: a stand-in for the shell, and
// for the clipboard, so the check leaves the real one alone.
await size(900, 900);
await evaluate(`(() => {
  document.querySelector(".library").style.paddingTop = "";
  window.shellCalls = [];
  window.copied = [];
  window.__TAURI_INTERNALS__ = { invoke: (command, args) => { shellCalls.push([command, args]); return shellAnswer(); } };
  navigator.clipboard.writeText = async (text) => { if (copyRefused) throw new Error("refused"); copied.push(text); };
})()`);
const sendInApp = async (shellAnswer, copyRefused = false) => {
  await evaluate(`openedPages.length = shellCalls.length = copied.length = 0; copyRefused = ${copyRefused}; window.shellAnswer = () => ${shellAnswer}`);
  await click(card("gba"));
  await answer("yes");
  await next();
  const quiet = await evaluate("shellCalls.length === 0");
  await click(`${D} [data-action=send]`);
  const calls = await evaluate("shellCalls");
  return { calls, asked: quiet && calls.length === 1 && calls[0][0] === "open_report" && (await opened()).length === 0 };
};
const COPY = `${D} .report-way-out button`;
const inApp = await sendInApp("Promise.resolve(true)");
check("desktop: the click, and only the click, asks the shell", inApp.asked && inApp.calls[0][1].url.startsWith("https://github.com/LouisMareau/pipit/issues/new?"));
check("desktop: opened, it says so", (await text()).includes("should now be open in your browser") && !(await evaluate(`!!document.querySelector("${COPY}")`)));
await press("Escape");
for (const [label, refusal, copyRefused] of [
  ["not opened", '{ code: "open_failed", message: "no browser" }', false],
  ["an older shell", '"Command open_report not found"', false],
  ["no clipboard", '{ code: "open_failed", message: "no browser" }', true],
]) {
  const { calls, asked } = await sendInApp(`Promise.reject(${refusal})`, copyRefused);
  check(`desktop, ${label}: the window says so and offers the link`, asked && (await text()).includes("Pipit could not open your browser.") && (await evaluate(`document.querySelector("${COPY}")?.textContent`)) === "Copy the link");
  await click(COPY);
  const words = await evaluate(`document.querySelector("${COPY}").textContent`);
  const copied = await evaluate("copied");
  const right = copyRefused ? words === "The link could not be copied" && copied.length === 0 : words === "Copied: paste it in your browser" && copied.length === 1 && copied[0] === calls[0][1].url;
  check(`desktop, ${label}: the button copies the same address, or says it could not`, right, words);
  if (label === "not opened") await shot("desktop-failed");
  await press("Escape");
}

const errors = logs.filter((l) => /^(error|exception)/.test(l));
check("no errors in the console", errors.length === 0, errors.join(" | "));
check("nothing was asked of any other server", requests.every((u) => u.startsWith(origin) || /^(blob|data):/.test(u)), requests.filter((u) => !u.startsWith(origin)).join(" "));

console.log(failures ? `${failures} FAILED` : "ALL PASS");
close();
server.close();
process.exit(failures ? 1 : 0);
