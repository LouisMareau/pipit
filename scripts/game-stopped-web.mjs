#!/usr/bin/env node
// Browser check of a game that stops by itself, on a built web app: the emulator
// crashing in normal play, in fast-forward, in a rollback, while loading and while
// playing together, and the emulator freezing. Each time the player is told, what the
// game had asked for and how it stopped are kept, its save is left alone, and the
// next game runs without a reload. Only our own test programs are played.
// Muted headless Chrome over the DevTools protocol. Takes about a minute.
//
//   node scripts/make-report-roms.mjs
//   node scripts/game-stopped-web.mjs [web dir]
//
// Default: build/web (npm run build in web/). A screenshot goes to build/game-stopped.

import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./lib/cdp.mjs";

const repo = resolve(fileURLToPath(new URL("..", import.meta.url)));
const web = resolve(process.argv[2] ?? join(repo, "build", "web"));
const roms = join(repo, "build", "report-roms");
const out = join(repo, "build", "game-stopped");
for (const [path, how] of [[join(web, "index.html"), "npm run build in web/"], [join(roms, "crash.gba"), "node scripts/make-report-roms.mjs"]]) {
  if (existsSync(path)) continue;
  console.error(`${path} is missing: run ${how} first`);
  process.exit(2);
}
mkdirSync(out, { recursive: true });

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".svg": "image/svg+xml", ".png": "image/png", ".webmanifest": "application/manifest+json" };
const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  let file = path.startsWith("/rom/") ? join(roms, path.slice(5)) : join(web, path);
  if (!existsSync(file) || statSync(file).isDirectory()) file = join(web, "index.html");
  res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" }).end(readFileSync(file));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const url = `http://127.0.0.1:${server.address().port}/?link=local`;

const { send, evaluate, screenshot, logs, close, newWindow } = await launch("about:blank", { mute: true });
let failures = 0;
const check = (label, ok, detail = "") => {
  console.log(`${ok ? "PASS" : "FAIL"} ${label}${detail && !ok ? `: ${detail}` : ""}`);
  if (!ok) failures++;
};
const waitFor = async (expression, label, seconds = 10, page = { evaluate }) => {
  for (let i = 0; i < seconds * 10; i++) {
    if (await page.evaluate(expression).catch(() => false)) return;
    await sleep(100);
  }
  throw new Error(`timed out waiting for ${label}`);
};

// Every worker the page starts, what it was sent and how many frames it gave since its
// game was loaded, and whether it was ended. With
// `breakLoad`, the next game is loaded for five players, which the core refuses by
// panicking.
await send("Page.addScriptToEvaluateOnNewDocument", {
  source: `window.workers = []; window.breakLoad = false;
    window.Worker = class extends Worker {
      constructor(...args) {
        super(...args);
        this.sent = {}; this.frames = 0;
        this.addEventListener("message", (e) => { if (e.data.type === "loaded") this.frames = 0; else if (e.data.type === "frame") this.frames++; });
        workers.push(this);
      }
      postMessage(msg, transfer) {
        if (msg.type === "load") { this.sent = {}; }
        this.sent[msg.type] = (this.sent[msg.type] ?? 0) + 1;
        if (msg.type === "load" && breakLoad) { breakLoad = false; msg = { ...msg, link: { players: 5, local: 0, saves: [] } }; }
        super.postMessage(msg, transfer);
      }
      terminate() { this.ended = true; super.terminate(); }
    };`,
});
await send("Page.navigate", { url });
await waitFor("!!window.pipit", "the app");

const NAMES = ["ask", "normal", "crash"];
const ids = await evaluate(`(async () => {
  const ids = {};
  for (const name of ${JSON.stringify(NAMES)}) {
    ids[name] = (await pipit.addRom(name + ".gba", await (await fetch("/rom/" + name + ".gba")).arrayBuffer())).id;
    await pipit.putSave(ids[name], new Uint8Array(32768).map((_, i) => i * 7).buffer);
  }
  await pipit.refreshLibrary();
  return ids;
})()`);
const start = (name, page = { evaluate }) =>
  page.evaluate(`(window.workers ?? []).forEach((w) => { w.sent = {}; w.frames = 0; }); [...document.querySelectorAll(".rom")].find((r) => r.querySelector(".rom-name").textContent === "${name}").querySelector(".rom-main").click(); true`);
const click = (action) => evaluate(`document.querySelector('.player [data-action=${action}]').click(); true`);
const IN_LIBRARY = `document.querySelector(".player").classList.contains("hidden")`;
const RUNNING = "workers.at(-1).sent.load === 1 && workers.at(-1).sent.run > 0 && workers.at(-1).frames > 20";
const runs = (name) => evaluate(`pipit.runs("${ids[name]}")`);
const save = (name) =>
  evaluate(`(async () => { const [s] = await pipit.listSaves("${ids[name]}"); const b = new Uint8Array(await pipit.getSave("${ids[name]}")); return JSON.stringify([s.updatedAt, b.length, b.every((v, i) => v === (i * 7) % 256)]); })()`);
