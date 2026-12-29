// The part of the PlayStation web check that plays Pipit's controller and memory
// card program (ps1-save-demo.mjs): keyboard, controller and touch, a save that is
// there again after a reload, the request log, and the player's own BIOS file, with
// an image made here. Called by ps1-web-check.mjs.

import { existsSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { sleep } from "./cdp.mjs";
import { Assembler, REG } from "./ps1-asm.mjs";
import { BUTTONS, CARD_BLOCK, FIELD, LIT, MARK, SAVE_NAME, START } from "./ps1-save-demo.mjs";

const NAMES = Object.keys(BUTTONS);
/** 16 blocks of 8 KB (PSF-4101). */
const CARD_SIZE = 128 * 1024;
/** The console's BIOS memory: 512 KB at 1FC00000h (psx-spx, "Memory Map"; docs/sources.md). */
const BIOS_SIZE = 512 * 1024;

/** The keys the PlayStation starts with: `code`, `key` and the Windows number of each. */
const KEYS = {
  select: ["Backspace", "Backspace", 8], start: ["Enter", "Enter", 13],
  up: ["ArrowUp", "ArrowUp", 38], right: ["ArrowRight", "ArrowRight", 39], down: ["ArrowDown", "ArrowDown", 40], left: ["ArrowLeft", "ArrowLeft", 37],
  l1: ["KeyA", "a", 65], r1: ["KeyS", "s", 83], l2: ["KeyE", "e", 69], r2: ["KeyD", "d", 68],
  cross: ["KeyX", "x", 88], circle: ["KeyZ", "z", 90], square: ["KeyQ", "q", 81], triangle: ["KeyW", "w", 87],
};
/** The browser's number of each button on a controller. */
const PAD = { cross: 0, circle: 1, square: 2, triangle: 3, l1: 4, r1: 5, l2: 6, r2: 7, select: 8, start: 9, up: 12, down: 13, left: 14, right: 15 };
/** Where each is on the screen, and which way from its middle to touch. */
const TOUCH = {
  cross: [".tbtn-b"], circle: [".tbtn-a"], square: [".tbtn-y"], triangle: [".tbtn-x"],
  l1: [".touch-left .tbtn-shoulder"], r1: [".touch-right .tbtn-shoulder"], l2: [".touch-left .tbtn-trigger"], r2: [".touch-right .tbtn-trigger"],
  select: [".tbtn-select"], start: [".tbtn-start"],
  up: [".dpad", 0, -0.35], down: [".dpad", 0, 0.35], left: [".dpad", -0.35, 0], right: [".dpad", 0.35, 0],
};

/** In the page: what the program shows. The chip keeps the upper 5 of a colour's 8 bits. */
const SEEN = `(() => {
  const canvas = document.querySelector('.screen');
  if (canvas.width !== 320 || canvas.height !== 240) return null;
  const { data } = canvas.getContext('2d').getImageData(0, 0, 320, 240);
  const is = (x, y, rgb) => rgb.every((c, i) => Math.abs(data[(y * 320 + x) * 4 + i] - c) <= 8);
  const find = (rgb) => {
    for (let y = ${FIELD.top}; y < ${FIELD.bottom + FIELD.size}; y++) for (let x = ${FIELD.left}; x < ${FIELD.right + FIELD.size}; x++) if (is(x, y, rgb)) return [x, y];
    return null;
  };
  const white = find([255, 255, 255]);
  return {
    square: white && [white[0] - ${FIELD.inset}, white[1] - ${FIELD.inset}],
    mark: find(${JSON.stringify(MARK)}),
    card: Object.entries(${JSON.stringify(CARD_BLOCK.colors)}).find(([, rgb]) => is(${CARD_BLOCK.x}, ${CARD_BLOCK.y}, rgb))?.[0] ?? null,
    lit: Object.entries(${JSON.stringify(BUTTONS)}).filter(([, { x, y }]) => is(x, y, ${JSON.stringify(LIT)})).map(([name]) => name).join(),
  };
})()`;

/** A colour nothing else here shows, as the made-up BIOS fills the screen with it. */
const BIOS_COLOR = [160, 32, 200];

/** An image that is no BIOS of anyone: it fills the screen with one colour and
 * stays there. Registers and commands are psx-spx's, as in ps1-save-demo.mjs: reset, 320
 * by 240, the shown area, screen on, then a fill (02h). */
function madeUpBios() {
  const { S0, T0, ZERO } = REG;
  const a = new Assembler();
  a.li(S0, 0x1f801000);
  for (const [port, word] of [
    [0x814, 0x00000000], [0x814, 0x08000001], [0x814, 0x05000000], [0x814, 0x06000000 | 0x260 | ((0x260 + 2560) << 12)], [0x814, 0x07000000 | 0x10 | ((0x10 + 240) << 10)], [0x814, 0x03000000],
    [0x810, 0x02000000 | BIOS_COLOR[0] | (BIOS_COLOR[1] << 8) | (BIOS_COLOR[2] << 16)], [0x810, 0], [0x810, 320 | (240 << 16)],
  ]) {
    a.li(T0, word);
    a.sw(T0, port, S0);
  }
  a.label("stay");
  a.beq(ZERO, ZERO, "stay");
  const image = Buffer.alloc(BIOS_SIZE);
  a.finish().forEach((word, i) => image.writeUInt32LE(word, i * 4));
  return image;
}

/** `tools` are the helpers of ps1-web-check.mjs. It starts and ends in the library, on the PS1 tab. */
export async function checkControls(page, folder, tools) {
  const { send, evaluate, pressKey, onEvent } = page;
  const { check, until, shot, run, click, toLibrary, write } = tools;
  const NAME = "pipit-controller-card";

  /** Waits until what the program shows passes `ok`, and returns it. */
  const seen = async (ok, tries = 40) => {
    let last = null;
    for (let i = 0; i < tries; i++) {
      last = await evaluate(SEEN);
      if (last && ok(last)) break;
      await sleep(50);
    }
    return last;
  };
  const key = (type, name) => {
    const [code, key, number] = KEYS[name];
    return send("Input.dispatchKeyEvent", { type, code, key, windowsVirtualKeyCode: number });
  };
  const holding = { press: (name) => key("keyDown", name), release: (name) => key("keyUp", name) };
  /** Holds each button in turn and says which did not light it alone, or stayed lit. */
  const tryAll = async ({ press, release }) => {
    const bad = [];
    for (const name of NAMES) {
      await press(name);
      const held = await seen((s) => s.lit === name);
      await release(name);
      const after = await seen((s) => s.lit === "");
      if (held?.lit !== name || after?.lit !== "") bad.push([name, held?.lit, after?.lit]);
    }
    return bad;
  };
  const waitForToast = (pattern) => until(`${pattern}.test(document.querySelector('.toast')?.textContent ?? '')`);
  const saves = (name = NAME) => evaluate(`window.pipit.listRoms().then((all) => window.pipit.listSaves(all.find((e) => e.name === '${name}').id))`);
  /** Presses a button that opens a file chooser, and gives it `file`. */
  const choose = async (selector, file) => {
    await send("Page.setInterceptFileChooserDialog", { enabled: true });
    let chooser = null;
    const stop = onEvent((message) => {
      if (message.method === "Page.fileChooserOpened") chooser = message.params;
    });
    await send("Runtime.evaluate", { expression: `document.querySelector('${selector}').click()`, userGesture: true });
    for (let i = 0; i < 40 && !chooser; i++) await sleep(50);
    stop();
    if (chooser) await send("DOM.setFileInputFiles", { files: [file], backendNodeId: chooser.backendNodeId });
    await send("Page.setInterceptFileChooserDialog", { enabled: false });
    return chooser !== null;
  };

  check("the controller program starts, on Pipit's BIOS, with no file asked for", await run(NAME, "true"));
  const first = await seen((s) => s.square && s.lit === "");
  check("it finds no save on a new memory card", first?.card === "none" && first.mark === null && first.square?.join() === `${START.x},${START.y}`, first);
  await click("[data-action=request-log]");
  await until("!document.querySelector('.request-log').closest('.modal-backdrop').classList.contains('hidden')");
  check("the request log says that nothing was unknown", /^Nothing so far/.test(await evaluate("document.querySelector('.request-log p').textContent")));
  await click(".request-log .btn-primary");

  let bad = await tryAll(holding);
  check("keyboard: every key presses its own button", bad.length === 0, bad);
  const before = await seen((s) => s.lit === "");
  await holding.press("right");
  await sleep(300);
  await holding.release("right");
  const moved = await seen((s) => s.lit === "");
  check("keyboard: the square moves", moved.square[0] > before.square[0] + 10 && moved.square[1] === before.square[1], { before, moved });

  // A controller that the browser reports, made here: the check has no real one.
  await evaluate(`(() => {
    const pad = { index: 0, id: 'Check pad', connected: true, mapping: 'standard', timestamp: 0, axes: [0, 0, 0, 0], buttons: Array.from({ length: 17 }, () => ({ pressed: false, value: 0 })) };
    window.checkPad = pad;
    navigator.getGamepads = () => [pad];
    window.dispatchEvent(new Event('gamepadconnected'));
  })()`);
  const padButton = (name, down) => evaluate(`window.checkPad.buttons[${PAD[name]}] = { pressed: ${down}, value: ${down ? 1 : 0} }; true`);
  // The first press wakes it.
  await padButton("select", true);
  await sleep(200);
  await padButton("select", false);
  bad = await tryAll({ press: (name) => padButton(name, true), release: (name) => padButton(name, false) });
  check("controller: every button is where the console has it", bad.length === 0, bad);
  await evaluate("window.checkPad.axes = [-1, 0, 0, 0]; true");
  const stick = await seen((s) => s.lit === "left");
  await evaluate("window.checkPad.axes = [0, 0, 0, 0]; true");
  check("controller: the left stick works as the D-pad", stick.lit === "left", stick);
  await evaluate("navigator.getGamepads = () => []; window.dispatchEvent(new Event('gamepaddisconnected')); true");

  // The names in both windows are the console's, with Pipit's own pictures.
  await click("[data-action=keyboard]");
  const listed = await evaluate("(() => { const w = document.querySelector('[aria-labelledby=keyboard-settings-title]'); return { names: Array.from(w.querySelectorAll('.mapping-key')).map((e) => e.textContent.trim()).join(), pictures: w.querySelectorAll('.mapping-key svg').length }; })()");
  check("the keyboard settings name the console's buttons", listed.names.startsWith("Cross,Circle,Square,Triangle,L1,R1,L2,R2,Start,Select,") && listed.pictures === 4, listed);
  await shot("smoke-ps1-keys.png");
  await click("[aria-labelledby=keyboard-settings-title] .btn-primary");

  // Touch, on a phone in both directions.
  const touch = async (type, points) => send("Input.dispatchTouchEvent", { type, touchPoints: points });
  const fingers = {
    press: async (name) => {
      const [selector, dx = 0, dy = 0] = TOUCH[name];
      const box = await evaluate(`(() => { const b = document.querySelector('${selector}').getBoundingClientRect(); return [b.x, b.y, b.width, b.height]; })()`);
      await touch("touchStart", [{ x: box[0] + box[2] * (0.5 + dx), y: box[1] + box[3] * (0.5 + dy) }]);
    },
    release: () => touch("touchEnd", []),
  };
  // The limits are Pipit's own. A button is at least 40 by 20: the style sheet's smallest
  // are 56 wide (L1 to R2) and 28 high (Start, Select), so less means one was squeezed. The
  // picture is over 200 high: measured here, it is 292 upright and 360 on its side.
  for (const [name, width, height] of [["upright", 390, 844], ["on its side", 844, 390]]) {
    await tools.phone(width, height);
    bad = await tryAll(fingers);
    check(`touch, phone ${name}: every button works`, bad.length === 0, bad);
    const layout = await evaluate(`(() => {
      const parts = Array.from(document.querySelectorAll('.player:not(.hosted-player) .touch :is(.tbtn-shoulder, .tbtn-trigger, .pad, .tbtn-pill)')).map((e) => e.getBoundingClientRect());
      const screen = document.querySelector('.screen').getBoundingClientRect();
      const over = (a, b) => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
      return { parts: parts.length, outside: parts.filter((b) => b.left < 0 || b.top < 0 || b.right > innerWidth + 1 || b.bottom > innerHeight + 1 || b.width < 40 || b.height < 20).length,
        overlaps: [...parts, screen].flatMap((a, i, all) => all.slice(i + 1).filter((b) => over(a, b))).length,
        discs: Array.from(document.querySelectorAll('.player:not(.hosted-player) .touch .pad')).map((e) => Math.round(e.getBoundingClientRect().width)), shape: Math.abs(screen.width / screen.height - 4 / 3) < 0.01, height: Math.round(screen.height), overflow: document.documentElement.scrollWidth - innerWidth,
        pictures: Array.from(document.querySelectorAll('.abpad svg')).filter((e) => e.getClientRects().length).length };
    })()`);
    check(`touch, phone ${name}: nothing overlaps or sticks out`, layout.parts === 8 && !layout.outside && !layout.overlaps && layout.shape && layout.height > 200 && layout.overflow <= 0 && layout.pictures === 4, layout);
    await shot(`smoke-ps1-phone-${width > height ? "wide" : "tall"}.png`);
  }
  await click("[data-action=edit-layout]");
  const handles = await evaluate("document.querySelectorAll('.edit-box').length");
  await click("[data-edit=done]");
  const kept = await evaluate(`(() => { const s = document.querySelector('.stage'); return s.classList.contains('custom') && !s.classList.contains('editing'); })()`);
  bad = await tryAll(fingers);
  check("touch: an arranged layout has all nine parts, and works", handles === 9 && kept && bad.length === 0, { handles, kept, bad });
  await click("[data-action=edit-layout]");
  await click("[data-edit=reset]");
  await tools.phone(null);

  // Save where the square is now, then find it again on a page that has started anew.
  await holding.press("up");
  await sleep(200);
  await holding.release("up");
  const place = (await seen((s) => s.lit === "")).square;
  // Held for some frames, as a person would: the program looks once a frame.
  await holding.press("cross");
  await seen((s) => s.lit === "cross");
  await holding.release("cross");
  const saved = await seen((s) => s.mark?.join() === place.join() || s.card === "failed", 100);
  check("it saves to the memory card", saved.card === "saved" && saved.mark?.join() === place.join(), { saved, place });
  await shot("smoke-ps1-saved.png");

  // A state brings the place back.
  await pressKey("F1", "F1", 112, 8);
  await waitForToast("/^State 1 saved$/");
  await holding.press("left");
  await sleep(300);
  await holding.release("left");
  const away = (await seen((s) => s.lit === "")).square;
  await pressKey("F1", "F1", 112);
  const back = (await seen((s) => s.square?.join() === place.join())).square;
  check("a save state brings the square back", away.join() !== place.join() && back.join() === place.join(), { away, back, place });
  await toLibrary();
  await sleep(300);
  const list = await saves();
  // A card starts with MC (PSF-4102); frame 1, at 128, has the first file's name at 0Ah (PSF-4104).
  const card = await evaluate(`window.pipit.listRoms().then((all) => window.pipit.getSave(all.find((e) => e.name === '${NAME}').id)).then((d) => { const b = new Uint8Array(d); return { size: b.length, mark: String.fromCharCode(b[0], b[1]), name: String.fromCharCode(...b.slice(128 + 10, 128 + 10 + ${SAVE_NAME.length})) }; })`);
  check("the library keeps one save, a whole memory card with the file on it", list.length === 1 && card.size === CARD_SIZE && card.mark === "MC" && card.name === SAVE_NAME, card);

  await send("Page.reload");
  await sleep(500);
  await until("document.readyState === 'complete' && !!window.pipit && document.querySelectorAll('.rom-main').length > 0", 100);
  await click(".tab[data-tab=ps1]");
  await run(NAME, "true");
  const found = await seen((s) => s.card === "found" || s.card === "failed", 100);
  check("after a reload of the page the save is found, and the square is back on it", found?.card === "found" && found.square?.join() === place.join() && found.mark?.join() === place.join(), { found, place });
  await shot("smoke-ps1-found.png");

  // The card as a file: out, and in again; anything else is refused.
  const downloads = join(folder, "exports");
  rmSync(downloads, { recursive: true, force: true });
  await send("Page.setDownloadBehavior", { behavior: "allow", downloadPath: downloads });
  await click("[data-action=export]");
  const exported = join(downloads, `${NAME}.mcr`);
  for (let i = 0; i < 50 && !existsSync(exported); i++) await sleep(100);
  check("the card is exported as a file of 128 KB", existsSync(exported) && readFileSync(exported).length === CARD_SIZE, existsSync(downloads) ? readdirSync(downloads) : []);
  await choose("[data-action=import]", write("no-card.sav", new Uint8Array(512)));
  check("a file that is no memory card is refused", await waitForToast("/not a PlayStation memory card/"));
  check("and the save is as it was", (await saves()).map((s) => s.size).join() === String(CARD_SIZE));
  await toLibrary();

  // The player's own BIOS file.
  const bios = (selector) => `.bios-setting ${selector}`;
  const which = () => evaluate(`document.querySelector('${bios("[data-bios=which]")}').textContent`);
  const stored = () => evaluate(`new Promise((resolve) => {
    const open = indexedDB.open('pipit');
    open.onsuccess = () => {
      const db = open.result, hits = [];
      const names = Array.from(db.objectStoreNames);
      const t = db.transaction(names);
      for (const name of names) t.objectStore(name).openCursor().onsuccess = (e) => {
        const at = e.target.result;
        if (!at) return;
        for (const v of [at.value, ...Object.values(at.value ?? {})]) if (v instanceof ArrayBuffer && v.byteLength === ${BIOS_SIZE}) hits.push(name + ':' + String(at.key));
        at.continue();
      };
      t.oncomplete = () => { db.close(); resolve(hits); };
    };
  })`);
  check("Pipit's own BIOS is what is used", (await which()) === "Pipit's own" && (await stored()).length === 0);
  await evaluate("document.querySelector('.bios-setting').open = true; true");
  await choose(bios("[data-action=choose-bios]"), write("no-bios.bin", new Uint8Array(1000)));
  check("a file of another size is refused as a BIOS", (await until(`/not a PlayStation BIOS/.test(document.querySelector('${bios("[data-error=bios]")}').textContent)`)) && (await which()) === "Pipit's own");
  await choose(bios("[data-action=choose-bios]"), write("made-up-bios.bin", madeUpBios()));
  check("a BIOS file can be set", (await until(`document.querySelector('${bios("[data-bios=which]")}').textContent === 'your own file'`)) && (await stored()).length === 1, await stored());
  await shot("smoke-ps1-bios.png");
  const isBiosColor = `(() => { const c = document.querySelector('.screen'); const d = c.getContext('2d').getImageData(c.width >> 1, c.height >> 1, 1, 1).data; return ${JSON.stringify(BIOS_COLOR)}.every((v, i) => Math.abs(v - d[i]) <= 8); })()`;
  await run(NAME, "true");
  check("programs start on it", await until(isBiosColor));
  await pressKey("F2", "F2", 113, 8);
  await waitForToast("/^State 2 saved$/");
  await toLibrary();
  await click(bios("[data-action=remove-bios]"));
  await until(`document.querySelector('${bios("[data-bios=which]")}').textContent !== 'your own file'`);
  check("and be removed again, with nothing of it left", (await which()) === "Pipit's own" && (await stored()).length === 0, await stored());
  await run(NAME, "true");
  const again = await seen((s) => s.card === "found");
  check("then Pipit's own starts programs again, and the save is still there", again?.card === "found", again);
  await pressKey("F2", "F2", 113);
  check("a state of the other BIOS is refused with the reason", await waitForToast("/made with another BIOS/"));
  check("and the program goes on", (await seen((s) => s.card === "found"))?.card === "found");
  await toLibrary();
}
