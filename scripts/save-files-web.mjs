#!/usr/bin/env node
// Browser check of several save files per game, on a built web app: the upgrade
// of an older library, the save list on a game card, a game loading and writing
// back its picked save, sending a game with its picked save, deleting or
// updating a game with all its saves, the name and number of games (older
// libraries corrected, and games matched between new and older Pipits), and two
// windows changing the same library entry at the same moment. Muted
// headless Chrome over the DevTools protocol; each part runs on its own origin,
// so on its own fresh library.
//
//   node scripts/save-files-web.mjs [web dir] [test roms dir]
//
// Defaults: build/web (npm run build in web/) and tests/roms (scripts/fetch-test-roms.sh,
// for gba-tests' SRAM and Flash ROMs). Screenshots and exported files go to build/save-files.

import { createServer } from "node:http";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./lib/cdp.mjs";

const repo = resolve(fileURLToPath(new URL("..", import.meta.url)));
const [webArg, romsArg] = process.argv.slice(2);
const web = resolve(webArg ?? join(repo, "build", "web"));
const roms = resolve(romsArg ?? join(repo, "tests", "roms"));
const out = join(repo, "build", "save-files");
if (!existsSync(join(web, "index.html"))) {
  console.error(`no built app in ${web}: run npm run build in web/ first`);
  process.exit(2);
}
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

