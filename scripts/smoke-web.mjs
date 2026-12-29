#!/usr/bin/env node
// End-to-end smoke test for the web app, with no dependencies: drives a headless
// Chrome/Edge over the DevTools protocol, adds a ROM through the real file input,
// starts it, and checks that frames are being drawn and no errors were logged.
// PlayStation is checked with programs made on the spot (lib/ps1-demo.mjs and
// lib/ps1-cube.mjs, a turning 3D model).
//
//   node scripts/smoke-web.mjs <rom.gba> [url] [screenshot.png]
//
// Defaults: url = http://localhost:4173 (vite preview), screenshot = build/smoke.png.

import { mkdirSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./lib/cdp.mjs";
import { checkPs1 } from "./lib/ps1-web-check.mjs";

const [romArg, url = "http://localhost:4173", shotArg, gbRomArg, ndsRomArg] = process.argv.slice(2);
if (!romArg) {
  console.error("usage: node scripts/smoke-web.mjs <rom.gba> [url] [screenshot.png] [rom.gbc] [rom.nds]");
  process.exit(2);
}
const rom = resolve(romArg);
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const screenshot = resolve(shotArg ?? join(root, "build", "smoke.png"));
// The library names a game after its file, minus the extension.
const romTitle = basename(rom).replace(/\.gba$/i, "");

const page = await launch(url, { mute: true });
const { send, evaluate, pressKey, logs, close, newWindow } = page;
await sleep(1500);

const dumpLogs = () => {
  for (const l of logs) console.log(`  console ${l}`);
};
process.on("uncaughtException", async (error) => {
  console.error(error.message);
  dumpLogs();
  try {
    console.error("page html:", (await evaluate("document.body.innerHTML.slice(0, 600)")) ?? "");
  } catch {}
  process.exit(1);
});

// Add the ROM through the library's file input, exactly as a user would.
const { root: doc } = await send("DOM.getDocument", { depth: 1 });
const { nodeId } = await send("DOM.querySelector", { nodeId: doc.nodeId, selector: "input[type=file]" });
if (!nodeId) throw new Error("file input not found: did the library render?");
await send("DOM.setFileInputFiles", { nodeId, files: [rom] });
await sleep(1500);

const romCount = await evaluate("document.querySelectorAll('.rom-main').length");
console.log(`library entries: ${romCount}`);

// Landing page: a GBA tab (GBC hidden for now), an "Add a .gba ROM" button with an
// (i) popover instead of a caption, and the keyboard summary as an info box that
// fits the width.
const landingCheck = `(() => {
  const help = document.querySelector('.keys-help');
  const pop = document.querySelector('.info-pop');
  const hidden = (el) => !el || getComputedStyle(el).display === 'none';
  const before = hidden(pop);
  document.querySelector('.info-btn').click();
  const open = !hidden(pop);
  document.body.click();
  return {
    activeTab: document.querySelector('.tabs .tab.active')?.textContent,
    gbcHidden: hidden(document.querySelector('.tab[data-tab=gbc]')),
    addLabel: document.querySelector('.add-rom .btn')?.textContent.replace(/\s+/g, ' ').trim(),
    popHiddenBefore: before,
    popOpensOnTap: open,
    popClosesOutside: hidden(pop),
    kbd: document.querySelectorAll('.keys-help kbd').length,
    helpOverflow: help.scrollWidth - help.clientWidth,
    pageOverflow: document.documentElement.scrollWidth - window.innerWidth,
    version: document.querySelector('.library-version')?.textContent,
  };
})()`;
const landing = await evaluate(landingCheck);
console.log(`landing: ${JSON.stringify(landing)}`);
if (process.env.PIPIT_SMOKE_LIBRARY_SHOTS) {
  const s = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(process.env.PIPIT_SMOKE_LIBRARY_SHOTS, "library-desktop.png"), Buffer.from(s.data, "base64"));
}
await evaluate("document.querySelector('.rom-main').click(); true");
await sleep(4000);

// Let it run a while: the worker reports the longest frame-to-frame gap of each
// second, which exposes periodic stalls (garbage collection, pacing bugs).
const gaps = [];
for (let i = 0; i < 8; i++) {
  await sleep(1000);
  gaps.push(Number(await evaluate("document.querySelector('.toolbar-fps').dataset.maxGap ?? 0")));
}
console.log(`worst frame gap per second (ms): ${gaps.join(" ")}`);
const fps = await evaluate("document.querySelector('.toolbar-fps').textContent");

// Colour correction: the brightest pixel (the test ROMs all draw pure white) reads
// 248 with the LCD look (default) and 255 with raw colours.
const samplePixel = () =>
  evaluate(`(() => {
    const c = document.querySelector('canvas');
    const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
    let max = 0;
    for (let i = 0; i < d.length; i += 4) if (d[i] > max) max = d[i];
    return max;
  })()`);
const lcdWhite = await samplePixel();
await evaluate(`(() => { const s = document.querySelector('[data-setting=colorCorrection]'); s.value = 'off'; s.dispatchEvent(new Event('change')); })()`);
await sleep(300);
const rawWhite = await samplePixel();
await evaluate(`(() => { const s = document.querySelector('[data-setting=colorCorrection]'); s.value = 'gba'; s.dispatchEvent(new Event('change')); })()`);
await sleep(300);
await evaluate(`(() => { const s = document.querySelector('[data-setting=colorStrength]'); s.value = '50'; s.dispatchEvent(new Event('input')); })()`);
await sleep(300);
const halfWhite = await samplePixel();
await evaluate(`(() => { const s = document.querySelector('[data-setting=colorStrength]'); s.value = '100'; s.dispatchEvent(new Event('input')); })()`);
await sleep(300);
console.log(`colour correction: white = ${lcdWhite} (LCD) / ${halfWhite} (50 %) / ${rawWhite} (raw)`);
// Usually no controller is plugged in: the toggle renders gray but clickable.
// One that is connected but untouched stays gray too (it becomes the input device
// on its first press), and the picker must list it.
const pads = await evaluate("Array.from(navigator.getGamepads()).filter(Boolean).map((p) => p.id)");
const controller = await evaluate(`(() => {
  const b = document.querySelector('.controller-toggle');
  return b ? { present: true, active: b.classList.contains('active'), disabled: b.disabled } : { present: false };
})()`);
console.log(`controllers: ${JSON.stringify(pads)}; toggle: ${JSON.stringify(controller)}`);

// Holding the toggle for two seconds opens the controller picker without toggling.
const toggleBox = await evaluate(`(() => {
  const r = document.querySelector('.controller-toggle').getBoundingClientRect();
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
})()`);
const mouse = (type) =>
  send("Input.dispatchMouseEvent", { type, x: toggleBox.x, y: toggleBox.y, button: "left", clickCount: 1 });
