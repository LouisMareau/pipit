#!/usr/bin/env node
// Browser check of the in-game settings panel, on a built web app: the gear on
// the player's top bar opens a panel holding the volume and the colours (LCD or
// Raw, with Strength under LCD), which have left the More menu; switching to Raw
// changes the drawn pixels and survives a reload; the panel closes by a second
// press, Escape and a press outside; DS games hide the colour rows; and in the
// landscape touch layout the panel opens inline in the menu drawer. Muted
// headless Chrome over the DevTools protocol.
//
//   node scripts/game-settings-web.mjs [web dir] [test roms dir]
//
// Defaults: build/web (npm run build in web/) and tests/roms (scripts/fetch-test-roms.sh,
// for gba-tests' ppu/shades.gba; a DS homebrew in roms/nds is used when present).
// Screenshots go to build/game-settings.

import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./lib/cdp.mjs";

const repo = resolve(fileURLToPath(new URL("..", import.meta.url)));
const [webArg, romsArg] = process.argv.slice(2);
const web = resolve(webArg ?? join(repo, "build", "web"));
const roms = resolve(romsArg ?? join(repo, "tests", "roms"));
const out = join(repo, "build", "game-settings");
if (!existsSync(join(web, "index.html"))) {
  console.error(`no built app in ${web}: run npm run build in web/ first`);
  process.exit(2);
}
const gbaRom = join(roms, "gba-tests", "ppu", "shades.gba");
if (!existsSync(gbaRom)) {
  console.error(`no ${gbaRom}: run scripts/fetch-test-roms.sh first`);
  process.exit(2);
}
const ndsRom = ["GodMode9i.nds", "WordleDS.nds"].map((f) => join(roms, "nds", f)).find(existsSync);
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json", ".webmanifest": "application/manifest+json", ".svg": "image/svg+xml", ".png": "image/png" };
const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  let file = join(web, path === "/" ? "index.html" : path);
  if (!existsSync(file) || statSync(file).isDirectory()) file = join(web, "index.html");
  res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" }).end(readFileSync(file));
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const origin = `http://127.0.0.1:${server.address().port}`;

const browser = await launch("about:blank", { width: 1000, height: 700, mute: true });
const send = (method, params = {}) => browser.send(method, params);

let failures = 0;
let part = "";
const check = (label, ok, detail = "") => {
  console.log(`${ok ? "PASS" : "FAIL"} [${part}] ${label}${detail ? `: ${detail}` : ""}`);
  if (!ok) failures++;
};