const forget = () => evaluate(`document.querySelectorAll(".toast").forEach((t) => t.remove()); true`);
const text = (run) => run && [...run.requests.map((r) => `${r.kind}:${r.number}x${r.count}`), `more ${run.more}`].join(" ");
const ASKED = "1:42x1 6:2x1 more 0";
const PLACE = /^crates\/wasm\/src\/lib\.rs:\d+$/;

/** After a game stopped: the notice, the library, the lost worker and the one in its place. */
const stoppedWell = async (label, name, saveBefore, words) => {
  const notice = await evaluate(`document.querySelector(".toast")?.textContent ?? ""`);
  check(`${label}: the player is told, back in the library`, notice.startsWith("The game stopped") && notice.includes(words) && (await evaluate(IN_LIBRARY)), notice);
  await sleep(700);
  const [lost, fresh] = await evaluate("workers.slice(-2).map((w) => ({ sent: w.sent, ended: w.ended === true }))");
  check(`${label}: the lost emulator is ended and was not asked for a save`, lost.ended && !lost.sent.requestSave, JSON.stringify(lost));
  check(`${label}: no frame is asked for any more`, !fresh.ended && !fresh.sent.frame, JSON.stringify(fresh));
  // Two windows share one library, and the one that did not crash first writes its save
  // on leaving: then only the bytes are compared.
  const same = (a, b) => (label.includes("together") ? JSON.stringify(JSON.parse(a).slice(1)) === JSON.stringify(JSON.parse(b).slice(1)) : a === b);
  check(`${label}: the save is untouched`, same(await save(name), saveBefore), `${await save(name)} was ${saveBefore}`);
  await forget();
};
/** The next game, on the page as it is; and it is left in the ordinary way. */
const nextGameRuns = async (label) => {
  await start("normal");
  await waitFor(RUNNING, `the next game, ${label}`);
  const green = await evaluate(`(() => { const c = document.querySelector(".stage canvas"); const t = document.createElement("canvas"); t.width = c.width; t.height = c.height; const g = t.getContext("2d"); g.drawImage(c, 0, 0); const [r, v, b] = g.getImageData(5, 5, 1, 1).data; return v > r && v > b; })()`);
  await click("back");
  await sleep(300);
  const { last, stopped } = await runs("normal");
  check(`${label}: the next game runs, and nothing is noted of it`, green && text(last) === "more 0" && last.stop === null && stopped === null, JSON.stringify({ green, last, stopped }));
};

// Two games that do not stop: one asks for things Pipit lacks, one does not.
await nextGameRuns("at first");
await start("ask");
await waitFor(RUNNING, "ask.gba");
const live = await runs("ask");
check("the requests are kept while the game runs", text(live.last) === ASKED && live.last.stop === null && live.last.linked === false && live.last.version.length > 0, JSON.stringify(live));
await click("back");
check("leaving a game is not a stop", (await runs("ask")).stopped === null);

const crashSave = await save("crash");
const crashedRun = async (label, requests = ASKED, place = PLACE) => {
  const { last, stopped } = await runs("crash");
  check(`${label}: what it asked for and where it crashed are kept`, text(stopped) === requests && stopped.stop.how === "crashed" && place.test(stopped.stop.at) && JSON.stringify(last) === JSON.stringify(stopped), JSON.stringify(stopped));
};

await start("crash");
await waitFor(`!${IN_LIBRARY}`, "the crashing game");
await waitFor(IN_LIBRARY, "the crash in normal play");
writeFileSync(join(out, "crashed.png"), await screenshot());
await stoppedWell("crash in play", "crash", crashSave, "crashed");
await crashedRun("crash in play");
await nextGameRuns("after a crash in play");

await start("crash");
await waitFor("workers.at(-1).sent.load === 1 && workers.at(-1).sent.frame > 5 && workers.at(-1).frames > 5", "the crashing game");
await click("fast");
await waitFor(IN_LIBRARY, "the crash in fast-forward");
await stoppedWell("crash in fast-forward", "crash", crashSave, "crashed");
await crashedRun("crash in fast-forward");
check("crash in fast-forward: fast-forward is off again", await evaluate(`!document.querySelector('.player [data-action=fast]').classList.contains("active")`));

// A rollback from a frame number past the one the program crashes at.
await start("crash");
await waitFor("workers.at(-1).sent.load === 1 && workers.at(-1).sent.frame > 5 && workers.at(-1).frames > 5", "the crashing game");
await evaluate(`(() => { const w = workers.at(-1); w.postMessage({ type: "frame", frame: 500, snapshot: true }); w.postMessage({ type: "rollback", toFrame: 500, inputs: [[0], [0]], snapshots: [false, false] }); return true; })()`);
await waitFor(IN_LIBRARY, "the crash in a rollback");
await stoppedWell("crash in a rollback", "crash", crashSave, "crashed");
await crashedRun("crash in a rollback");