await mouse("mouseMoved");
await mouse("mousePressed");
await sleep(1200);
if (process.env.PIPIT_SMOKE_HOLD_SHOT) {
  // Debug aid: capture the hold ring halfway through filling.
  const mid = await send("Page.captureScreenshot", {
    format: "png",
    clip: { x: toggleBox.x - 120, y: toggleBox.y - 24, width: 400, height: 48, scale: 3 },
  });
  writeFileSync(process.env.PIPIT_SMOKE_HOLD_SHOT, Buffer.from(mid.data, "base64"));
}
if (process.env.PIPIT_SMOKE_ACTIVE_SHOT) {
  // Debug aid: preview the active (green) look without a real controller.
  await evaluate("document.querySelector('.controller-toggle').classList.add('active'); true");
  const shot = await send("Page.captureScreenshot", {
    format: "png",
    clip: { x: toggleBox.x - 120, y: toggleBox.y - 24, width: 400, height: 48, scale: 3 },
  });
  writeFileSync(process.env.PIPIT_SMOKE_ACTIVE_SHOT, Buffer.from(shot.data, "base64"));
  await evaluate("document.querySelector('.controller-toggle').classList.remove('active'); true");
}
await sleep(1100);
await mouse("mouseReleased");
await sleep(200);
const picker = await evaluate(`(() => {
  const p = document.querySelector('.controller-picker');
  const options = Array.from(document.querySelectorAll('.controller-select option')).map((o) => o.textContent);
  return { open: !p.classList.contains('hidden'), options };
})()`);
console.log(`controller picker after hold: ${JSON.stringify(picker)}`);

// The gear next to the picker opens the remapping modal; Escape closes it.
await evaluate("document.querySelector('.controller-gear').click(); true");
await sleep(200);
const modal = await evaluate(`(() => {
  const m = document.querySelector('.modal-backdrop');
  return { open: !m.classList.contains('hidden'), rows: document.querySelectorAll('.mapping-row').length };
})()`);
await pressKey("Escape", "Escape", 27);
await sleep(200);
const modalClosed = await evaluate("document.querySelector('.modal-backdrop').classList.contains('hidden')");
console.log(`controller settings modal: ${JSON.stringify(modal)}, closed after Escape: ${modalClosed}`);

// Keyboard remapping: open from the menu, rebind fast-forward to F, check it works.
await evaluate("document.querySelector('[data-action=menu]').click(); document.querySelector('[data-action=keyboard]').click(); true");
await sleep(200);
const keyboardRows = await evaluate("document.querySelectorAll('.modal-backdrop:not(.hidden) .mapping-row').length");
await evaluate("document.querySelector('.modal-backdrop:not(.hidden) [data-action=change][data-key=FastForward]').click(); true");
await sleep(100);
await pressKey("KeyF", "f", 70);
await sleep(200);
const fastForwardLabel = await evaluate(
  "document.querySelector('.modal-backdrop:not(.hidden) [data-key=FastForward]').parentElement.querySelector('.mapping-value').textContent",
);
await pressKey("Escape", "Escape", 27);
await sleep(200);
await send("Input.dispatchKeyEvent", { type: "keyDown", code: "KeyF", key: "f", windowsVirtualKeyCode: 70 });
await sleep(100);
const fastActive = await evaluate("document.querySelector('[data-action=fast]').classList.contains('active')");
await send("Input.dispatchKeyEvent", { type: "keyUp", code: "KeyF", key: "f", windowsVirtualKeyCode: 70 });
await sleep(100);
const fastReleased = await evaluate("!document.querySelector('[data-action=fast]').classList.contains('active')");
const keyboardModalClosed = await evaluate("Array.from(document.querySelectorAll('.modal-backdrop')).every((m) => m.classList.contains('hidden'))");
console.log(
  `keyboard remap: rows=${keyboardRows}, fast-forward now "${fastForwardLabel}", ` +
    `dialog closed=${keyboardModalClosed}, F engages=${fastActive}, release clears=${fastReleased}`,
);
const litPixels = await evaluate(`(() => {
  const c = document.querySelector('canvas');
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let n = 0;
  for (let i = 0; i < d.length; i += 4) if (d[i] | d[i + 1] | d[i + 2]) n++;
  return n;
})()`);
console.log(`fps counter: "${fps}"; non-black pixels: ${litPixels}`);

// Save states: Shift+F1 saves slot 1, F1 loads it; each shows a toast.
const lastToast = () => evaluate("Array.from(document.querySelectorAll('.toast')).at(-1)?.textContent ?? ''");
const slotBefore = await evaluate("document.querySelector('[data-action=save-state][data-slot=\"1\"]').classList.contains('has-state')");
await pressKey("F1", "F1", 112, 8);
await sleep(800);
const savedToast = await lastToast();
const slotAfter = await evaluate("document.querySelector('[data-action=save-state][data-slot=\"1\"]').classList.contains('has-state')");
console.log(`save slot 1 highlighted: before=${slotBefore} after=${slotAfter}`);
await pressKey("F1", "F1", 112);
await sleep(800);
const loadedToast = await lastToast();
// Notices are cards that animate in and slide off; the element goes with the slide.
const toastAnimation = await evaluate("getComputedStyle(document.querySelector('.toast')).animationName");
await sleep(3000);
const toastGone = await evaluate("document.querySelectorAll('.toast').length === 0");
console.log(`save state: "${savedToast}" / "${loadedToast}"; toast animation "${toastAnimation}", gone after 3 s: ${toastGone}`);

// Play together: a second tab joins the first with its code. Both then run the two
// consoles in lockstep and compare state digests every second, so staying linked
// for a few seconds (with keys pressed on one side) proves the inputs and the
// emulation agree. When the guest leaves, the host is told and returns to the library.
const guest = await newWindow(url);
const guest2 = await newWindow(url);
await sleep(1500);
for (const page of [guest, guest2]) await page.evaluate("document.querySelector('.rom-main').click(); true");
await sleep(1500);
const openLinkDialog = (page) =>
  page.evaluate("document.querySelector('[data-action=menu]').click(); document.querySelector('.menu [data-action=link]').click(); true");
await openLinkDialog({ evaluate });
await evaluate("document.querySelector('[data-action=host]').click(); true");
await sleep(400);
const code = await evaluate("document.querySelector('.link-code').textContent");
// The code is a button that copies itself.
await send("Browser.grantPermissions", { permissions: ["clipboardReadWrite", "clipboardSanitizedWrite"], origin: new URL(url).origin }).catch(() => {});
await evaluate("document.querySelector('.link-code').click(); true");
await sleep(300);
const codeStatus = await evaluate("document.querySelector('.link-status').textContent");
console.log(`code ${code}: ${codeStatus}`);
for (const page of [guest, guest2]) {
  await openLinkDialog(page);
  await page.evaluate(
    `document.querySelector('.link-input').value = ${JSON.stringify(code)}; document.querySelector('[data-action=join-form]').requestSubmit(); true`,
  );
}
await sleep(1500);
const lobby = await evaluate(
  "({ players: document.querySelector('.link-players').textContent, canStart: !document.querySelector('[data-action=start]').disabled })",
);
console.log(`lobby: ${JSON.stringify(lobby)}`);
// The host picks the Wireless Adapter: the choice must reach every console.
await evaluate("document.querySelector('[data-link=mode]').value = 'wireless'; true");
await evaluate("document.querySelector('[data-action=start]').click(); true");
await sleep(4500);
const linkState = (page = { evaluate }) =>
  page.evaluate(
    `(() => { const p = document.querySelector('.player'); const pill = document.querySelector('.link-pill'); const stats = document.querySelector('.link-stats'); return { linked: p.classList.contains('linked'), waiting: p.classList.contains('waiting'),
      pill: getComputedStyle(pill).display !== 'none', pillText: pill.textContent, statsText: stats.textContent, statsOpen: !stats.classList.contains('hidden'), fps: document.querySelector('.toolbar-fps').textContent,
      frame: Number(p.dataset.linkFrame), delay: Number(p.dataset.linkDelay), rollbacks: Number(p.dataset.linkRollbacks),
      toast: document.querySelector('.toast')?.textContent ?? '' }; })()`,
  );