/** Runtime.evaluate, as if from a user gesture (the app starts audio on clicks). */
const evaluate = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
};
const waitFor = async (expression, label, tries = 75) => {
  for (let i = 0; i < tries; i++) {
    if (await evaluate(expression).catch(() => false)) return;
    await sleep(200);
  }
  throw new Error(`timed out waiting for ${label}`);
};
const appReady = () => waitFor("!!window.pipit && typeof window.pipit.playingSave === 'function'", "the app");
const shot = async (name) => {
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(out, name), Buffer.from(data, "base64"));
};
const key = async (code, keyCode) => {
  await send("Input.dispatchKeyEvent", { type: "keyDown", code, key: code, windowsVirtualKeyCode: keyCode });
  await send("Input.dispatchKeyEvent", { type: "keyUp", code, key: code, windowsVirtualKeyCode: keyCode });
};
/** The middle of an element, in page pixels. */
const centre = (expr) => evaluate(`(() => { const r = (${expr}).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
const click = async ([x, y]) => {
  for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  await sleep(150);
};
const tap = async ([x, y]) => {
  await send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
  await send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await sleep(200);
};

const P = "window.pipit";
const gear = `document.querySelector('.player [data-action="settings"]')`;
const shown = (sel) => `(() => { const e = document.querySelector(${JSON.stringify(sel)}); return !!e && e.getClientRects().length > 0; })()`;
const panelOpen = () => evaluate(shown(".game-settings"));
const expanded = () => evaluate(`${gear}.getAttribute("aria-expanded")`);
/** Sets a panel control the way a user does (a select fires change, a slider input). */
const setControl = (setting, value, event) =>
  evaluate(`(() => { const s = document.querySelector('.game-settings [data-setting="${setting}"]'); s.value = ${JSON.stringify(value)}; s.dispatchEvent(new Event("${event}", { bubbles: true })); return true; })()`);
/** The game screen's brightest channel value and a hash of its pixels. shades.gba
 * draws blue ramps; the LCD look dims their brightest blue below the raw value. */
const pixels = () =>
  evaluate(`(() => {
    const c = document.querySelector('.screen-box canvas');
    const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
    let max = 0, h = 5381;
    for (let i = 0; i < d.length; i += 4) { max = Math.max(max, d[i], d[i + 1], d[i + 2]); h = (h * 33 + d[i] + d[i + 1] * 7 + d[i + 2] * 13) >>> 0; }
    return { max, hash: h };
  })()`);
const romBytes = (path) => `Uint8Array.from(atob("${readFileSync(path).toString("base64")}"), (c) => c.charCodeAt(0)).buffer`;
const play = async (entry) => {
  await evaluate(`${P}.refreshLibrary().then(() => true)`);
  await evaluate(`(() => { const n = Array.from(document.querySelectorAll(".rom-name")).find((n) => n.textContent === ${JSON.stringify(entry.name)}); n.closest(".rom-main").click(); return true; })()`);
  await waitFor(`(() => { const s = ${P}.playingSave(); return !!s && s.romId === "${entry.id}" && !document.querySelector(".player").classList.contains("hidden"); })()`, `${entry.name} to start`);
  await sleep(1500); // a few frames on screen
};
const back = async () => {
  await evaluate(`document.querySelector('.player [data-action="back"]').click(); true`);
  await sleep(500);
};

let gba;
// The raw screen, to compare the next start's against.
let rawScreen;

// 1. The top bar: the gear, the panel's rows, the colours on screen, closing.
async function topBar() {
  part = "top bar";
  await send("Page.navigate", { url: `${origin}/` });
  await appReady();
  gba = await evaluate(`${P}.addRom("shades.gba", ${romBytes(gbaRom)})`);
  await play(gba);

  check("the gear is on the top bar, just before More", await evaluate(`(() => { const g = ${gear}; return !!g.closest(".toolbar .actions") && g.nextElementSibling?.dataset.action === "menu"; })()`));
  check("it is labelled Game settings", await evaluate(`${gear}.getAttribute("aria-label") === "Game settings" && ${gear}.title === "Game settings"`));
  check("the panel starts closed", !(await panelOpen()) && (await expanded()) === "false");

  await click(await centre(`document.querySelector('.toolbar [data-action="menu"]')`));
  const more = await evaluate(`Array.from(document.querySelectorAll('.menu [data-setting]')).map((e) => e.dataset.setting).join()`);
  check("the More menu no longer holds Volume, Colours or Strength", !/volume|colorCorrection|colorStrength/.test(more), more);
  check("the More menu keeps its other settings", /touchLayout/.test(more) && /alwaysShowTouch/.test(more), more);
  await key("Escape", 27);

  const at = await centre(gear);
  await click(at);
  check("the gear opens the panel", (await panelOpen()) && (await expanded()) === "true");
  const rows = await evaluate(`Array.from(document.querySelectorAll('.game-settings [data-setting]')).map((e) => e.dataset.setting).join()`);
  check("the panel holds Volume, Colours and Strength", rows === "volume,colorCorrection,colorStrength", rows);
  const geo = await evaluate(`(() => { const p = document.querySelector(".game-settings").getBoundingClientRect(), g = ${gear}.getBoundingClientRect(); return { top: p.top, left: p.left, right: p.right, gearBottom: g.bottom, gearRight: g.right, width: innerWidth }; })()`);
  check("the panel sits under the gear, on screen", geo.top >= geo.gearBottom - 1 && Math.abs(geo.right - geo.gearRight) < 2 && geo.left >= 0 && geo.right <= geo.width, JSON.stringify(geo));
  check("LCD is the default, with Strength shown", (await evaluate(`document.querySelector('.game-settings [data-setting="colorCorrection"]').value`)) === "gba" && (await evaluate(shown(".game-settings .color-strength"))));
  await shot("top-bar-open.png");

  const lcd = await pixels();
  await setControl("colorStrength", "50", "input");
  await sleep(400);
  const half = await pixels();
  await setControl("colorStrength", "100", "input");
  await setControl("colorCorrection", "off", "change");
  await sleep(400);
  const raw = await pixels();
  rawScreen = raw;
  check("Raw changes the drawn pixels", raw.hash !== lcd.hash && raw.max > lcd.max, `brightest blue reads ${lcd.max} under LCD, ${raw.max} raw`);
  check("Strength changes them too", half.max > lcd.max && half.max < raw.max, `brightest blue reads ${half.max} at 50 %`);
  check("Strength is hidden under Raw", !(await evaluate(shown(".game-settings .color-strength"))));
  await setControl("volume", "0.3", "input");
  check("the panel stays open while it is used", await panelOpen());
  await shot("top-bar-raw.png");

  await click(at);
  check("a second press closes it", !(await panelOpen()) && (await expanded()) === "false");
  await click(at);
  await key("Escape", 27);
  check("Escape closes it", !(await panelOpen()));
  await click(at);
  await click(await centre(`document.querySelector('.screen-box')`));
  check("a press outside closes it", !(await panelOpen()));
  check("that press does not open the More menu", !(await evaluate(shown(".menu"))));

  // Enter and Space are the game's Start and Fast-forward while it runs, so the
  // keyboard part is Escape from inside the panel.
  await click(at);
  await evaluate(`document.querySelector('.game-settings [data-setting="volume"]').focus(); true`);
  await key("Escape", 27);
  check("Escape from inside the panel gives the focus back to the gear", !(await panelOpen()) && (await evaluate(`document.activeElement === ${gear}`)));

  await click(at);
  await click(await centre(`document.querySelector('.toolbar [data-action="menu"]')`));
  check("opening More closes the panel", !(await panelOpen()) && (await evaluate(shown(".menu"))));
  await key("Escape", 27);

  await click(at);
  await back();
  check("leaving the game closes the panel", await evaluate(`document.querySelector(".game-settings").classList.contains("hidden")`));
}

// 2. The choices are saved: after a reload the panel shows Raw and the volume,
// and the game starts in raw colours.
async function reload() {
  part = "reload";
  await send("Page.reload");
  await sleep(1000);
  await appReady();
  await play(gba);
  const values = await evaluate(`({ colours: document.querySelector('[data-setting="colorCorrection"]').value, volume: document.querySelector('[data-setting="volume"]').value })`);
  check("Raw and the volume survive a reload", values.colours === "off" && values.volume === "0.3", JSON.stringify(values));
  const raw = await pixels();
  check("the game starts in raw colours", raw.hash === rawScreen?.hash, `brightest blue reads ${raw.max}, ${rawScreen?.max} before`);
  await click(await centre(gear));
  check("Strength is still hidden under Raw", (await panelOpen()) && !(await evaluate(shown(".game-settings .color-strength"))));
  await setControl("colorCorrection", "gba", "change");
  await sleep(400);
  check("back to LCD dims the screen again", (await pixels()).max < rawScreen?.max && (await evaluate(shown(".game-settings .color-strength"))));
  await key("Escape", 27);
  await back();
}

// 3. A DS game: no LCD look on the DS, so only the volume shows.
async function ds() {
  part = "ds";
  if (!ndsRom) {
    console.log(`SKIP [ds] no DS homebrew in ${join(roms, "nds")}`);
    return;
  }
  const entry = await evaluate(`${P}.addRom(${JSON.stringify(ndsRom.split(/[\\/]/).pop())}, ${romBytes(ndsRom)})`);
  await play(entry);
  check("the game runs as a DS game", (await evaluate(`document.querySelector(".player").dataset.system`)) === "nds");
  await click(await centre(gear));
  check("the panel opens with the volume", (await panelOpen()) && (await evaluate(shown(".game-settings [data-setting='volume']"))));
  check("the colour rows are hidden", !(await evaluate(shown(".game-settings [data-setting='colorCorrection']"))) && !(await evaluate(shown(".game-settings .color-strength"))));
  await shot("ds-open.png");
  await key("Escape", 27);
  await back();
}

// 4. A phone: in portrait the gear stays on the top bar and the panel fits; in
// landscape the actions move into the menu drawer and the panel opens inline there.
async function phone() {
  part = "phone";
  await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });
  // Touch emulation is what flips `(pointer: coarse)` for the page.
  await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
  await send("Emulation.setEmulatedMedia", { features: [{ name: "pointer", value: "coarse" }, { name: "hover", value: "none" }] });
  await evaluate("window.dispatchEvent(new Event('resize')); true");
  await play(gba);
  check("portrait: no drawer, the gear is on the top bar", !(await evaluate(`document.querySelector(".player").classList.contains("drawer-mode")`)) && (await evaluate(`!!${gear}.closest(".toolbar")`)));
  await tap(await centre(gear));
  const fit = await evaluate(`(() => { const p = document.querySelector(".game-settings").getBoundingClientRect(); return { left: p.left, right: p.right, width: document.documentElement.clientWidth }; })()`);
  check("portrait: a tap opens the panel, inside the screen", (await panelOpen()) && fit.left >= 0 && fit.right <= fit.width, JSON.stringify(fit));
  await shot("phone-portrait-open.png");
  await tap(await centre(`document.querySelector('.screen-box')`));
  check("portrait: a tap outside closes it", !(await panelOpen()));

  await send("Emulation.setDeviceMetricsOverride", { width: 844, height: 390, deviceScaleFactor: 2, mobile: true });
  await evaluate("window.dispatchEvent(new Event('resize')); true");
  await sleep(500);
  check("landscape: the drawer layout is on", await evaluate(`document.querySelector(".player").classList.contains("drawer-mode") && ${shown(".menu-fab")}`));
  await tap(await centre(`document.querySelector(".menu-fab")`));
  await sleep(400); // the drawer slides in
  check("landscape: the gear is in the drawer", await evaluate(`!!${gear}.closest(".menu .menu-actions") && ${shown('.player [data-action="settings"]')}`));
  await tap(await centre(gear));
  const inline = await evaluate(`(() => { const p = document.querySelector(".game-settings"), m = document.querySelector(".menu").getBoundingClientRect(), r = p.getBoundingClientRect(); return { open: p.getClientRects().length > 0, inMenu: !!p.closest(".menu"), afterActions: !!p.previousElementSibling?.classList.contains("menu-actions"), position: getComputedStyle(p).position, inside: r.left >= m.left - 1 && r.right <= m.right + 1 }; })()`);
  check("landscape: the panel opens inline under the actions", inline.open && inline.inMenu && inline.afterActions && inline.position === "static" && inline.inside, JSON.stringify(inline));
  check("landscape: the drawer stays open", await evaluate(shown(".menu")));
  check("landscape: the rows show in the drawer", (await evaluate(shown(".game-settings [data-setting='volume']"))) && (await evaluate(shown(".game-settings [data-setting='colorCorrection']"))));
  await shot("phone-landscape-drawer.png");
  await key("Escape", 27);
  check("landscape: Escape closes the panel first", !(await panelOpen()) && (await evaluate(shown(".menu"))));
  await key("Escape", 27);
  check("landscape: a second Escape closes the drawer", !(await evaluate(shown(".menu"))));

  await send("Emulation.setTouchEmulationEnabled", { enabled: false });
  await send("Emulation.setEmulatedMedia", { features: [] });
  await send("Emulation.clearDeviceMetricsOverride");
  await evaluate("window.dispatchEvent(new Event('resize')); true");
  await sleep(500);
  check("back on a desktop: the panel returns to the top bar", await evaluate(`!document.querySelector(".player").classList.contains("drawer-mode") && document.querySelector(".game-settings").parentElement === document.querySelector(".player") && !!${gear}.closest(".toolbar")`));
  await back();
}

for (const run of [topBar, reload, ds, phone]) {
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
server.close();
process.exit(failures ? 1 : 0);