// A static server per part: a new port is a new origin, so a fresh IndexedDB.
// `/blank.html` lets a part seed the database before the app first opens it.
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json", ".webmanifest": "application/manifest+json", ".svg": "image/svg+xml", ".png": "image/png" };
const servers = [];
async function freshOrigin() {
  const server = createServer((req, res) => {
    const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
    if (path === "/blank.html") return res.writeHead(200, { "content-type": "text/html" }).end("<!doctype html><title>blank</title>");
    let file = join(web, path === "/" ? "index.html" : path);
    if (!existsSync(file) || statSync(file).isDirectory()) file = join(web, "index.html");
    res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" }).end(readFileSync(file));
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  servers.push(server);
  return `http://127.0.0.1:${server.address().port}`;
}

const browser = await launch("about:blank", { width: 900, height: 900, mute: true });
const events = [];
browser.onEvent((msg) => events.push(msg));

let failures = 0;
let part = "";
const check = (label, ok, detail = "") => {
  console.log(`${ok ? "PASS" : "FAIL"} [${part}] ${label}${detail ? `: ${detail}` : ""}`);
  if (!ok) failures++;
};

/** Runtime.evaluate in a page, as if from a user gesture (the app starts audio on clicks). */
const evaluator = (page) => async (expression) => {
  const r = await page.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
};
const main = { send: (method, params = {}) => browser.send(method, params), evaluate: undefined };
main.evaluate = evaluator(main);
const evaluate = main.evaluate;

const waitFor = async (expression, label, page = main, tries = 75) => {
  for (let i = 0; i < tries; i++) {
    if (await page.evaluate(expression).catch(() => false)) return;
    await sleep(200);
  }
  throw new Error(`timed out waiting for ${label}`);
};
const appReady = (page = main) => waitFor("!!window.pipit && typeof window.pipit.playingSave === 'function'", "the app", page);
const nextEvent = async (method, tries = 50) => {
  for (let i = 0; i < tries; i++) {
    const found = events.find((e) => e.method === method);
    if (found) return found;
    await sleep(100);
  }
  return undefined;
};

/** A byte-pattern ArrayBuffer, as page code. */
const pattern = (n, mul, add) => `(() => { const a = new Uint8Array(${n}); for (let i = 0; i < a.length; i++) a[i] = (i * ${mul} + ${add}) & 255; return a.buffer; })()`;
const fill = (n, byte) => `new Uint8Array(${n}).fill(${byte}).buffer`;
/** A page function hashing a buffer (or null) to `hash:length`. */
const hash = "(buf) => buf ? Array.from(new Uint8Array(buf)).reduce((h, x) => (h * 33 + x) >>> 0, 5381) + ':' + buf.byteLength : null";
const P = "window.pipit";
/** A made-up ROM with `parts` ([offset, text or bytes]) written in, as page code. */
const madeUpRom = (parts, size = 32768) => `(() => { const a = new Uint8Array(${size}); for (const [at, part] of ${JSON.stringify(parts)}) a.set(typeof part === "string" ? new TextEncoder().encode(part) : part, at); return a.buffer; })()`;

// Two windows share one library, so a change to an entry must read and write it
// in one transaction. These hold a window between the two: `holdReads` keeps the
// answers to its reads of the entry `id`, when they come from a readonly
// transaction over exactly `stores`, until `releaseReads`; the other window makes
// its change meanwhile. A read in the transaction that also writes is never held.
// `writes` counts the entry's stored changes made by the window (`writeId`'s, when another).
const holdReads = (page, id, { stores = "roms", writeId = id } = {}) =>
  page.evaluate(`(() => {
    if (!window.readGap) {
      const gap = (window.readGap = { waiting: [] });
      const { get, put } = IDBObjectStore.prototype;
      IDBObjectStore.prototype.get = function (key) {
        const real = get.call(this, key);
        const { mode, objectStoreNames } = this.transaction;
        if (!gap.on || this.name !== "roms" || key !== gap.id || mode !== "readonly" || Array.from(objectStoreNames).join() !== gap.stores) return real;
        return {
          get result() { return real.result; },
          get error() { return real.error; },
          set onerror(f) { real.onerror = f; },
          set onsuccess(f) { real.onsuccess = () => (gap.on ? (gap.held++, gap.waiting.push(f)) : f()); },
        };
      };
      IDBObjectStore.prototype.put = function (value, ...rest) {
        if (this.name === "roms" && value.id === gap.writeId) this.transaction.addEventListener("complete", () => gap.writes++);
        return put.call(this, value, ...rest);
      };
    }
    Object.assign(window.readGap, { on: true, id: ${JSON.stringify(id)}, writeId: ${JSON.stringify(writeId)}, stores: ${JSON.stringify(stores)}, held: 0, writes: 0 });
    return true;
  })()`);
const releaseReads = (page) => page.evaluate(`(() => { window.readGap.on = false; for (const f of window.readGap.waiting.splice(0)) f(); return true; })()`);
/**
 * Once `page` has read the entry and not yet written it (or, when it does both
 * at once, has written it), makes `change` and lets `page` go on. Returns how
 * it went, for a check's detail.
 */
async function changeInGap(page, change) {
  await waitFor("window.readGap.held > 0 || window.readGap.writes > 0", "the entry's read", page);
  const { held, writes } = await page.evaluate("({ held: window.readGap.held, writes: window.readGap.writes })");
  await change();
  await releaseReads(page);
  if (writes) return "changed after the write";
  await waitFor("window.readGap.writes > 0", "the entry's write", page, 10).catch(() => {});
  return `changed between the read and the write (${held} read held)`;
}

// 1. An older library (database version 3, one save per game) upgrades, and
// every save becomes its game's first save, byte-identical. Then the storage
// calls, and deleting and updating a game with all its saves (points 1 and 6).
async function upgradeAndStorage() {
  part = "upgrade";
  const origin = await freshOrigin();
  const A = pattern(131072, 31, 7);
  const B = `(() => { const b = new Uint8Array(512); for (let i = 0; i < b.length; i++) b[i] = 255 - (i & 255); return b.buffer; })()`;
  await main.send("Page.navigate", { url: `${origin}/blank.html` });
  await sleep(800);
  const seeded = await evaluate(`new Promise((resolve, reject) => {
    const r = indexedDB.open("pipit", 3);
    r.onupgradeneeded = () => { for (const [n, k] of [["roms","id"],["romData","id"],["saves","id"],["settings","key"],["states","key"],["programs","id"]]) r.result.createObjectStore(n, { keyPath: k }); };
    r.onsuccess = () => {
      const db = r.result, t = db.transaction(["roms","saves"], "readwrite");
      const entry = (id, name) => ({ id, name, system: "gba", title: name, gameCode: "TEST", size: 4, addedAt: 1, lastPlayed: 0, savedAt: 1000 });
      for (const [id, name] of [["aaaa", "Game A"], ["bbbb", "Game B"], ["cccc", "Game C"]]) t.objectStore("roms").put(entry(id, name));
      t.objectStore("saves").put({ id: "aaaa", data: ${A}, updatedAt: 1234567 });
      t.objectStore("saves").put({ id: "bbbb", data: ${B} });
      t.oncomplete = () => { db.close(); resolve(true); };
      t.onerror = () => reject(t.error);
    };
    r.onerror = () => reject(r.error);
  })`);
  check("seeded a version-3 database", seeded === true);

  await main.send("Page.navigate", { url: `${origin}/` });
  await appReady();
  await evaluate(`${P}.listRoms()`);
  const version = await evaluate(`indexedDB.databases().then((d) => d.find((x) => x.name === "pipit").version)`);
  check("the database is at version 4", version === 4, `version ${version}`);
  const expectA = await evaluate(`(${hash})(${A})`);
  const expectB = await evaluate(`(${hash})(${B})`);
  const listA = await evaluate(`${P}.listSaves("aaaa")`);
  check("game A has one save, 'Save 1', picked, dated as before", listA.length === 1 && listA[0].name === "Save 1" && listA[0].active && listA[0].size === 131072 && listA[0].updatedAt === 1234567, JSON.stringify(listA));
  check("game A's save is byte-identical", (await evaluate(`${P}.getSaveFile("aaaa", "${listA[0]?.saveId}").then((f) => (${hash})(f.data))`)) === expectA);
  const listB = await evaluate(`${P}.listSaves("bbbb")`);
  check("game B's undated save is 'Save 1'", listB.length === 1 && listB[0].name === "Save 1" && listB[0].updatedAt === 0, JSON.stringify(listB));
  check("game B's save is byte-identical", (await evaluate(`${P}.getSave("bbbb").then(${hash})`)) === expectB);
  check("game C still has no save", (await evaluate(`${P}.listSaves("cccc").then((l) => l.length)`)) === 0 && (await evaluate(`${P}.getSave("cccc")`)) === null);
  const legacy = await evaluate(`new Promise((res) => { const r = indexedDB.open("pipit"); r.onsuccess = () => { const g = r.result.transaction("saves").objectStore("saves").getAll(); g.onsuccess = () => { res(g.result.length); r.result.close(); }; }; })`);
  check("the old rows are kept as a backup", legacy === 2, `${legacy} rows`);
  await main.send("Page.reload");
  await sleep(1500);
  await appReady();
  check("a reload copies nothing again", (await evaluate(`${P}.listSaves("aaaa").then((l) => l.length)`)) === 1 && (await evaluate(`${P}.getSave("aaaa").then(${hash})`)) === expectA);

  part = "storage";
  const second = await evaluate(`${P}.createSave("aaaa", "Second run")`);
  check("a new empty save is added, not picked", second.name === "Second run" && second.size === 0 && !second.active, JSON.stringify(second));
  await evaluate(`${P}.setActiveSave("aaaa", "${second.saveId}")`);
  check("an empty picked save loads as no save", (await evaluate(`${P}.getSave("aaaa")`)) === null);
  await evaluate(`${P}.putSave("aaaa", new Uint8Array([1,2,3,4]).buffer)`);
  const afterPut = await evaluate(`${P}.listSaves("aaaa")`);
  check("a write goes to the picked save", afterPut[1].size === 4 && afterPut[1].active && !afterPut[0].active, JSON.stringify(afterPut));
  check("the first save is untouched", (await evaluate(`${P}.getSaveFile("aaaa", "${listA[0].saveId}").then((f) => (${hash})(f.data))`)) === expectA);
  check("putSaveFile on a missing save fails", await evaluate(`${P}.putSaveFile("aaaa", "nope", new ArrayBuffer(1)).then(() => false, () => true)`));
  check("setActiveSave on a missing save fails", await evaluate(`${P}.setActiveSave("aaaa", "nope").then(() => false, () => true)`));
  await evaluate(`${P}.renameSave("aaaa", "${second.saveId}", "Nuzlocke")`);
  check("rename", (await evaluate(`${P}.listSaves("aaaa").then((l) => l.map((s) => s.name).join())`)) === "Save 1,Nuzlocke");
  await evaluate(`${P}.deleteSave("aaaa", "${second.saveId}")`);
  const afterDelete = await evaluate(`${P}.listSaves("aaaa")`);
  check("deleting the picked save picks the first", afterDelete.length === 1 && afterDelete[0].active && (await evaluate(`${P}.getSave("aaaa").then(${hash})`)) === expectA, JSON.stringify(afterDelete));
  await evaluate(`${P}.deleteSave("bbbb", "${listB[0].saveId}")`);
  check("the last save can be deleted, leaving none", (await evaluate(`${P}.listSaves("bbbb").then((l) => l.length)`)) === 0);

  part = "delete+update";
  const oldRom = await evaluate(`${P}.addRom("Old.gba", ${fill(256, 1)}).then((e) => e.id)`);
  const newRom = await evaluate(`${P}.addRom("New.gba", ${fill(256, 2)}).then((e) => e.id)`);
  await evaluate(`${P}.putSave("${oldRom}", new Uint8Array([1]).buffer)`);
  const two = await evaluate(`${P}.createSave("${oldRom}", "Two", new Uint8Array([2,2]).buffer)`);
  await evaluate(`${P}.setActiveSave("${oldRom}", "${two.saveId}")`);
  await evaluate(`${P}.putSave("${newRom}", new Uint8Array([3,3,3]).buffer)`);
  check("adding the same game again keeps its pick", await evaluate(`${P}.addRom("Old.gba", ${fill(256, 1)}).then((e) => e.activeSave === "${two.saveId}")`));
  // Everything of the two games, and an update that fails at its last write.
  const rows = `new Promise((res) => { const r = indexedDB.open("pipit"); r.onsuccess = () => { const names = ["roms", "romData", "saveFiles"]; const t = r.result.transaction(names); const all = names.map((n) => t.objectStore(n).getAll()); t.oncomplete = () => { r.result.close(); res(JSON.stringify(all.map((a) => a.result), (_, v) => (v instanceof ArrayBuffer ? Array.from(new Uint8Array(v)) : v))); }; }; })`;
  const untouched = await evaluate(rows);
  const failed = await evaluate(`(async () => { const { put } = IDBObjectStore.prototype; IDBObjectStore.prototype.put = function (...args) { if (this.name === "roms") throw new Error("no room"); return put.apply(this, args); }; try { await ${P}.replaceRom("${oldRom}", "${newRom}"); return "no error"; } catch (error) { return error.message; } finally { IDBObjectStore.prototype.put = put; } })()`);
  check("an update that fails says so and changes nothing", failed === "no room" && (await evaluate(rows)) === untouched, failed);
  // A write the browser accepts and then fails (here a key added twice): the
  // reason reaches the caller, and the player who adds a game, not "null".
  const refusal = await evaluate(`(async () => {
    const { put } = IDBObjectStore.prototype;
    IDBObjectStore.prototype.put = function (...args) { const r = put.apply(this, args); return this.name === "romData" ? this.add(...args) : r; };
    try {
      const thrown = await ${P}.addRom("Refused.gba", ${fill(256, 9)}).then(() => "no error", (error) => error?.message ?? String(error));
      const input = document.querySelector('input[type=file][accept*=".gba"]');
      const files = new DataTransfer();
      files.items.add(new File([${fill(256, 9)}], "Refused.gba"));
      input.files = files.files;
      input.dispatchEvent(new Event("change"));
      const shown = input.closest(".tab-panel").querySelector('[data-error="add-rom"]');
      for (let i = 0; i < 50 && !shown.textContent; i++) await new Promise((r) => setTimeout(r, 100));
      return { thrown, shown: shown.textContent };
    } finally { IDBObjectStore.prototype.put = put; }
  })()`);
  const isReason = (text) => !!text && !["null", "undefined", "no error"].includes(text);
  check("a write that fails in the browser gives its reason", isReason(refusal.thrown), refusal.thrown);
  check("the player adding a game is shown that reason", isReason(refusal.shown) && refusal.shown === refusal.thrown, refusal.shown);
  check("and nothing of that game is stored", (await evaluate(rows)) === untouched);
  await evaluate(`${P}.replaceRom("${oldRom}", "${newRom}")`);
  const moved = await evaluate(`${P}.listSaves("${newRom}")`);
  check("updating a game carries all its saves (and keeps the new one's)", moved.length === 3 && moved.map((s) => s.size).sort().join() === "1,2,3", JSON.stringify(moved));
  check("updating a game carries the pick", (await evaluate(`${P}.getSave("${newRom}").then((b) => new Uint8Array(b).join())`)) === "2,2");
  check("the old game has no saves left", (await evaluate(`${P}.listSaves("${oldRom}").then((l) => l.length)`)) === 0);
  await evaluate(`${P}.deleteRom("${newRom}")`);
  check("deleting a game drops all its saves", (await evaluate(`${P}.listSaves("${newRom}").then((l) => l.length)`)) === 0);
  await evaluate(`${P}.deleteRom("aaaa")`);
  const backupGone = await evaluate(`new Promise((res) => { const r = indexedDB.open("pipit"); r.onsuccess = () => { const g = r.result.transaction("saves").objectStore("saves").get("aaaa"); g.onsuccess = () => { res(g.result === undefined); r.result.close(); }; }; })`);
  check("deleting a game drops its backup row too", backupGone);
}

// 2. The save list on the game cards: fold, pick, add, rename, delete with a
// confirmation, import and export, by keyboard and at phone width (points 2 and 3).
async function saveList() {
  part = "list";
  const origin = await freshOrigin();
  const savFile = join(out, "import-test.sav");
  writeFileSync(savFile, Buffer.from([0xde, 0xad, 0xbe, 0xef, 1, 2, 3]));
  const exports = join(out, "list-export");
  mkdirSync(exports);
  const key = async (code, k, keyCode, text) => {
    await main.send("Input.dispatchKeyEvent", { type: "keyDown", code, key: k, windowsVirtualKeyCode: keyCode, text });
    await main.send("Input.dispatchKeyEvent", { type: "keyUp", code, key: k, windowsVirtualKeyCode: keyCode });
  };
  // A real mouse click (user activation, which file choosers need) at the element's middle.
  const mouse = async (expression) => {
    const box = await evaluate(`(() => { const el = ${expression}; el.scrollIntoView({ block: "center" }); const r = el.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
    for (const type of ["mousePressed", "mouseReleased"]) await main.send("Input.dispatchMouseEvent", { type, x: box.x, y: box.y, button: "left", clickCount: 1 });
  };
  const shot = async (name) => {
    const { data } = await main.send("Page.captureScreenshot", { format: "png", captureBeyondViewport: true });
    writeFileSync(join(out, name), Buffer.from(data, "base64"));
  };
  const settle = () => sleep(250);
  const card = (name) => `document.querySelector('.rom-list .rom:has([aria-label="Saves of ${name}"])')`;
  const names = (name) => evaluate(`Array.from(${card(name)}.querySelectorAll('.save-name, .save-rename input')).map((n) => n.value ?? n.textContent).join('|')`);
  const chooseFile = async (button) => {
    events.length = 0;
    await mouse(button);
    const chooser = await nextEvent("Page.fileChooserOpened", 25);
    if (chooser) await main.send("DOM.setFileInputFiles", { files: [savFile], backendNodeId: chooser.params.backendNodeId });
    await sleep(600);
    return !!chooser;
  };

  await main.send("Page.navigate", { url: `${origin}/` });
  await appReady();
  // Three games: one with no save, one with one, one with three (the second picked).
  await evaluate(`${P}.addRom("No Save Yet.gba", ${fill(512, 3)})`);
  const one = await evaluate(`${P}.addRom("One Save.gba", ${fill(512, 4)}).then((e) => e.id)`);
  const many = await evaluate(`${P}.addRom("Pokemon Emerald Nuzlocke with a long name.gba", ${fill(512, 5)}).then((e) => e.id)`);
  await evaluate(`${P}.putSave("${one}", new Uint8Array(32768).buffer)`);
  await evaluate(`${P}.putSave("${many}", ${fill(131072, 1)})`);
  const second = await evaluate(`${P}.createSave("${many}", "Nuzlocke run", ${fill(131072, 2)}).then((s) => s.saveId)`);
  await evaluate(`${P}.createSave("${many}", "Empty slot")`);
  await evaluate(`${P}.setActiveSave("${many}", "${second}")`);
  await evaluate(`${P}.refreshLibrary()`);
  await settle();

  check("every game card has a fold control, folded", (await evaluate(`Array.from(document.querySelectorAll('.rom-list[data-system=gba] .save-list-toggle')).map((t) => t.getAttribute('aria-expanded')).join()`)) === "false,false,false");
  check("folded cards show no list", await evaluate(`Array.from(document.querySelectorAll('.rom-list[data-system=gba] .save-list')).every((p) => p.offsetParent === null)`));
  await shot("desktop-folded.png");

  const name = "Pokemon Emerald Nuzlocke with a long name";
  await evaluate(`${card(name)}.querySelector('.save-list-toggle').focus()`);
  await key("Enter", "Enter", 13, "\r");
  await settle();
  check("Enter on the fold control unfolds it", (await evaluate(`${card(name)}.querySelector('.save-list-toggle').getAttribute('aria-expanded')`)) === "true");
  check("it lists the three saves in order", (await names(name)) === "Save 1|Nuzlocke run|Empty slot", await names(name));
  check("the picked one is marked", (await evaluate(`Array.from(${card(name)}.querySelectorAll('.save-pick')).map((b) => b.getAttribute('aria-pressed')).join()`)) === "false,true,false");
  const details = await evaluate(`Array.from(${card(name)}.querySelectorAll('.save-detail')).map((d) => d.textContent).join('|')`);
  check("each save shows when, size and the pick", /^Saved .+ · 128 KB\|Saved .+ · 128 KB · Picked\|Empty$/.test(details), details);
  check("an empty save offers no export", await evaluate(`${card(name)}.querySelectorAll('.save-item')[2].querySelector('[data-action=export]') === null`));
  await evaluate(`${card("One Save")}.querySelector('.save-list-toggle').click()`);
  await evaluate(`${card("No Save Yet")}.querySelector('.save-list-toggle').click()`);
  await settle();
  check("a game without saves says so", (await evaluate(`${card("No Save Yet")}.querySelector('.save-list-empty').textContent`)).startsWith("No save yet"));
  await shot("desktop-open.png");

  await evaluate(`${card(name)}.querySelector('.save-list-toggle').focus()`);
  const order = [];
  for (let i = 0; i < 3; i++) {
    await key("Tab", "Tab", 9);
    order.push(await evaluate(`(document.activeElement.dataset.action ?? document.activeElement.className) + '@' + (document.activeElement.closest('[data-save]') ? Array.from(document.activeElement.closest('.save-list-items').children).indexOf(document.activeElement.closest('[data-save]')) : '-')`));
  }
  check("Tab walks from the fold control into the list", order[0] === "btn btn-icon rom-delete@-" && order[1] === "pick@0" && order[2] === "rename@0", order.join(" "));

  await evaluate(`${card(name)}.querySelector('[data-action=pick]').focus()`);
  await key("Space", " ", 32, " ");
  await settle();
  check("Space picks a save", (await evaluate(`${P}.listSaves("${many}").then((l) => l.findIndex((s) => s.active))`)) === 0);
  check("the focus stays on the picked row", (await evaluate(`document.activeElement.closest('.save-item')?.classList.contains('picked')`)) === true);

  await evaluate(`${card(name)}.querySelector('[data-action=add]').click()`);
  await settle();
  check("add opens the new save's name for editing", (await evaluate(`document.activeElement.matches('.save-rename input') && document.activeElement.value`)) === "Save 4");
  await evaluate(`document.activeElement.select()`);
  await main.send("Input.insertText", { text: "Randomizer" });
  await key("Enter", "Enter", 13, "\r");
  await settle();
  check("the new save is named", (await names(name)) === "Save 1|Nuzlocke run|Empty slot|Randomizer", await names(name));
  await evaluate(`document.activeElement.click()`);
  await settle();
  await main.send("Input.insertText", { text: "Throwaway" });
  await key("Escape", "Escape", 27);
  await settle();
  check("Escape drops a rename", (await names(name)).endsWith("|Randomizer"), await names(name));

  await evaluate(`${card(name)}.querySelectorAll('[data-action=delete]')[2].click()`);
  await settle();
  check("delete asks first", (await evaluate(`!document.querySelector('.confirm-dialog').closest('.modal-backdrop').classList.contains('hidden') && document.querySelector('#confirm-title').textContent`)) === "Delete Empty slot?");
  await shot("desktop-confirm.png");
  await evaluate(`document.querySelector('.confirm-dialog [data-action=cancel]').click()`);
  await settle();
  check("Keep it keeps it", (await names(name)).includes("Empty slot"));
  await evaluate(`${card(name)}.querySelectorAll('[data-action=delete]')[2].click()`);
  await settle();
  await evaluate(`document.querySelector('.confirm-dialog [data-action=confirm]').click()`);
  await settle();
  check("Delete deletes it", (await names(name)) === "Save 1|Nuzlocke run|Randomizer", await names(name));

  await main.send("Page.setInterceptFileChooserDialog", { enabled: true });
  check("import opens a file chooser", await chooseFile(`${card(name)}.querySelectorAll('.save-item')[2].querySelector('[data-action=import]')`));
  const randomizer = await evaluate(`${P}.listSaves("${many}").then((l) => l[2].saveId)`);
  check("an import into an empty save goes into that save only", (await evaluate(`${P}.getSaveFile("${many}", "${randomizer}").then((f) => new Uint8Array(f.data).join())`)) === "222,173,190,239,1,2,3");
  check("the other saves are untouched", (await evaluate(`${P}.listSaves("${many}").then((l) => l.map((s) => s.size).join())`)) === "131072,131072,7");
  await chooseFile(`${card(name)}.querySelectorAll('.save-item')[1].querySelector('[data-action=import]')`);
  check("an import over a save asks first", (await evaluate(`document.querySelector('#confirm-title').textContent`)) === "Replace Nuzlocke run?");
  await evaluate(`document.querySelector('.confirm-dialog [data-action=cancel]').click()`);
  await sleep(300);
  check("Keep it leaves the save", (await evaluate(`${P}.getSaveFile("${many}", "${second}").then((f) => f.data.byteLength)`)) === 131072);
  await main.send("Page.setInterceptFileChooserDialog", { enabled: false });

  await main.send("Page.setDownloadBehavior", { behavior: "allow", downloadPath: exports });
  await mouse(`${card(name)}.querySelectorAll('.save-item')[1].querySelector('[data-action=export]')`);
  const exported = join(exports, `${name} - Nuzlocke run.sav`);
  for (let i = 0; i < 30 && !existsSync(exported); i++) await sleep(100);
  check("export downloads a .sav named after the game and the save", existsSync(exported) && readFileSync(exported).length === 131072, readdirSync(exports).join());
  check("clicks in the list do not start the game", await evaluate(`document.querySelector('.library').offsetParent !== null`));

  await main.send("Emulation.setDeviceMetricsOverride", { width: 360, height: 800, deviceScaleFactor: 2, mobile: true });
  await sleep(500);
  const overflow = await evaluate(`Array.from(document.querySelectorAll('.rom-list[data-system=gba] *')).filter((el) => el.offsetParent && el.getBoundingClientRect().right > document.documentElement.clientWidth + 0.5).map((el) => el.className || el.tagName).slice(0, 5)`);
  check("nothing sticks out at 360 px", overflow.length === 0, overflow.join(", "));
  check("no sideways scroll at 360 px", await evaluate(`document.documentElement.scrollWidth <= 360`));
  const small = await evaluate(`Array.from(document.querySelectorAll('.save-list button')).filter((b) => b.offsetParent).map((b) => b.getBoundingClientRect()).filter((r) => r.height < 40).length`);
  check("touch targets are at least 40 px tall", small === 0, `${small} smaller`);
  await shot("phone-open.png");
  await main.send("Emulation.clearDeviceMetricsOverride");
}

// 3. A game loads its picked save and writes back to that one only: the
// periodic write-back, the in-game menu's import and export, hosting a link
// session (point 4). gba-tests' SRAM and Flash ROMs write their save memory
// when it starts out blank (0xFF) and leave any other contents alone.
async function loadAndWriteBack() {
  part = "load";
  const sramRom = join(roms, "gba-tests", "save", "sram.gba");
  const flashRom = join(roms, "gba-tests", "save", "flash64.gba");
  if (!existsSync(sramRom) || !existsSync(flashRom)) {
    check("gba-tests' save ROMs are present (scripts/fetch-test-roms.sh)", false, roms);
    return;
  }
  const origin = await freshOrigin();
  const exports = join(out, "menu-export");
  mkdirSync(exports);
  const romBytes = (path) => `Uint8Array.from(atob("${readFileSync(path).toString("base64")}"), (c) => c.charCodeAt(0)).buffer`;
  const fileHash = (romId, saveId) => evaluate(`${P}.getSaveFile("${romId}", "${saveId}").then((f) => (${hash})(f && f.data))`);
  // First (P) and imported (Q) start with a byte other than 0xFF, so the ROMs
  // change nothing in them; H, 16 KB, tells the hosted save apart by its size.
  const Pat = pattern(32768, 31, 7);
  const Q = pattern(32768, 13, 0x5a);
  const H = pattern(16384, 17, 3);
  const FF = fill(32768, 255);
  const play = async (entry, saveId) => {
    await evaluate(`${P}.refreshLibrary().then(() => true)`);
    await evaluate(`(() => { const name = Array.from(document.querySelectorAll(".rom-name")).find((n) => n.textContent === ${JSON.stringify(entry.name)}); name.closest(".rom-main").click(); return true; })()`);
    await waitFor(`(() => { const s = ${P}.playingSave(); return !!s && s.romId === "${entry.id}" && ${saveId ? `s.saveId === "${saveId}"` : "true"} && !document.querySelector(".player").classList.contains("hidden"); })()`, `${entry.name} to start`);
  };
  const back = async () => {
    await evaluate(`document.querySelector('.player [data-action="back"]').click(); true`);
    await sleep(1500); // the worker sends the last save, which is written half a second later
  };

  await main.send("Page.navigate", { url: `${origin}/?link=local` });
  await appReady();
  const sram = await evaluate(`${P}.addRom("sram.gba", ${romBytes(sramRom)})`);
  const flash = await evaluate(`${P}.addRom("flash64.gba", ${romBytes(flashRom)})`);
  const expectP = await evaluate(`(${hash})(${Pat})`);
  const expectQ = await evaluate(`(${hash})(${Q})`);
  const expectFF = await evaluate(`(${hash})(${FF})`);

  const first = await evaluate(`${P}.createSave("${sram.id}", "First", ${Pat})`);
  const second = await evaluate(`${P}.createSave("${sram.id}", "Second", ${FF})`);
  await evaluate(`${P}.setActiveSave("${sram.id}", "${second.saveId}")`);
  await play(sram, second.saveId);
  check("the game starts on the picked (second) save", true);
  await sleep(3000);
  const inGame = await evaluate(`${P}.save().then(${hash})`);
  await back();
  const afterRun = await fileHash(sram.id, second.saveId);
  check("the first save is byte-identical", (await fileHash(sram.id, first.saveId)) === expectP);
  check("the picked save took the game's writes", afterRun !== expectFF && afterRun === inGame, `${afterRun} vs blank ${expectFF}, in game ${inGame}`);
  check("no other save was started", (await evaluate(`${P}.listSaves("${sram.id}").then((l) => l.length)`)) === 2);

  const before = (await evaluate(`${P}.listSaves("${sram.id}")`)).find((s) => s.saveId === second.saveId).updatedAt;
  await play(sram, second.saveId);
  await evaluate(`${P}.setActiveSave("${sram.id}", "${first.saveId}")`);
  await sleep(1500);
  check("a pick made mid-game does not move the running game", (await evaluate(`${P}.playingSave().saveId`)) === second.saveId);
  await back();
  const afterPick = (await evaluate(`${P}.listSaves("${sram.id}")`)).find((s) => s.saveId === second.saveId);
  check("its writes still went to the save it started with", afterPick.updatedAt > before && (await fileHash(sram.id, second.saveId)) === afterRun);
  check("the newly picked save is untouched", (await fileHash(sram.id, first.saveId)) === expectP);
  await play(sram, first.saveId);
  await sleep(1500);
  await back();
  check("the next start loads the newly picked save", (await fileHash(sram.id, first.saveId)) === expectP && (await fileHash(sram.id, second.saveId)) === afterRun);
  await evaluate(`${P}.setActiveSave("${sram.id}", "${second.saveId}")`);

  await play(sram, second.saveId);
  await sleep(1000);
  const qFile = join(out, "menu-import.sav");
  writeFileSync(qFile, Buffer.from(await evaluate(`Array.from(new Uint8Array(${Q}))`)));
  await main.send("Page.setInterceptFileChooserDialog", { enabled: true });
  events.length = 0;
  await evaluate(`document.querySelector('[data-action="menu"]').click(); document.querySelector('[data-action="import"]').click(); true`);
  const chooser = await nextEvent("Page.fileChooserOpened");
  if (!chooser) throw new Error("the menu's import opened no file chooser");
  await main.send("DOM.setFileInputFiles", { backendNodeId: chooser.params.backendNodeId, files: [qFile] });
  await main.send("Page.setInterceptFileChooserDialog", { enabled: false });
  await sleep(2500);
  check("the game restarts on the same save after a menu import", (await evaluate(`${P}.playingSave().saveId`)) === second.saveId);
  await main.send("Page.setDownloadBehavior", { behavior: "allow", downloadPath: exports });
  await evaluate(`document.querySelector('[data-action="menu"]').click(); document.querySelector('[data-action="export"]').click(); true`);
  await sleep(1500);
  const exported = readdirSync(exports).filter((f) => f.endsWith(".sav"));
  const exportedHash = exported.length ? await evaluate(`(${hash})(Uint8Array.from([${[...readFileSync(join(exports, exported[0]))].join(",")}]).buffer)`) : null;
  check("the menu's export is the running game's save", exportedHash === expectQ, `${exported.join()} ${exportedHash}`);
  await back();
  check("the menu import went into the picked save", (await fileHash(sram.id, second.saveId)) === expectQ);
  check("the menu import left the first save alone", (await fileHash(sram.id, first.saveId)) === expectP);

  await evaluate(`${P}.putSaveFile("${sram.id}", "${first.saveId}", ${H})`);
  const expectH = await evaluate(`(${hash})(${H})`);
  await play(sram, second.saveId);
  await evaluate(`document.querySelector('[data-action="menu"]').click(); document.querySelector('[data-action="link"]').click(); true`);
  await sleep(300);
  await evaluate(`document.querySelector('[data-action="host"]').click(); true`);
  await waitFor(`${P}.linkLog().includes("hosting:")`, "hosting");
  const hosting = (await evaluate(`${P}.linkLog()`)).split("\n").find((l) => l.includes("hosting:"));
  check("hosting a link session sends the picked save", hosting.includes("save 32768 bytes"), hosting);
  await evaluate(`document.querySelector('.modal-backdrop:not(.hidden) [data-action="cancel"], .modal-backdrop:not(.hidden) [data-action="close"]')?.click(); true`);
  await sleep(300);
  await back();
  check("hosting left the first save as it was", (await fileHash(sram.id, first.saveId)) === expectH);
  const secondNow = await fileHash(sram.id, second.saveId);

  await play(flash, null);
  await sleep(3000);
  await back();
  const flashSaves = await evaluate(`${P}.listSaves("${flash.id}")`);
  check("a game's first writes start one save, picked", flashSaves.length === 1 && flashSaves[0].name === "Save 1" && flashSaves[0].active && flashSaves[0].size > 0, JSON.stringify(flashSaves));

  const third = await evaluate(`${P}.createSave("${sram.id}", "Third", ${FF})`);
  await evaluate(`${P}.setActiveSave("${sram.id}", "${third.saveId}")`);
  await play(sram, third.saveId);
  await sleep(1500);
  await evaluate(`${P}.deleteSave("${sram.id}", "${third.saveId}")`);
  await back();
  const after = await evaluate(`${P}.listSaves("${sram.id}")`);
  const kept = after.find((s) => s.saveId !== first.saveId && s.saveId !== second.saveId);
  check("a save deleted mid-game is kept as a new save", after.length === 3 && !!kept && (await fileHash(sram.id, kept.saveId)) === afterRun, JSON.stringify(after.map((s) => s.name)));
  check("the other saves stay untouched", (await fileHash(sram.id, second.saveId)) === secondNow && (await fileHash(sram.id, first.saveId)) === expectH);
}

// 4. Sending a game carries its picked save, named; the receiver keeps it as a
// new save (picked) or writes it into its own picked save, touching no other
// (point 5). Two windows on one origin share one library; local link.
async function sending() {
  part = "send";
  const origin = await freshOrigin();
  const url = `${origin}/?link=local`;
  await main.send("Page.navigate", { url });
  const win = await browser.newWindow(url);
  const A = main;
  const B = { send: win.send, evaluate: undefined };
  B.evaluate = evaluator(B);
  const dialog = "document.querySelector('.transfer-dialog')";
  const item = (name) => `Array.from(document.querySelectorAll('.rom')).find((li) => li.querySelector('.rom-name')?.textContent === ${JSON.stringify(name)})`;
  const saves = (w, id) => w.evaluate(`${P}.listSaves(${JSON.stringify(id)})`);
  const dataOf = (w, id, saveId) => w.evaluate(`${P}.getSaveFile(${JSON.stringify(id)}, ${JSON.stringify(saveId)}).then((f) => (${hash})(f && f.data))`);

  // One transfer: `before(stage)` runs once the send dialog shows ("opened")
  // and once the sender has read its items ("started"); `receive` makes the
  // receiver's choices before it takes them, `taking` runs while it does.
  async function transfer(from, to, game, { before = async () => {}, receive = async () => {}, taking = async () => {} } = {}) {
    const result = {};
    await from.evaluate(`${P}.refreshLibrary().then(() => true)`);
    await from.evaluate(`(async () => { const main = ${item(game)}.querySelector('.rom-main'); const ev = (type) => main.dispatchEvent(new PointerEvent(type, { bubbles: true, button: 0, pointerId: 1, pointerType: 'touch', isPrimary: true })); ev('pointerdown'); await new Promise((r) => setTimeout(r, 800)); ev('pointerup'); main.click(); return true; })()`);
    await waitFor(`!${dialog}.closest('.modal-backdrop').classList.contains('hidden') && ${dialog}.querySelector('.transfer-save-info').textContent !== ''`, "the send dialog", from);
    result.sendInfo = await from.evaluate(`${dialog}.querySelector('.transfer-save-info').textContent`);
    result.sendChecked = await from.evaluate(`${dialog}.querySelector('[data-item=save]').checked`);
    await before("opened");
    await from.evaluate(`${dialog}.querySelector('[data-action=start]').click(); true`);
    await waitFor(`${dialog}.querySelector('.link-code').textContent.length === 8`, "the code", from);
    const code = await from.evaluate(`${dialog}.querySelector('.link-code').textContent`);
    await before("started");
    await to.evaluate(`${P}.refreshLibrary().then(() => { document.querySelector('[data-action=receive]').click(); return true; })`);
    await to.evaluate(`(() => { document.querySelector('.transfer-input').value = ${JSON.stringify(code)}; document.querySelector('[data-action=connect-form]').requestSubmit(); return true; })()`);
    await waitFor(`${dialog}.querySelector('.transfer-words').textContent !== '' && !${dialog}.querySelector('.transfer-decide').classList.contains('hidden')`, "the words", from);
    await from.evaluate(`${dialog}.querySelector('[data-action=accept]').click(); true`);
    await waitFor(`!${dialog}.querySelector('[data-step=offer]').classList.contains('hidden')`, "the offer", to);
    await receive();
    result.offer = await to.evaluate(`(() => { const d = ${dialog}; return { rom: Array.from(d.querySelectorAll('input[name=transfer-rom]')).map((i) => i.value + (i.checked ? '*' : '')), save: d.querySelector('[data-offer=save]')?.checked, saveLabel: d.querySelector('[data-offer=save]')?.nextElementSibling.textContent, where: Array.from(d.querySelectorAll('.transfer-save-where label, .transfer-save-where p')).map((e) => (e.querySelector('input')?.checked ? '* ' : '') + e.textContent) }; })()`);
    await to.evaluate(`${dialog}.querySelector('[data-action=receive]').click(); true`);
    await taking();
    await waitFor(`/Received|Nothing|damaged|went away|cancel|not/.test(${dialog}.querySelector('.transfer-status').textContent)`, "the end of the transfer", to);
    result.status = await to.evaluate(`${dialog}.querySelector('.transfer-status').textContent`);
    await sleep(500);
    for (const w of [from, to]) await w.evaluate(`${dialog}.querySelector('.transfer-done [data-action=close]').click(); true`).catch(() => {});
    return result;
  }

  try {
    await appReady(A);
    await appReady(B);
    const game = await A.evaluate(`(() => { const data = new Uint8Array(65536); for (let i = 0; i < data.length; i++) data[i] = (i * 7) & 255; data.set([83, 69, 78, 68, 0, 0, 0, 0, 0, 0, 0, 0], 0xa0); data.set([83, 69, 78, 68], 0xac); return ${P}.addRom('send.gba', data.buffer); })()`);
    const id = game.id;
    const h11 = await A.evaluate(`(${hash})(${fill(4096, 0x11)})`);
    const h22 = await A.evaluate(`(${hash})(${fill(4096, 0x22)})`);
    const s1 = await A.evaluate(`${P}.createSave("${id}", "Save 1", ${fill(4096, 0x11)})`);
    const s2 = await A.evaluate(`${P}.createSave("${id}", "Nuzlocke", ${fill(4096, 0x22)})`);
    await A.evaluate(`${P}.setActiveSave("${id}", "${s2.saveId}")`);

    // A → B: "Nuzlocke" goes even though "Save 1" is picked while the dialog is open.
    const one = await transfer(A, B, game.name, {
      before: async (stage) => {
        if (stage === "opened") await A.evaluate(`${P}.setActiveSave("${id}", "${s1.saveId}")`);
      },
    });
    check("A→B: the send dialog names the picked save", one.sendInfo.startsWith('"Nuzlocke"') && one.sendChecked, one.sendInfo);
    check("A→B: the offer names the sender's save", one.offer.save === true && one.offer.saveLabel.startsWith('Save "Nuzlocke" from'), one.offer.saveLabel);
    check("A→B: a new save is the default, the picked one offered too", one.offer.where.length === 2 && one.offer.where[0].startsWith("* Keep it as a new save") && one.offer.where[1].includes('your picked save "Save 1"'), JSON.stringify(one.offer.where));
    let list = await saves(B, id);
    const received = list.find((s) => s.name === "Nuzlocke (received)");
    check("A→B: kept as a new save named after the sender's, picked", list.length === 3 && !!received && received.active, JSON.stringify(list.map((s) => `${s.name}${s.active ? "*" : ""}`)));
    check("A→B: it holds the sent bytes", (await dataOf(B, id, received?.saveId)) === h22);
    check("A→B: the other saves are byte-identical", (await dataOf(B, id, s1.saveId)) === h11 && (await dataOf(B, id, s2.saveId)) === h22);
    check("A→B: the receiver says where it went", one.status.includes('as "Nuzlocke (received)"'), one.status);

    // B → A: B's picked "Save 1" goes; A writes it into its own picked save.
    await B.evaluate(`${P}.setActiveSave("${id}", "${s1.saveId}")`);
    const two = await transfer(B, A, game.name, {
      before: async (stage) => {
        if (stage === "started") await A.evaluate(`${P}.setActiveSave("${id}", "${s2.saveId}")`);
      },
      receive: async () => {
        await A.evaluate(`(() => { ${dialog}.querySelector('input[name=transfer-save][value=into]').click(); return true; })()`);
      },
    });
    check("B→A: the send dialog names the picked save", two.sendInfo.startsWith('"Save 1"'), two.sendInfo);
    check("B→A: writing into the picked save is offered and chosen", two.offer.where.some((w) => w.startsWith('* Write it into your picked save "Nuzlocke"')), JSON.stringify(two.offer.where));
    list = await saves(A, id);
    check("B→A: no save was added", list.length === 3, JSON.stringify(list.map((s) => s.name)));
    check("B→A: the picked save now holds the sent bytes", (await dataOf(A, id, s2.saveId)) === h11 && list.find((s) => s.saveId === s2.saveId).active);
    check("B→A: the other saves are byte-identical", (await dataOf(A, id, s1.saveId)) === h11 && (await dataOf(A, id, received.saveId)) === h22);
    check("B→A: the receiver says where it went", two.status.includes('into "Nuzlocke"'), two.status);

    // The sender notes the transfer on the entry (`updateRom`) while the receiver
    // stores the save and picks it. The receiver waits for the sender's read, so
    // its pick always lands in the sender's gap.
    const stored = `/^Received/.test(${dialog}.querySelector('.transfer-status').textContent)`;
    const held = await A.evaluate(`${P}.addRom("held.gba", ${madeUpRom([[0xa0, "HELD"], [0xac, "HELD"]])})`);
    await A.evaluate(`${P}.createSave("${held.id}", "Save 1", ${fill(4096, 0x11)})`);
    const nuzlocke = await A.evaluate(`${P}.createSave("${held.id}", "Nuzlocke", ${fill(4096, 0x22)})`);
    await A.evaluate(`${P}.setActiveSave("${held.id}", "${nuzlocke.saveId}")`);
    let how;
    await transfer(A, B, held.name, {
      before: async (stage) => {
        if (stage === "started") await holdReads(A, held.id);
      },
      receive: () => holdReads(B, held.id, { stores: "roms,saveFiles" }),
      taking: async () => {
        how = await changeInGap(A, async () => {
          await releaseReads(B);
          await waitFor(stored, "the save to be stored", B);
        });
      },
    });
    list = await saves(B, held.id);
    check("updateRom: a sender noting the transfer keeps the receiver's pick", list.length === 3 && !!list.find((s) => s.name === "Nuzlocke (received)")?.active, `${how}: ${JSON.stringify(list.map((s) => `${s.name}${s.active ? "*" : ""}`))}`);
    await transfer(A, B, held.name, {
      before: async (stage) => {
        if (stage === "started") await holdReads(A, held.id);
      },
      taking: async () => {
        await waitFor(stored, "the save to be stored", B);
        how = await changeInGap(A, () => B.evaluate(`${P}.deleteRom("${held.id}").then(() => true)`));
      },
    });
    const gone = await B.evaluate(`${P}.listRoms().then((l) => !l.some((e) => e.id === "${held.id}"))`);
    check("updateRom: a sender noting the transfer does not bring back a deleted game", gone, how);
    await B.evaluate(`${P}.deleteRom("${held.id}").then(() => true)`);

    // An older sender (no save names; simulated by dropping the name from the
    // offer) to a receiver that removed the game: back with "Received save".
    await A.evaluate(`${P}.setActiveSave("${id}", "${received.saveId}")`);
    const three = await transfer(A, B, game.name, {
      before: async (stage) => {
        if (stage === "opened") {
          await A.evaluate(`(() => { const plain = JSON.stringify; JSON.stringify = (value, ...rest) => { if (value && value.kind === "offer" && value.offer.save) { const { name, ...save } = value.offer.save; value = { ...value, offer: { ...value.offer, save } }; } return plain(value, ...rest); }; return true; })()`);
        }
        if (stage === "started") await B.evaluate(`${P}.deleteRom("${id}").then(() => true)`);
      },
    });
    check("older sender: the offer shows no name", /^Save from /.test(three.offer.saveLabel), three.offer.saveLabel);
    check("older sender: the game is added back", three.offer.rom.join() === "add*,skip", three.offer.rom.join());
    list = await saves(B, id);
    check("older sender: one save, 'Received save', picked", list.length === 1 && list[0].name === "Received save" && list[0].active, JSON.stringify(list));
    check("older sender: it holds the sent bytes", (await dataOf(B, id, list[0]?.saveId)) === h22);
  } finally {
    await win.closeWindow().catch(() => {});
  }
}

// 5. A library from before games had a `header` gets each game's name and
// number from its stored ROM, and nothing else in the database changes.
async function identity() {
  part = "identity";
  const origin = await freshOrigin();
  await main.send("Page.navigate", { url: `${origin}/blank.html` });
  await sleep(800);
  const GBC = madeUpRom([[0xa0, [7, 8, 9]], [0x134, "TEST_QUESTSABCE"], [0x143, [0x80]], [0x14b, [0x33]]]);
  const GBA = madeUpRom([[0xa0, "MADE UP GAMEABCE"]]);
  const NDS = madeUpRom([[0, "HOMEBREW"], [12, "####"]]);
  await evaluate(`new Promise((resolve, reject) => {
    const r = indexedDB.open("pipit", 4);
    r.onupgradeneeded = () => { for (const [n, k] of [["roms","id"],["romData","id"],["saves","id"],["settings","key"],["states","key"],["programs","id"],["saveFiles","key"]]) r.result.createObjectStore(n, { keyPath: k }); };
    r.onsuccess = () => {
      const db = r.result, t = db.transaction(["roms","romData","saveFiles","states","settings"], "readwrite");
      const entry = (id, system, more) => t.objectStore("roms").put({ id, name: "File " + id, ...(system ? { system } : {}), title: "old title " + id, gameCode: "OLD" + id, size: 32768, addedAt: 1, lastPlayed: 2, savedAt: 3, transferredAt: 4, activeSave: "two", ...more });
      entry("c", "gbc"); entry("d", "nds", { slot2: "empty", saveType: "flash2m" });
      entry("a"); // from before the Game Boy core: no console
      entry("x", "gbc"); // its ROM is gone
      for (const [id, data] of [["c", ${GBC}], ["d", ${NDS}], ["a", ${GBA}]]) {
        t.objectStore("romData").put({ id, data });
        for (const [saveId, byte] of [["one", 1], ["two", 2]]) t.objectStore("saveFiles").put({ key: id + ":" + saveId, romId: id, saveId, name: saveId, data: ${fill(64, 0)}.slice(byte), createdAt: byte, updatedAt: byte });
        t.objectStore("states").put({ key: id + ":0", romId: id, slot: 0, data: ${fill(32, 9)}, savedAt: 5 });
      }
      t.objectStore("settings").put({ key: "settings", value: { volume: 0.25 } });
      t.oncomplete = () => { db.close(); resolve(true); };
      t.onerror = () => reject(t.error);
    };
    r.onerror = () => reject(r.error);
  })`);
  /** Every row of the stores, buffers as hashes; library entries without `header`, which is apart. */
  const dump = `new Promise((resolve) => { const r = indexedDB.open("pipit"); r.onsuccess = async () => {
    const db = r.result, rows = {};
    for (const store of ["roms", "romData", "saveFiles", "states", "settings"]) rows[store] = await new Promise((res) => { const g = db.transaction(store).objectStore(store).getAll(); g.onsuccess = () => res(g.result); });
    db.close();
    const headers = Object.fromEntries(rows.roms.map((e) => [e.id, e.header ?? null]));
    for (const e of rows.roms) delete e.header;
    resolve({ headers, rest: JSON.stringify(rows, (_key, v) => v instanceof ArrayBuffer ? (${hash})(v) : v) });
  }; })`;
  const before = await evaluate(dump);
  check("seeded an older library", Object.values(before.headers).every((h) => h === null) && Object.keys(before.headers).length === 4);
  await main.send("Page.navigate", { url: `${origin}/` });
  await appReady();
  await waitFor(`document.querySelectorAll('.rom').length === 4`, "the library");
  const after = await evaluate(dump);
  const is = (header, name, number) => header?.rev === 1 && header.name === name && header.number === number;
  check("a Game Boy Color game is corrected", is(after.headers.c, "TEST_QUESTS", "ABCE"), JSON.stringify(after.headers.c));
  check("an Advance game from before consoles were noted is corrected", is(after.headers.a, "MADE UP GAME", "ABCE"), JSON.stringify(after.headers.a));
  check("a DS homebrew game has a name and no number", is(after.headers.d, "HOMEBREW", ""), JSON.stringify(after.headers.d));
  check("a game whose ROM is gone is left as it was", after.headers.x === null);
  check("nothing else changed: entries, ROMs, saves, states, settings", after.rest === before.rest);
  const meta = (name) => evaluate(`Array.from(document.querySelectorAll('.rom')).find((li) => li.querySelector('.rom-name').textContent === ${JSON.stringify(name)}).querySelector('.rom-meta').textContent`);
  check("the first cards drawn show name and number", (await meta("File c")) === "TEST_QUESTS · ABCE · 0.0 MB", await meta("File c"));
  check("a card without a number leaves it out", (await meta("File d")) === "HOMEBREW · 0.0 MB", await meta("File d"));

  const added = await evaluate(`${P}.addRom("Some file.gb", ${madeUpRom([[0x134, "Homebrew"]])})`);
  check("a .gb file is filed under Color, named by its header", added.system === "gbc" && added.header.name === "Homebrew" && /^H-[0-9A-F]{2}$/.test(added.header.number), JSON.stringify(added));
  await evaluate(`${P}.replaceRom("c", "${added.id}")`);
  const updated = await evaluate(`${P}.listRoms().then((l) => l.find((e) => e.id === "${added.id}"))`);
  check("an updated game has the new build's name and number", updated.header.name === "Homebrew" && updated.header.number === added.header.number && updated.name === "File c", JSON.stringify(updated));
}

// 6. A game offered by another device finds an earlier build of itself in the
// library: by its header, or by the old title and code when an older Pipit
// sends it. Two windows share one library, so the sender's game is swapped for
// the receiver's once the sender has read it.
async function matching() {
  part = "match";
  const origin = await freshOrigin();
  const url = `${origin}/?link=local`;
  await main.send("Page.navigate", { url });
  const win = await browser.newWindow(url);
  const B = { send: win.send, evaluate: undefined };
  B.evaluate = evaluator(B);
  const dialog = "document.querySelector('.transfer-dialog')";
  const gameBoy = (name, build, junk) => madeUpRom([[0xa0, junk], [0x134, name], [0x143, [0x80]], [0x14c, [build]]]);

  /** Sends `sent` to a library holding only `held`; returns the ROM choices, and the entry after taking the default. */
  async function offerTo(sent, held, header) {
    await evaluate(`${P}.listRoms().then(async (l) => { for (const e of l) await ${P}.deleteRom(e.id); })`);
    const from = await evaluate(`${P}.addRom("Sent.gbc", ${sent})`);
    await evaluate(`(() => { window.plainStringify ??= JSON.stringify; JSON.stringify = (value, ...rest) => { if (value?.kind === "offer") { const { header, ...rom } = value.offer.rom; const sent = ${header}; value = { ...value, offer: { ...value.offer, rom: sent === undefined ? rom : { ...rom, header: sent } } }; } return window.plainStringify(value, ...rest); }; return true; })()`);
    await evaluate(`${P}.refreshLibrary().then(() => true)`);
    await evaluate(`(async () => { const main = document.querySelector('.rom-main'); const ev = (type) => main.dispatchEvent(new PointerEvent(type, { bubbles: true, button: 0, pointerId: 1, pointerType: 'touch', isPrimary: true })); ev('pointerdown'); await new Promise((r) => setTimeout(r, 800)); ev('pointerup'); return true; })()`);
    await waitFor(`!${dialog}.closest('.modal-backdrop').classList.contains('hidden')`, "the send dialog");
    await evaluate(`${dialog}.querySelector('[data-action=start]').click(); true`);
    await waitFor(`!${dialog}.querySelector('[data-step=code]').classList.contains('hidden')`, "the code");
    const code = await evaluate(`${dialog}.querySelector('.link-code').textContent`);
    await evaluate(`${P}.deleteRom("${from.id}")`);
    const own = await evaluate(`${P}.addRom("Held.gbc", ${held})`);
    await B.evaluate(`document.querySelector('[data-action=receive]').click(); document.querySelector('.transfer-input').value = ${JSON.stringify(code)}; document.querySelector('[data-action=connect-form]').requestSubmit(); true`);
    await waitFor(`!${dialog}.querySelector('[data-step=verify]').classList.contains('hidden')`, "the words");
    await evaluate(`${dialog}.querySelector('[data-action=accept]').click(); true`);
    await waitFor(`!${dialog}.querySelector('[data-step=offer]').classList.contains('hidden')`, "the offer", B);
    const choices = await B.evaluate(`Array.from(${dialog}.querySelectorAll('input[name=transfer-rom]')).map((i) => i.value + (i.checked ? '*' : '')).join()`);
    await B.evaluate(`${dialog}.querySelector('[data-action=receive]').click(); true`);
    await waitFor(`/^Received/.test(${dialog}.querySelector('.transfer-status').textContent)`, "the end of the transfer", B);
    await sleep(500);
    for (const w of [main, B]) await w.evaluate(`${dialog}.querySelector('.transfer-done [data-action=close]').click(); true`).catch(() => {});
    const entries = await evaluate(`${P}.listRoms()`);
    return { from, own, entries, matched: choices === `add,update:${own.id}*,skip`, apart: choices === "add*,skip", choices };
  }

  try {
    await appReady();
    await appReady(B);
    const one = await offerTo(gameBoy("SAME GAME", 2, [2, 2]), gameBoy("SAME GAME", 1, [1, 1]), "header");
    check("a new build of a Game Boy game is matched by its header", one.matched, one.choices);
    check("taking it keeps the entry's name and gives it the new build's number", one.entries.length === 1 && one.entries[0].name === "Held" && one.entries[0].header.number === one.from.header.number && one.from.header.number !== one.own.header.number, JSON.stringify(one.entries));
    const two = await offerTo(gameBoy("ONE GAME", 1, [5, 5]), gameBoy("OTHER GAME", 1, [5, 5]), "header");
    check("another game is not, whatever the old title and code say", two.apart && two.from.title === two.own.title, two.choices);
    const three = await offerTo(gameBoy("SAME GAME", 2, [5, 5]), gameBoy("SAME GAME", 1, [5, 5]), "undefined");
    check("an older sender's game is matched by the old title and code", three.matched, three.choices);
    const four = await offerTo(gameBoy("SAME GAME", 2, [2, 2]), gameBoy("SAME GAME", 1, [1, 1]), "undefined");
    check("an older sender's game with another title is not", four.apart, four.choices);
    const five = await offerTo(gameBoy("SAME GAME", 2, [5, 5]), gameBoy("SAME GAME", 1, [5, 5]), '{ name: 5 }');
    check("a malformed header counts as none", five.matched, five.choices);
  } finally {
    await win.closeWindow().catch(() => {});
  }
}

// 7. Two windows on one library: what one changes on an entry while the other is
// starting, adding again or updating that game stays (`updateRom` is in part 4).
async function twoWindows() {
  part = "two windows";
  const sramRom = join(roms, "gba-tests", "save", "sram.gba");
  if (!existsSync(sramRom)) {
    check("gba-tests' save ROMs are present (scripts/fetch-test-roms.sh)", false, roms);
    return;
  }
  const url = `${await freshOrigin()}/?link=local`;
  await main.send("Page.navigate", { url });
  const win = await browser.newWindow(url);
  const B = { send: win.send, evaluate: undefined };
  B.evaluate = evaluator(B);
  // A game with two saves, "One" picked. The bytes keep the ROM from writing its save.
  const add = async (name, rom) => {
    const { id } = await evaluate(`${P}.addRom("${name}.gba", ${rom})`);
    const one = await evaluate(`${P}.createSave("${id}", "One", ${pattern(32768, 31, 7)})`);
    const two = await evaluate(`${P}.createSave("${id}", "Two", ${pattern(32768, 13, 0x5a)})`);
    await evaluate(`${P}.setActiveSave("${id}", "${one.saveId}")`);
    return { id, name, two: two.saveId };
  };
  const pickTwo = (game) => () => B.evaluate(`${P}.setActiveSave("${game.id}", "${game.two}").then(() => true)`);
  const start = async (game) => {
    await evaluate(`${P}.refreshLibrary().then(() => true)`);
    await holdReads(main, game.id);
    await evaluate(`(() => { Array.from(document.querySelectorAll(".rom-name")).find((n) => n.textContent === "${game.name}").closest(".rom-main").click(); return true; })()`);
  };
  const back = async () => {
    await evaluate(`document.querySelector('.player [data-action="back"]').click(); true`);
    await sleep(1500); // the worker sends the last save, which is written half a second later
  };
  const pickOf = async (id) => (await B.evaluate(`${P}.listSaves("${id}")`)).map((s) => `${s.name}${s.active ? "*" : ""}`).join();
  // The same ROM with a byte more is another game.
  const sram = (extra) => `(() => { const a = atob("${readFileSync(sramRom).toString("base64")}"); return Uint8Array.from(a + "\\0".repeat(${extra}), (c) => c.charCodeAt(0)).buffer; })()`;

  try {
    await appReady();
    await appReady(B);
    const played = await add("played", sram(0));

    // The checks below mean nothing if the reads are not held, so that comes first.
    await holdReads(main, played.id);
    await evaluate(`(() => { window.probe = "waiting"; const r = indexedDB.open("pipit"); r.onsuccess = () => { const g = r.result.transaction("roms", "readonly").objectStore("roms").get("${played.id}"); g.onsuccess = () => { window.probe = g.result.name; r.result.close(); }; }; return true; })()`);
    await waitFor("window.readGap.held === 1", "the read to be held");
    await sleep(300);
    const during = await evaluate("window.probe");
    await releaseReads(main);
    check("a separate read of an entry is held until it is released", during === "waiting" && (await evaluate("window.probe")) === "played", during);

    await start(played);
    let how = await changeInGap(main, pickTwo(played));
    let picks = await pickOf(played.id);
    check("touchRom: starting a game keeps a pick made in the other window", picks === "One,Two*", `${how}: ${picks}`);
    await back();

    const removed = await add("removed", sram(1));
    await start(removed);
    how = await changeInGap(main, () => B.evaluate(`${P}.deleteRom("${removed.id}").then(() => true)`));
    const gone = await B.evaluate(`${P}.listRoms().then((l) => !l.some((e) => e.id === "${removed.id}"))`);
    check("touchRom: starting a game does not bring it back once the other window deleted it", gone, how);
    await back();

    const againRom = madeUpRom([[0xa0, "AGAIN"]]);
    const again = await add("again", againRom);
    await holdReads(main, again.id);
    await evaluate(`(() => { window.running = ${P}.addRom("again.gba", ${againRom}); return true; })()`);
    how = await changeInGap(main, pickTwo(again));
    await evaluate("window.running.then(() => true)");
    picks = await pickOf(again.id);
    check("addRom: adding a game again keeps a pick made in the other window", picks === "One,Two*", `${how}: ${picks}`);

    const older = await add("older", madeUpRom([[0xa0, "BUILD"], [0x200, [1]]]));
    const newer = await evaluate(`${P}.addRom("newer.gba", ${madeUpRom([[0xa0, "BUILD"], [0x200, [2]]])})`);
    await holdReads(main, older.id, { writeId: newer.id });
    await evaluate(`(() => { window.running = ${P}.replaceRom("${older.id}", "${newer.id}"); return true; })()`);
    // Once the update is stored whole, the old game is gone and a pick on it is refused, not lost.
    let refused = false;
    how = await changeInGap(main, async () => {
      refused = await B.evaluate(`${P}.setActiveSave("${older.id}", "${older.two}").then(() => false, () => true)`);
    });
    await evaluate("window.running.then(() => true)");
    picks = await pickOf(newer.id);
    check("replaceRom: updating a game carries a pick made in the other window", picks === (refused ? "One*,Two" : "One,Two*"), `${how}${refused ? ", refused" : ""}: ${picks}`);
  } finally {
    await win.closeWindow().catch(() => {});
  }
}

for (const run of [upgradeAndStorage, saveList, loadAndWriteBack, sending, identity, matching, twoWindows]) {
  try {
    await run();
  } catch (error) {
    check("ran to the end", false, error.message);
  }
}

part = "all";
const exceptions = browser.logs.filter((l) => l.startsWith("exception:"));
check("no page exceptions", exceptions.length === 0, exceptions.join(" | "));
console.log(failures ? `${failures} FAILED` : "ALL PASS");
console.log(`screenshots in ${out}`);
browser.close();
for (const server of servers) server.close();
process.exit(failures ? 1 : 0);