const linkHost = await linkState();
// The pill opens the details panel in the corner and closes it again.
await evaluate("document.querySelector('.link-pill').click(); true");
const statsOpened = await linkState();
await evaluate("document.querySelector('.link-pill').click(); true");
const statsClosed = await linkState();
const linkGuest = await linkState(guest);
const linkGuest2 = await linkState(guest2);
await sleep(1000);
const later = await Promise.all([linkState(), linkState(guest), linkState(guest2)]);
console.log(`link (code ${code}): host ${JSON.stringify(linkHost)} guest ${JSON.stringify(linkGuest)} guest2 ${JSON.stringify(linkGuest2)}`);
console.log(`link a second later: frames ${later.map((s) => `${s.frame} (${s.waiting ? "waiting" : "running"})`).join(", ")}`);
await guest2.send("Input.dispatchKeyEvent", { type: "keyDown", code: "ArrowRight", key: "ArrowRight", windowsVirtualKeyCode: 39 });
await sleep(600);
await guest2.send("Input.dispatchKeyEvent", { type: "keyUp", code: "ArrowRight", key: "ArrowRight", windowsVirtualKeyCode: 39 });
await sleep(2500);
const linkAfterKeys = await linkState();
const sessionLog = await evaluate("window.pipit.linkLog()");
// Watching: the host switches to player 2's console and back; the session must not notice.
const watch = (player) => evaluate(`(() => { const s = document.querySelector('[data-view]'); s.value = '${player}'; s.dispatchEvent(new Event('change')); return s.value; })()`);
await watch(1);
await sleep(1000);
const whileWatching = await linkState();
await watch(0);
// Side screens: the other two consoles drawn beside the host's own.
const sideScreens = (on) =>
  evaluate(`(() => { const cb = document.querySelector('[data-setting=sideScreens]'); cb.checked = ${on}; cb.dispatchEvent(new Event('input')); return cb.checked; })()`);
await sideScreens(true);
await sleep(1200);
const sides = await evaluate(`(() => {
  const canvases = Array.from(document.querySelectorAll('.side-screens canvas'));
  const lit = canvases.map((c) => { const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] | d[i + 1] | d[i + 2]) n++; return n; });
  const main = document.querySelector('.screen').getBoundingClientRect();
  const column = document.querySelector('.side-screens').getBoundingClientRect();
  return { count: canvases.length, lit, shown: getComputedStyle(document.querySelector('.side-screens')).display !== 'none', overlap: main.right > column.left + 1 };
})()`);
if (process.env.PIPIT_SMOKE_SIDE_SHOT) {
  const s = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(process.env.PIPIT_SMOKE_SIDE_SHOT, Buffer.from(s.data, "base64"));
}
await sideScreens(false);
console.log(`side screens: ${JSON.stringify(sides)}`);
const laggy = /[?&]lag=/.test(url);
console.log(`watching player 2: frame ${whileWatching.frame} (${whileWatching.linked ? "linked" : "not linked"}); ${laggy ? `lagged run: delay ${linkHost.delay} → ${linkAfterKeys.delay}, rollbacks ${linkAfterKeys.rollbacks}` : "no lag"}`);
// One guest leaves: the session is over for everyone.
await guest.evaluate("document.querySelector('[data-action=menu]').click(); document.querySelector('.menu [data-action=leave-link]').click(); true");
await sleep(300);
// Leaving asks first, since it ends the game for everyone.
const leaveAsked = await guest.evaluate("!document.querySelector('.confirm-dialog').closest('.modal-backdrop').classList.contains('hidden')");
await guest.evaluate("document.querySelector('.confirm-dialog [data-action=confirm]').click(); true");
await sleep(800);
const afterLeave = "({ library: !document.querySelector('.library').classList.contains('hidden'), toast: document.querySelector('.toast')?.textContent ?? '' })";
const hostAfterLeave = await evaluate(afterLeave);
const guest2AfterLeave = await guest2.evaluate(afterLeave);
console.log(`link after keys: ${JSON.stringify(linkAfterKeys)}; after a guest left: host ${JSON.stringify(hostAfterLeave)}, other guest ${JSON.stringify(guest2AfterLeave)}`);
await guest.closeWindow();
await guest2.closeWindow();
await evaluate("document.querySelector('.rom-main').click(); true");
await sleep(2500);