await evaluate("breakLoad = true");
await start("crash");
await waitFor(IN_LIBRARY + ` && !!document.querySelector(".toast")`, "the crash while loading");
await stoppedWell("crash while loading", "crash", crashSave, "crashed");
await crashedRun("crash while loading", "more 0", /^crates\/gba\/src\/link\.rs:\d+$/);
await nextGameRuns("after a crash while loading");

// What the game saved just before a crash is still stored; a place that is not
// Pipit's own never gets this far as a path.
await start("ask");
await waitFor(RUNNING, "ask.gba");
await evaluate(`(() => { const w = workers.at(-1); w.onmessage({ data: { type: "save", data: new Uint8Array(32768).fill(9).buffer } }); w.onmessage({ data: { type: "crashed", record: { requests: [], more: 0 }, at: null } }); return true; })()`);
await sleep(700);
check("a save written just before a crash is stored", await evaluate(`pipit.getSave("${ids.ask}").then((d) => new Uint8Array(d).every((v) => v === 9))`));
await forget();

// Playing together: both consoles run the same program, so both windows crash.
const guest = await newWindow(url);
await waitFor("!!window.pipit && document.querySelectorAll('.rom').length === 3", "the second window", 10, guest);
const openLink = async (page) => {
  await start("crash", page);
  await waitFor(`!${IN_LIBRARY}`, "the game", 10, page);
  await sleep(300);
  await page.evaluate("document.querySelector('[data-action=menu]').click(); document.querySelector('.menu [data-action=link]').click(); true");
};
await openLink({ evaluate });
await openLink(guest);
await evaluate("document.querySelector('[data-action=host]').click(); true");
await waitFor("document.querySelector('.link-code').textContent.length > 3", "the session's code");
const code = await evaluate("document.querySelector('.link-code').textContent");
await guest.evaluate(`document.querySelector('.link-input').value = ${JSON.stringify(code)}; document.querySelector('[data-action=join-form]').requestSubmit(); true`);
await waitFor("!document.querySelector('[data-action=start]').disabled", "the second player");
await evaluate("document.querySelector('[data-action=start]').click(); true");
await waitFor("document.querySelector('.player').classList.contains('linked')", "the linked game");
await waitFor(IN_LIBRARY, "the crash while playing together", 20);
await stoppedWell("crash while playing together", "crash", crashSave, "crashed");
await waitFor(IN_LIBRARY, "the other player's window", 10, guest);
await crashedRun("crash while playing together");
check("crash while playing together: it is noted that it was", (await runs("crash")).stopped.linked === true);
check("crash while playing together: the session is over", await evaluate("!document.querySelector('.player').classList.contains('linked')"));
await guest.closeWindow();
await nextGameRuns("after a crash while playing together");

// A freeze, first where silence is no freeze: a paused game, a hidden page.
await start("normal");
await waitFor(RUNNING, "the game to freeze");
// Read only now: starting a game stores the save of the one before once more.
const normalSave = await save("normal");
await click("pause");
await evaluate("pipit.freeze(); true");
await sleep(6500);
check("a paused game never counts as frozen", !(await evaluate(IN_LIBRARY)));
await evaluate(`Object.defineProperty(document, "hidden", { configurable: true, get: () => true }); true`);
await click("pause");
await sleep(6500);
check("nor does one on a hidden page", !(await evaluate(IN_LIBRARY)));
await evaluate("delete document.hidden; true");
const shownAt = Date.now();
await waitFor(IN_LIBRARY, "the freeze");
const took = Date.now() - shownAt;
check("a freeze is called after about five seconds", took > 3500 && took < 7500, `${took} ms`);
await stoppedWell("freeze", "normal", normalSave, "stopped answering");
const frozen = await runs("normal");
check("freeze: it is kept as one", frozen.stopped?.stop.how === "froze" && JSON.stringify(frozen.last) === JSON.stringify(frozen.stopped), JSON.stringify(frozen));
await start("ask");
await waitFor(RUNNING, "the next game after a freeze");
await click("back");
check("after a freeze the next game runs", true);

// What was kept outlives the page, and goes with the game.
await send("Page.navigate", { url });
await waitFor("!!window.pipit && workers.length === 1", "the app again");
await crashedRun("after a reload");
await evaluate(`pipit.deleteRom("${ids.crash}")`);
const gone = await runs("crash");
check("removing the game removes what was kept of it", gone.last === null && gone.stopped === null);

const errors = logs.filter((l) => /^(error|exception)/.test(l));
check("no errors in the console", errors.length === 0, errors.slice(0, 3).join(" | "));
console.log(failures ? `${failures} FAILED` : "ALL PASS");
close();
server.close();
process.exit(failures ? 1 : 0);