// Phone check: emulate a touch device in both orientations; nothing may overflow
// horizontally, and the touch layout must follow the orientation (Auto setting).
const phone = {};
for (const [name, width, height] of [
  ["portrait", 390, 844],
  ["landscape", 844, 390],
]) {
  await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 2, mobile: true });
  // Touch emulation is what flips `(pointer: coarse)` for the page.
  await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
  await send("Emulation.setEmulatedMedia", { features: [{ name: "pointer", value: "coarse" }, { name: "hover", value: "none" }] });
  await evaluate("window.dispatchEvent(new Event('resize')); true");
  await sleep(400);
  phone[name] = await evaluate(`(() => {
    const player = document.querySelector('.player');
    const touch = document.querySelector('.touch');
    const widest = Math.max(...Array.from(document.querySelectorAll('.player *')).map((e) => e.getBoundingClientRect().right));
    const [l, r] = Array.from(document.querySelectorAll('.tbtn-shoulder')).map((e) => Math.round(e.getBoundingClientRect().top));
    const centre = (sel) => { const b = document.querySelector(sel).getBoundingClientRect(); return (b.top + b.bottom) / 2; };
    const dpad = document.querySelector('.dpad').getBoundingClientRect();
    const touchBox = touch.getBoundingClientRect();
    const pills = Array.from(document.querySelectorAll('.tbtn-pill')).map((e) => {
      const b = e.getBoundingClientRect();
      return { key: e.textContent, top: Math.round(b.top), left: Math.round(b.left), right: Math.round(b.right) };
    });
    const start = pills.find((p) => p.key === 'start');
    const select = pills.find((p) => p.key === 'select');
    const screen = document.querySelector('.screen-box').getBoundingClientRect();
    return {
      layout: player.dataset.layout,
      touchShown: getComputedStyle(touch).display !== 'none',
      overflow: Math.round(Math.max(document.documentElement.scrollWidth, widest) - window.innerWidth),
      shoulderMisalignment: Math.abs(l - r),
      groupMisalignment: Math.round(Math.abs(centre('.dpad') - centre('.abpad'))),
      padSize: Math.round(dpad.width),
      // How much of the control area's height the shoulder + disc column uses (GBA SP).
      fill: touchBox.height ? Math.round(((dpad.bottom - l) / touchBox.height) * 100) : null,
      shoulderWidthRatio: Math.round((document.querySelector('.tbtn-shoulder').getBoundingClientRect().width / dpad.width) * 100) / 100,
      selectLeftOfStart: select.left < start.left,
      pillsSameRow: Math.abs(start.top - select.top) <= 1,
      // Landscape: Select ends where the screen column begins, Start begins where it ends.
      pillsHugScreen: select.right <= Math.round(screen.left) + 1 && start.left >= Math.round(screen.right) - 1,
      drawer: player.classList.contains('drawer-mode'),
      toolbarShown: getComputedStyle(document.querySelector('.toolbar')).display !== 'none',
      fabShown: getComputedStyle(document.querySelector('.menu-fab')).display !== 'none',
      toolbarIcons: document.querySelectorAll('.toolbar svg').length,
    };
  })()`);
  if (name === "portrait") {
    // The editor is reachable from the toolbar menu in portrait too; Cancel leaves no trace.
    await evaluate("document.querySelector('.toolbar [data-action=menu]').click(); true");
    await sleep(200);
    await evaluate("document.querySelector('[data-action=edit-layout]').click(); true");
    await sleep(300);
    const editing = await evaluate("document.querySelector('.stage').classList.contains('editing')");
    const handles = await evaluate("document.querySelectorAll('.edit-box').length");
    if (process.env.PIPIT_SMOKE_PHONE_SHOTS) {
      const s = await send("Page.captureScreenshot", { format: "png" });
      writeFileSync(join(process.env.PIPIT_SMOKE_PHONE_SHOTS, "phone-portrait-editor.png"), Buffer.from(s.data, "base64"));
    }
    await evaluate("document.querySelector('[data-edit=cancel]').click(); true");
    await sleep(300);
    const cancelled = await evaluate(
      "(() => { const s = document.querySelector('.stage'); return !s.classList.contains('custom') && !s.classList.contains('editing'); })()",
    );
    phone[name].editor = { editing, handles, cancelled };
    // The D-pad's corners: from Up, the up-right corner gives Right (16); after
    // Right, the same corner gives Up (64); releasing gives nothing.
    phone[name].dpad = await evaluate(`(() => {
      const dpad = document.querySelector('.dpad');
      const r = dpad.getBoundingClientRect();
      const at = (type, fx, fy) => dpad.dispatchEvent(new PointerEvent(type, { pointerId: 7, pointerType: 'touch', isPrimary: true, bubbles: true, clientX: r.left + r.width * fx, clientY: r.top + r.height * fy }));
      const dir = () => Number(dpad.dataset.dir);
      const out = [];
      at('pointerdown', 0.5, 0.1); out.push(dir());
      at('pointermove', 0.85, 0.15); out.push(dir());
      at('pointermove', 0.9, 0.5); out.push(dir());
      at('pointermove', 0.85, 0.15); out.push(dir());
      at('pointerup', 0.85, 0.15); out.push(dir());
      return out;
    })()`);
  }
  if (name === "landscape") {
    // The menu disc opens the drawer with the game title; the backdrop closes it.
    await evaluate("document.querySelector('.menu-fab').click(); true");
    await sleep(250);
    phone[name].drawerOpen = await evaluate("!document.querySelector('.menu').classList.contains('hidden')");
    phone[name].drawerTitle = await evaluate("document.querySelector('.menu-title').textContent");
    phone[name].drawerActions = await evaluate("document.querySelectorAll('.menu .actions [data-action]').length");
    if (process.env.PIPIT_SMOKE_PHONE_SHOTS) {
      const s = await send("Page.captureScreenshot", { format: "png" });
      writeFileSync(join(process.env.PIPIT_SMOKE_PHONE_SHOTS, "phone-landscape-drawer.png"), Buffer.from(s.data, "base64"));
    }
    await evaluate("document.querySelector('.menu-backdrop').click(); true");
    await sleep(150);
    phone[name].drawerClosed = await evaluate("document.querySelector('.menu').classList.contains('hidden')");

    // Layout editor: open it from the menu, drag the D-pad 40 px to the right,
    // save, check the move stuck, then reset to the stock layout.
    const openEditor = async () => {
      await evaluate("document.querySelector('.menu-fab').click(); true");
      await sleep(200);
      await evaluate("document.querySelector('[data-action=edit-layout]').click(); true");
      await sleep(300);
    };
    const dpadLeft = () => evaluate("document.querySelector('.dpad').getBoundingClientRect().left");
    await openEditor();
    const editing = await evaluate("document.querySelector('.stage').classList.contains('editing')");
    const handles = await evaluate("document.querySelectorAll('.edit-box').length");
    const before = await dpadLeft();
    const handle = await evaluate(
      "(() => { const r = document.querySelector('.edit-box[data-id=dpad]').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()",
    );
    const drag = (type, dx, buttons) =>
      send("Input.dispatchMouseEvent", { type, x: handle.x + dx, y: handle.y, button: "left", buttons, clickCount: 1 });
    await drag("mousePressed", 0, 1);
    await drag("mouseMoved", 20, 1);
    await drag("mouseMoved", 40, 1);
    await drag("mouseReleased", 40, 0);
    await sleep(150);
    const moved = Math.round((await dpadLeft()) - before);
    if (process.env.PIPIT_SMOKE_PHONE_SHOTS) {
      const s = await send("Page.captureScreenshot", { format: "png" });
      writeFileSync(join(process.env.PIPIT_SMOKE_PHONE_SHOTS, "phone-landscape-editor.png"), Buffer.from(s.data, "base64"));
    }
    await evaluate("document.querySelector('[data-edit=done]').click(); true");
    await sleep(300);
    const saved = await evaluate(
      "(() => { const s = document.querySelector('.stage'); return { custom: s.classList.contains('custom'), editing: s.classList.contains('editing') }; })()",
    );
    const savedMoved = Math.round((await dpadLeft()) - before);
    await openEditor();
    await evaluate("document.querySelector('[data-edit=reset]').click(); true");
    await sleep(300);
    const resetCustom = await evaluate("document.querySelector('.stage').classList.contains('custom')");
    phone[name].editor = { editing, handles, moved, savedCustom: saved.custom, savedEditing: saved.editing, savedMoved, resetCustom };
  }
  if (process.env.PIPIT_SMOKE_PHONE_SHOTS) {
    const s = await send("Page.captureScreenshot", { format: "png" });
    writeFileSync(join(process.env.PIPIT_SMOKE_PHONE_SHOTS, `phone-${name}.png`), Buffer.from(s.data, "base64"));
  }
}
await send("Emulation.clearDeviceMetricsOverride");
await send("Emulation.setTouchEmulationEnabled", { enabled: false });
await send("Emulation.setEmulatedMedia", { features: [] });
await evaluate("window.dispatchEvent(new Event('resize')); true");
await sleep(300);
console.log(`phone: ${JSON.stringify(phone)}`);

const shot = await send("Page.captureScreenshot", { format: "png" });
mkdirSync(dirname(screenshot), { recursive: true });
writeFileSync(screenshot, Buffer.from(shot.data, "base64"));
console.log(`screenshot: ${screenshot}`);

// Back to the library on a phone: the landing page has to fit that width too.
await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });
await evaluate("document.querySelector('[data-action=back]').click(); true");
await sleep(500);
const landingPhone = await evaluate(landingCheck);
console.log(`landing (phone): ${JSON.stringify(landingPhone)}`);
if (process.env.PIPIT_SMOKE_LIBRARY_SHOTS) {
  const s = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(process.env.PIPIT_SMOKE_LIBRARY_SHOTS, "library-phone.png"), Buffer.from(s.data, "base64"));
}
await send("Emulation.clearDeviceMetricsOverride");

// A Game Boy game, when one is given: it goes under the GBC tab, plays at 160×144,
// and has no shoulder buttons.
let gb = null;
if (gbRomArg) {
  await evaluate("document.querySelector('.tab[data-tab=gbc]').click(); true");
  const { root: doc2 } = await send("DOM.getDocument", { depth: 1 });
  const { nodeId: gbInput } = await send("DOM.querySelector", { nodeId: doc2.nodeId, selector: "[data-panel=gbc] input[type=file]" });
  await send("DOM.setFileInputFiles", { nodeId: gbInput, files: [resolve(gbRomArg)] });
  await sleep(1500);
  const listed = await evaluate("document.querySelectorAll('.rom-list[data-system=gbc] .rom-main').length");
  await evaluate("document.querySelector('.rom-list[data-system=gbc] .rom-main').click(); true");
  await sleep(2500);
  gb = await evaluate(`(() => {
    const canvas = document.querySelector('.screen');
    const ctx = canvas.getContext('2d');
    const d = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
    let lit = 0;
    for (let i = 0; i < d.length; i += 4) if (d[i] | d[i + 1] | d[i + 2]) lit++;
    return { listed: ${listed}, system: document.querySelector('.player').dataset.system, width: canvas.width, height: canvas.height,
      lit, fps: document.querySelector('.toolbar-fps').textContent,
      shouldersHidden: getComputedStyle(document.querySelector('.tbtn-shoulder')).display === 'none' };
  })()`);
  console.log(`game boy: ${JSON.stringify(gb)}`);
  // Two Game Boys on a cable: a second window joins, both run in step.
  await openLinkDialog({ evaluate });
  await evaluate("document.querySelector('[data-action=host]').click(); true");
  await sleep(400);
  const gbCode = await evaluate("document.querySelector('.link-code').textContent");
  const gbGuest = await newWindow(url);
  await sleep(1500);
  await gbGuest.evaluate("document.querySelector('.tab[data-tab=gbc]').click(); document.querySelector('.rom-list[data-system=gbc] .rom-main').click(); true");
  await sleep(1500);
  await openLinkDialog(gbGuest);
  await gbGuest.evaluate(
    `document.querySelector('.link-input').value = ${JSON.stringify(gbCode)}; document.querySelector('[data-action=join-form]').requestSubmit(); true`,
  );
  await sleep(1500);
  await evaluate("document.querySelector('[data-action=start]').click(); true");
  await sleep(4000);
  gb.link = { host: await linkState(), guest: await linkState(gbGuest) };
  console.log(`game boy link: host ${JSON.stringify(gb.link.host)} guest ${JSON.stringify(gb.link.guest)}`);
  await gbGuest.closeWindow();
  await sleep(800);
  // A window closed abruptly does not say goodbye: the host is still in the
  // session and asks before leaving it.
  await evaluate("document.querySelector('[data-action=back]').click(); true");
  await sleep(400);
  await evaluate("document.querySelector('.modal-backdrop:not(.hidden) [data-action=confirm]')?.click(); true");
  const inLibrary = () => evaluate("document.querySelector('.player').classList.contains('hidden')");
  for (let i = 0; i < 24 && !(await inLibrary()); i++) await sleep(250);
}

// Sending a game to another device: a hold on the GBA entry opens the send
// dialog; a second window receives with the code, and both show the same
// three words. The receiving window first removes the game (the library is
// shared between windows of one browser), so the ROM and its save come back
// through the transfer; afterwards a save written on the sender marks the
// entry as changed since.
await evaluate("document.querySelector('.tab[data-tab=gba]').click(); true");
// A 2.5 MB ROM made for the test, bigger than the sender's window of chunks in
// flight, so the acknowledgements have to flow for it to arrive whole.
const xferEntry = await evaluate(`(async () => { const data = new Uint8Array(2.5 * 1024 * 1024); for (let at = 0; at < data.length; at += 65536) crypto.getRandomValues(data.subarray(at, Math.min(at + 65536, data.length))); data.set([66, 73, 71, 0, 0, 0, 0, 0, 0, 0, 0, 0], 0xa0); data.set([66, 73, 71, 69], 0xac); return window.pipit.addRom('big.gba', data.buffer); })()`);
await evaluate("window.pipit.refreshLibrary()");
await sleep(300);
const bigItem = "Array.from(document.querySelectorAll('.rom-list[data-system=gba] .rom')).find((li) => li.querySelector('.rom-name').textContent.startsWith('big'))";
const xferId = JSON.stringify(xferEntry.id);
await evaluate(`window.pipit.putSave(${xferId}, new Uint8Array(4096).fill(0x5A).buffer)`);
await sleep(300);
const xferRing = await evaluate(`(async () => { const li = ${bigItem}; const main = li.querySelector('.rom-main'); const ev = (type) => main.dispatchEvent(new PointerEvent(type, { bubbles: true, button: 0, pointerId: 1, pointerType: 'touch', isPrimary: true })); ev('pointerdown'); await new Promise((r) => setTimeout(r, 300)); const midway = { holding: li.classList.contains('holding'), hold: Number(li.style.getPropertyValue('--hold')) }; await new Promise((r) => setTimeout(r, 500)); ev('pointerup'); main.click(); return { ...midway, after: li.classList.contains('holding') }; })()`);
await sleep(400);
const xfer = { ring: xferRing, dialog: await evaluate("(() => { const d = document.querySelector('.transfer-dialog'); return { open: !d.closest('.modal-backdrop').classList.contains('hidden'), game: d.querySelector('.transfer-game').textContent, saveChecked: d.querySelector('[data-item=save]').checked, saveInfo: d.querySelector('.transfer-save-info').textContent, playing: !document.querySelector('.player').classList.contains('hidden') }; })()") };
await evaluate("document.querySelector('.transfer-dialog [data-action=start]').click(); true");
await sleep(1500);
xfer.code = await evaluate("document.querySelector('.transfer-dialog .link-code').textContent");
xfer.qr = await evaluate("document.querySelector('.transfer-dialog .transfer-qr svg') !== null");
const receiver = await newWindow(url);
await sleep(1500);
await receiver.evaluate(`window.confirm = () => true; ${bigItem}.querySelector('.rom-delete').click(); true`);
await sleep(800);
xfer.removed = await receiver.evaluate(`window.pipit.listRoms().then((rows) => !rows.some((r) => r.id === ${xferId}))`);
await receiver.evaluate("document.querySelector('[data-action=receive]').click(); true");
// Keys bound to the game (Z is A, X is B) must type into the code field: no game is shown.
await receiver.evaluate("document.querySelector('.transfer-input').focus(); true");
for (const [code, key, keyCode] of [["KeyZ", "z", 90], ["KeyX", "x", 88]]) {
  await receiver.send("Input.dispatchKeyEvent", { type: "keyDown", code, key, text: key, windowsVirtualKeyCode: keyCode });
  await receiver.send("Input.dispatchKeyEvent", { type: "keyUp", code, key, windowsVirtualKeyCode: keyCode });
}
xfer.typed = await receiver.evaluate("document.querySelector('.transfer-input').value");
await receiver.evaluate(`(() => { document.querySelector('.transfer-input').value = ${JSON.stringify(xfer.code)}; document.querySelector('[data-action=connect-form]').requestSubmit(); return true; })()`);
await sleep(2500);
xfer.words = { host: await evaluate("document.querySelector('.transfer-dialog .transfer-words').textContent"), guest: await receiver.evaluate("document.querySelector('.transfer-dialog .transfer-words').textContent") };
await evaluate("document.querySelector('.transfer-dialog [data-action=accept]').click(); true");
await sleep(1500);
xfer.offer = await receiver.evaluate("(() => { const d = document.querySelector('.transfer-dialog'); return { choices: Array.from(d.querySelectorAll('input[name=transfer-rom]')).map((i) => i.value + (i.checked ? '*' : '')), save: d.querySelector('[data-offer=save]')?.checked, saveLabel: d.querySelector('[data-offer=save]')?.nextElementSibling.textContent, saveWhere: d.querySelector('.transfer-save-where')?.textContent, saveRadios: d.querySelectorAll('input[name=transfer-save]').length }; })()");
await receiver.evaluate("document.querySelector('.transfer-dialog [data-action=receive]').click(); true");
const guestStatus = () => receiver.evaluate("document.querySelector('.transfer-dialog .transfer-status').textContent");
for (let i = 0; i < 60 && !/Received|Nothing|damaged|went away|cancel/.test(await guestStatus()); i++) await sleep(250);
xfer.guestStatus = await guestStatus();
await sleep(500);
xfer.hostStatus = await evaluate("document.querySelector('.transfer-dialog .transfer-status').textContent");
xfer.back = await receiver.evaluate(`window.pipit.listRoms().then(async (rows) => { const r = rows.find((e) => e.id === ${xferId}); const save = await window.pipit.getSave(${xferId}); return { listed: !!r, name: r?.name, saveLength: save?.byteLength, saveByte: save ? new Uint8Array(save)[100] : null, synced: !!r && r.transferredAt >= r.savedAt }; })`);
await evaluate("document.querySelector('.transfer-dialog .transfer-done [data-action=close]').click(); true");
xfer.markBefore = await evaluate("document.querySelectorAll('.rom-list[data-system=gba] .rom-sync').length");
await evaluate(`window.pipit.putSave(${xferId}, new Uint8Array(4096).fill(0x5B).buffer).then(() => window.pipit.refreshLibrary())`);
await sleep(300);
xfer.markAfter = await evaluate("document.querySelectorAll('.rom-list[data-system=gba] .rom-sync').length");
await receiver.closeWindow();
await evaluate(`window.pipit.deleteRom(${xferId}).then(() => window.pipit.refreshLibrary())`);
console.log(`transfer: ${JSON.stringify(xfer)}`);

// A DS game, when one is given (WordleDS is the one the DS checks expect): it
// goes under the DS tab, shows both screens stacked at 256×384, the A/B disc
// gains X and Y, and a tap on the bottom screen reaches the game: WordleDS
// opens on a how-to-play page whose close button sits at the top right of
// the bottom screen, and the page changes once it is tapped.
let nds = null;
if (ndsRomArg) {
  await evaluate("document.querySelector('.tab[data-tab=nds]').click(); true");
  const { root: doc3 } = await send("DOM.getDocument", { depth: 1 });
  const { nodeId: ndsInput } = await send("DOM.querySelector", { nodeId: doc3.nodeId, selector: "[data-panel=nds] input[type=file]" });
  await send("DOM.setFileInputFiles", { nodeId: ndsInput, files: [resolve(ndsRomArg)] });
  await sleep(1500);
  const listed = await evaluate("document.querySelectorAll('.rom-list[data-system=nds] .rom-main').length");
  await evaluate("document.querySelector('.rom-list[data-system=nds] .rom-main').click(); true");
  await sleep(8000);
  const bottomInk = (page = { evaluate }) =>
    page.evaluate(`(() => {
      const canvas = document.querySelector('.screen');
      const d = canvas.getContext('2d').getImageData(0, canvas.height / 2, canvas.width, canvas.height / 2).data;
      let ink = 0;
      for (let i = 0; i < d.length; i += 4) if (d[i] < 128) ink++;
      return ink;
    })()`);
  const inkBefore = await bottomInk();
  nds = await evaluate(`(() => {
    const canvas = document.querySelector('.screen');
    const r = canvas.getBoundingClientRect();
    return { listed: ${listed}, system: document.querySelector('.player').dataset.system, width: canvas.width, height: canvas.height,
      fps: document.querySelector('.toolbar-fps').textContent,
      playing: !document.querySelector('.player').classList.contains('hidden'),
      playerClass: document.querySelector('.player').className,
      openModals: Array.from(document.querySelectorAll('.modal-backdrop')).filter((m) => !m.classList.contains('hidden')).map((m) => m.className + ' > ' + (m.querySelector('h2, h3, .modal-title')?.textContent ?? '?')),
      underTag: document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)?.tagName,
      toasts: Array.from(document.querySelectorAll('.toast')).map((t) => t.textContent),
      xyShown: getComputedStyle(document.querySelector('.tbtn-x')).display !== 'none',
      tapX: r.left + (r.width * 243.5) / 256, tapY: r.top + (r.height * (192 + 10.5)) / 384 };
  })()`);
  // The tap goes through the page's own pointer events (the link tests leave
  // extra windows behind, so the session's input would hit another one).
  nds.under = await evaluate(`document.elementFromPoint(${nds.tapX}, ${nds.tapY})?.className`);
  const tap = (type, buttons) =>
    evaluate(`document.querySelector('.screen').dispatchEvent(new PointerEvent('${type}', { clientX: ${nds.tapX}, clientY: ${nds.tapY}, pointerId: 1, pointerType: 'mouse', isPrimary: true, button: 0, buttons: ${buttons}, bubbles: true })); true`);
  await tap("pointerdown", 1);
  await sleep(250);
  await tap("pointerup", 0);
  await sleep(2500);
  if (process.env.PIPIT_SMOKE_DS_SHOT) {
    const data = await evaluate("document.querySelector('.screen').toDataURL('image/png')");
    writeFileSync(process.env.PIPIT_SMOKE_DS_SHOT, Buffer.from(data.split(",")[1], "base64"));
  }
  nds.after = await evaluate("({ playing: !document.querySelector('.player').classList.contains('hidden'), toasts: Array.from(document.querySelectorAll('.toast')).map((t) => t.textContent), fps: document.querySelector('.toolbar-fps').textContent })");
  nds.inkBefore = inkBefore;
  nds.inkAfter = await bottomInk();
  nds.tapChangedScreen = Math.abs(nds.inkAfter - nds.inkBefore) > inkBefore * 0.2;
  // The GBA slot: the menu lists the Rumble Pak, nothing, and the library's GBA
  // games; choosing the GBA game inserts it at once.
  nds.slot2 = await evaluate(`(() => {
    const s = document.querySelector('[data-slot2]');
    const game = Array.from(s.options).find((o) => o.textContent === 'hello');
    const r = { shown: getComputedStyle(s.closest('.row')).display !== 'none', options: Array.from(s.options).map((o) => o.textContent) };
    if (game) { s.value = game.value; s.dispatchEvent(new Event('change')); }
    return r;
  })()`);
  await sleep(800);
  nds.slot2.toast = await evaluate("Array.from(document.querySelectorAll('.toast')).map((t) => t.textContent).join('|')");
  await evaluate("(() => { const s = document.querySelector('[data-slot2]'); s.value = 'rumble'; s.dispatchEvent(new Event('change')); })()");
  await sleep(800);
  nds.slot2.playing = await evaluate("({ fps: document.querySelector('.toolbar-fps').textContent, playing: !document.querySelector('.player').classList.contains('hidden') })");
  // The save chip can be named, and the console settings (kept in the
  // firmware image) survive closing and reopening their dialog.
  nds.saveTypes = await evaluate("document.querySelector('[data-save-type]').options.length");
  await evaluate("document.querySelector('[data-action=ds-settings]').click(); true");
  await sleep(600);
  nds.dsSettings = await evaluate("(() => { const d = document.querySelector('.ds-settings'); const open = !d.closest('.modal-backdrop').classList.contains('hidden'); const name = d.querySelector('[data-ds=nickname]'); const before = name.value; name.value = 'TESTER'; d.querySelector('[data-ds=language]').value = '2'; d.querySelector('[data-action=save]').click(); return { open, before }; })()");
  await sleep(1200);
  nds.dsSettings.toast = await evaluate("Array.from(document.querySelectorAll('.toast')).map((t) => t.textContent).join('|')");
  await evaluate("document.querySelector('[data-action=ds-settings]').click(); true");
  await sleep(600);
  nds.dsSettings.after = await evaluate("(() => { const d = document.querySelector('.ds-settings'); const r = { name: d.querySelector('[data-ds=nickname]').value, language: d.querySelector('[data-ds=language]').value, note: d.querySelector('.ds-firmware-note').textContent }; d.querySelector('[data-action=close]').click(); return r; })()");
  console.log(`ds: ${JSON.stringify(nds)}`);
  // Playing together on DSs: a second window opens the same game and joins.
  // Both consoles then run in step within wireless range of each other, and
  // the pen travels with the keys: a tap on the host's bottom screen closes
  // the help page on the guest's console too.
  await openLinkDialog({ evaluate });
  await evaluate("document.querySelector('[data-action=host]').click(); true");
  await sleep(400);
  const dsCode = await evaluate("document.querySelector('.link-code').textContent");
  const dsGuest = await newWindow(url);
  await sleep(1500);
  await dsGuest.evaluate("document.querySelector('.tab[data-tab=nds]').click(); document.querySelector('.rom-list[data-system=nds] .rom-main').click(); true");
  await sleep(1500);
  await openLinkDialog(dsGuest);
  await dsGuest.evaluate(
    `document.querySelector('.link-input').value = ${JSON.stringify(dsCode)}; document.querySelector('[data-action=join-form]').requestSubmit(); true`,
  );
  await sleep(1500);
  nds.link = { modeHidden: await evaluate("document.querySelector('.link-mode').classList.contains('hidden')") };
  await evaluate("document.querySelector('[data-action=start]').click(); true");
  await sleep(6000);
  nds.link.host = await linkState();
  nds.link.guest = await linkState(dsGuest);
  const spot = await evaluate("(() => { const r = document.querySelector('.screen').getBoundingClientRect(); return { tapX: r.left + (r.width * 243.5) / 256, tapY: r.top + (r.height * (192 + 10.5)) / 384 }; })()");
  Object.assign(nds, spot);
  nds.link.guestInkBefore = await bottomInk(dsGuest);
  await tap("pointerdown", 1);
  await sleep(250);
  await tap("pointerup", 0);
  await sleep(3000);
  // The guest's own console is untouched (WordleDS is not a multiplayer game);
  // watching player 1's console from the guest's machine shows the tap.
  nds.link.guestOwnInkAfter = await bottomInk(dsGuest);
  await dsGuest.evaluate("(() => { const s = document.querySelector('[data-view]'); s.value = '0'; s.dispatchEvent(new Event('change')); return s.value; })()");
  await sleep(800);
  nds.link.guestInkAfter = await bottomInk(dsGuest);
  nds.link.tapReachedGuest =
    Math.abs(nds.link.guestInkAfter - nds.link.guestInkBefore) > nds.link.guestInkBefore * 0.2 &&
    Math.abs(nds.link.guestOwnInkAfter - nds.link.guestInkBefore) < nds.link.guestInkBefore * 0.05;
  nds.link.after = { host: await linkState(), guest: await linkState(dsGuest) };
  console.log(`ds link: ${JSON.stringify(nds.link)}`);
  await dsGuest.closeWindow();
  await sleep(800);
  await evaluate("document.querySelector('[data-action=back]').click(); true");
  await sleep(400);
  await evaluate("document.querySelector('.modal-backdrop:not(.hidden) [data-action=confirm]')?.click(); true");
  for (let i = 0; i < 24 && !(await evaluate("document.querySelector('.player').classList.contains('hidden')")); i++) await sleep(250);
  await sleep(500);
}

// PlayStation: its own part, once (lag between players changes nothing there).
const ps1Wrong = laggy ? [] : await checkPs1(page, join(dirname(screenshot), "smoke-ps1"));

const problems = logs.filter((l) => /^(error|exception)/.test(l));
const landingOk = (l) =>
  l.activeTab === "GBA" &&
  !l.gbcHidden &&
  l.addLabel === "Add a .gba ROM" &&
  l.popHiddenBefore &&
  l.popOpensOnTap &&
  l.popClosesOutside &&
  l.kbd === 12 &&
  l.helpOverflow <= 0 &&
  l.pageOverflow <= 0;
dumpLogs();
close();
// Each check is true when something is wrong. A failed one is printed as its own
// source, so a red CI log names the cause; one that throws has failed too.
const checks = [
  () => problems.length,
  () => ps1Wrong.length,
  () => litPixels === 0,
  () => !/\d+ fps/.test(fps),
  () => savedToast !== "State 1 saved",
  () => loadedToast !== "State 1 loaded",
  () => slotBefore,
  () => !slotAfter,
  () => lcdWhite !== 248,
  () => halfWhite !== 251,
  () => rawWhite !== 255,
  () => !controller.present,
  () => controller.active,
  () => controller.disabled,
  () => !picker.open,
  () => (pads.length === 0 ? picker.options[0] !== "No controller detected" : picker.options.length !== pads.length || picker.options.includes("No controller detected")),
  () => !modal.open,
  () => modal.rows !== 14,
  () => !modalClosed,
  () => keyboardRows !== 14,
  () => fastForwardLabel !== "F",
  () => !fastActive,
  () => !fastReleased,
  () => phone.portrait.layout !== "gbasp",
  () => JSON.stringify(phone.portrait.dpad) !== "[64,16,16,64,0]",
  () => phone.landscape.layout !== "gba",
  () => !phone.portrait.touchShown,
  () => phone.portrait.overflow > 0,
  () => phone.landscape.overflow > 0,
  () => phone.portrait.shoulderMisalignment > 1,
  () => phone.landscape.shoulderMisalignment > 1,
  () => phone.portrait.groupMisalignment > 1,
  () => phone.landscape.groupMisalignment > 1,
  () => phone.portrait.toolbarIcons < 6,
  () => phone.portrait.drawer,
  () => !phone.portrait.toolbarShown,
  () => phone.portrait.fabShown,
  () => !phone.portrait.selectLeftOfStart,
  () => !phone.portrait.pillsSameRow,
  () => !phone.portrait.editor.editing,
  () => phone.portrait.editor.handles !== 7,
  () => !phone.portrait.editor.cancelled,
  () => !phone.landscape.drawer,
  () => phone.landscape.toolbarShown,
  () => !phone.landscape.fabShown,
  () => !phone.landscape.selectLeftOfStart,
  () => !phone.landscape.pillsSameRow,
  () => !phone.landscape.pillsHugScreen,
  () => !(xfer.dialog.open && !xfer.dialog.playing && xfer.dialog.game === "big" && xfer.dialog.saveChecked && /4 KB/.test(xfer.dialog.saveInfo) && xfer.code.length === 8 && xfer.qr && xfer.removed),
  () => xfer.back.name !== "big",
  () => !(xfer.ring.holding && xfer.ring.hold > 0.2 && xfer.ring.hold < 0.8 && !xfer.ring.after),
  () => xfer.typed !== "zx",
  () => !(xfer.words.host.split(" ").length === 3 && xfer.words.host === xfer.words.guest),
  () => !(xfer.offer.choices.includes("add*") && xfer.offer.save === true && /^Save "Save 1" from .+ \(4 KB\)$/.test(xfer.offer.saveLabel)),
  // The receiver has no save of the game yet: nothing to replace, so no choice is offered.
  () => !(xfer.offer.saveWhere === "It becomes a save of the game here, and the picked one." && xfer.offer.saveRadios === 0),
  () => !(/Received the ROM and the save/.test(xfer.guestStatus) && /Sent/.test(xfer.hostStatus)),
  () => !(xfer.back.listed && xfer.back.saveLength === 4096 && xfer.back.saveByte === 0x5a && xfer.back.synced && xfer.markBefore === 0 && xfer.markAfter === 1),
  () => (nds && !(nds.listed === 1 && nds.system === "nds" && nds.width === 256 && nds.height === 384 && nds.xyShown && nds.tapChangedScreen)),
  () => (nds && !(nds.slot2.shown && nds.slot2.options.length === 3 && /hello inserted in the GBA slot/.test(nds.slot2.toast) && nds.slot2.playing.playing)),
  () => (nds &&
    !(nds.saveTypes === 12 && nds.dsSettings.open && nds.dsSettings.before === "PIPIT" && /Console settings saved/.test(nds.dsSettings.toast) &&
      nds.dsSettings.after.name === "TESTER" && nds.dsSettings.after.language === "2" && /your firmware image/.test(nds.dsSettings.after.note))),
  () => (nds &&
    !(nds.link.modeHidden && nds.link.host.linked && nds.link.guest.linked && nds.link.guest.frame >= 100 && nds.link.tapReachedGuest &&
      nds.link.after.host.linked && nds.link.after.guest.linked && nds.link.after.guest.frame > nds.link.guest.frame)),
  () => phone.landscape.shoulderWidthRatio < 0.9,
  () => !phone.landscape.editor.editing,
  () => phone.landscape.editor.handles !== 7,
  () => Math.abs(phone.landscape.editor.moved - 40) > 2,
  () => !phone.landscape.editor.savedCustom,
  () => phone.landscape.editor.savedEditing,
  () => Math.abs(phone.landscape.editor.savedMoved - 40) > 2,
  () => phone.landscape.editor.resetCustom,
  () => !phone.landscape.drawerOpen,
  () => phone.landscape.drawerTitle !== romTitle,
  () => phone.landscape.drawerActions < 5,
  () => !phone.landscape.drawerClosed,
  () => !/toast-in/.test(toastAnimation),
  () => !toastGone,
  () => !landingOk(landing),
  () => !/^Pipit \d+\.\d+\.\d+\+\d{14}\.([0-9a-f]{7}(-dirty)?|local)$/.test(landing.version),
  () => !landingOk(landingPhone),
  () => (gb &&
    (gb.listed !== 1 || gb.system !== "gbc" || gb.width !== 160 || gb.height !== 144 || gb.lit === 0 || !gb.shouldersHidden ||
      !gb.link.host.linked || !gb.link.guest.linked || !/2 players/.test(gb.link.host.statsText) || gb.link.guest.frame < 100)),
  () => !lobby.canStart,
  () => !/copied/.test(codeStatus),
  () => !linkHost.linked,
  () => !linkGuest.linked,
  () => !linkGuest2.linked,
  () => linkHost.waiting,
  () => linkGuest.waiting,
  () => linkGuest2.waiting,
  () => !linkHost.pill,
  () => !/^\d+\/\d+$/.test(linkHost.pillText),
  () => !statsOpened.statsOpen,
  () => statsClosed.statsOpen,
  () => !/3 players, you are player 1/.test(statsOpened.statsText),
  () => !/Wireless Adapters/.test(statsOpened.statsText),
  () => !/started: 3 players, delay \d+/.test(sessionLog),
  () => !/frame \d+ · delay \d+ · ping \d+ ms · rollbacks \d+ · \d+ fps/.test(sessionLog),
  () => !/Wireless Adapters/.test(linkGuest2.statsText),
  () => /Session over/.test(linkHost.toast),
  () => !linkAfterKeys.linked,
  () => !whileWatching.linked,
  () => !sides.shown,
  () => sides.count !== 2,
  () => sides.lit.some((n) => n === 0),
  () => sides.overlap,
  () => whileWatching.frame <= linkAfterKeys.frame,
  () => (laggy && (linkAfterKeys.delay <= linkHost.delay || linkAfterKeys.rollbacks < 1)),
  () => !leaveAsked,
  () => !hostAfterLeave.library,
  () => !/player left/.test(hostAfterLeave.toast),
  () => !guest2AfterLeave.library,
];
const failed = checks.filter((check) => {
  try {
    return check();
  } catch {
    return true;
  }
});
if (failed.length) {
  for (const check of failed) console.error(`FAILED CHECK: ${check.toString().slice("() => ".length)}`);
  console.error("SMOKE TEST FAILED");
  process.exit(1);
}
console.log("SMOKE TEST PASSED");
process.exit(0);
