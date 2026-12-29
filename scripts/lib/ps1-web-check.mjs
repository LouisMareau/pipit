// The PlayStation part of the web check (scripts/smoke-web.mjs), played with
// Pipit's own programs (ps1-demo.mjs, ps1-cube.mjs): adding them as a player
// would, both frame rates, a save state, what is hidden, a turning 3D model, a
// refused file and a program that stops.

import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { sleep } from "./cdp.mjs";
import { ps1Cube } from "./ps1-cube.mjs";
import { ps1Demo, RATE_BLOCK, SQUARE } from "./ps1-demo.mjs";

/** How far the measured pace may be from the console's. */
const TOLERANCE = 0.02;
const RATES = { 60: 59.83, 50: 49.76 };
/**
 * The 3D model after this many pictures, and that picture as `PICTURE` sums it up.
 * To record a new one, look at `smoke-ps1-cube.png` first: is it drawn right?
 */
const MODEL = { pictures: 100, sum: 3852900604 };

/** In the page: the left edge of the moving square, -1 when it is not on the screen. */
const SQUARE_X = `(() => {
  const canvas = document.querySelector('.screen');
  const row = canvas.getContext('2d').getImageData(0, ${SQUARE.y + 4}, canvas.width, 1).data;
  for (let x = 0; x < canvas.width; x++) if (row[x * 4] === 255 && row[x * 4 + 1] === 255 && row[x * 4 + 2] === 255) return x;
  return -1;
})()`;

/** In the page: how many pixels a second the square moves, over four seconds. */
const PACE = `new Promise((resolve) => {
  let start = 0, last = 0, moved = 0;
  const look = () => {
    const now = performance.now(), x = ${SQUARE_X};
    if (start) moved += (x - last + ${SQUARE.wrap}) % ${SQUARE.wrap};
    else start = now;
    last = x;
    if (now - start < 4000) requestAnimationFrame(look);
    else resolve((moved * 1000) / (now - start));
  };
  look();
})`;

/** In the page: every pixel of the picture as one number (FNV-1a). */
const PICTURE = `(() => {
  const canvas = document.querySelector('.screen');
  let h = 0x811c9dc5;
  for (const b of canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data) h = Math.imul(h ^ b, 0x01000193) >>> 0;
  return h;
})()`;

/** In the page: what of the player is shown, by selector. */
const SHOWN = `(() => {
  const menu = document.querySelector('.menu'), panel = document.querySelector('.game-settings');
  const [menuWas, panelWas] = [menu.className, panel.className];
  menu.classList.remove('hidden');
  panel.classList.remove('hidden');
  const shown = (selector) => Array.from(document.querySelectorAll('.player ' + selector)).some((e) => e.getClientRects().length > 0);
  const all = (selectors) => Object.fromEntries(selectors.map((s) => [s, shown(s)]));
  const result = {
    // What would do nothing for a PlayStation program.
    useless: all(['[data-action=ask-works]', '[data-action=link]', '[data-setting=sideScreens]', '.touch', '.controller-toggle', '[data-action=settings]', '[data-action=keyboard]', '[data-action=export]', '[data-action=import]', '[data-setting=touchLayout]', '[data-action=edit-layout]', '[data-setting=alwaysShowTouch]', '.ds-only']),
    kept: all(['[data-action=back]', '[data-action=pause]', '[data-action=fast]', '[data-action=shot]', '[data-action=save-state]', '[data-action=load-state]', '[data-setting=integerScale]', '[data-action=fullscreen]']),
    headings: Array.from(menu.querySelectorAll('h4')).filter((h) => h.getClientRects().length).map((h) => h.textContent),
  };
  menu.className = menuWas;
  panel.className = panelWas;
  return result;
})()`;

/**
 * Runs the check in the library of `page` (what `launch` returned) and leaves the
 * page there. Files and screenshots go into `folder`. Returns what was wrong.
 */
export async function checkPs1(page, folder) {
  const { send, evaluate, pressKey } = page;
  const wrong = [];
  const check = (name, ok, seen) => {
    console.log(`ps1: ${ok ? "ok" : "WRONG"}: ${name}${seen === undefined ? "" : ` (${JSON.stringify(seen)})`}`);
    if (!ok) wrong.push(`ps1: ${name}`);
  };
  /** Waits until `expression` is true in the page. */
  const until = async (expression) => {
    for (let i = 0; i < 40; i++) {
      if (await evaluate(expression)) return true;
      await sleep(100);
    }
    return false;
  };
  const shot = async (name) => writeFileSync(join(folder, name), Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64"));
  /** Starts a program and waits until `drawing`, by default the moving square, is true in the page. */
  const run = async (name, drawing = `${SQUARE_X} >= 0`) => {
    // The canvas keeps the last game's picture until the next one draws: wipe it.
    await evaluate("(() => { const c = document.querySelector('.screen'); c.getContext('2d').fillRect(0, 0, c.width, c.height); })()");
    await evaluate(`Array.from(document.querySelectorAll('.rom-list[data-system=ps1] .rom')).find((li) => li.querySelector('.rom-name').textContent === '${name}').querySelector('.rom-main').click(); true`);
    return until("document.querySelector('.player').dataset.system === 'ps1' && document.querySelector('.menu-title').textContent === '" + name + `' && ${drawing}`);
  };
  const click = (selector) => evaluate(`document.querySelector('${selector}').click(); true`);
  const toLibrary = async () => {
    await click("[data-action=back]");
    await until("document.querySelector('.player').classList.contains('hidden')");
  };

  mkdirSync(folder, { recursive: true });
  const write = (name, bytes) => {
    const path = resolve(folder, name);
    writeFileSync(path, bytes);
    return path;
  };
  // A Windows program starts with MZ.
  const windows = new Uint8Array(4096);
  windows.set([0x4d, 0x5a]);
  const files = [
    write("pipit-demo-60.exe", ps1Demo()),
    write("pipit-demo-50.psexe", ps1Demo({ hz: 50 })),
    write("pipit-demo-stops.exe", ps1Demo({ stopAfter: 30 })),
    write("pipit-cube.exe", ps1Cube()),
    write("pipit-cube-stops.exe", ps1Cube({ stopAfter: MODEL.pictures })),
    write("windows.exe", windows),
  ];

  await click(".tab[data-tab=ps1]");
  const { root } = await send("DOM.getDocument", { depth: 1 });
  const { nodeId } = await send("DOM.querySelector", { nodeId: root.nodeId, selector: "[data-panel=ps1] input[type=file]" });
  await send("DOM.setFileInputFiles", { nodeId, files });
  await until("document.querySelectorAll('.rom-list[data-system=ps1] .rom-main').length === 5");
  const panel = await evaluate(`(() => {
    const panel = document.querySelector('[data-panel=ps1]');
    return { text: panel.innerText, images: panel.querySelectorAll('img').length, error: panel.querySelector('.program-error').textContent,
      saves: panel.querySelectorAll('.has-saves').length, asks: panel.querySelectorAll('.rom-ask').length, gameKeys: Array.from(document.querySelectorAll('.game-key')).some((e) => e.getClientRects().length > 0),
      overflow: document.documentElement.scrollWidth - innerWidth, entries: panel.querySelectorAll('.rom-main').length };
  })()`);
  check("five programs added, without save files or \"Does this game work?\"", panel.entries === 5 && panel.saves === 0 && panel.asks === 0);
  check("a Windows program is refused with the reason", /windows\.exe is not a PlayStation program/.test(panel.error), panel.error);
  check("the panel says whose games, and that Pipit is not Sony's", /Your own games and programs\. Pipit is not connected to, affiliated with or endorsed by Sony\./.test(panel.text) && panel.images === 0);
  check("the library shows no game keys, and fits", !panel.gameKeys && panel.overflow <= 0);
  await evaluate("document.querySelector('.rom-list[data-system=ps1] .rom-main').dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true })); true");
  await sleep(300);
  check("a long press sends nothing", await evaluate("document.querySelector('.transfer-dialog').closest('.modal-backdrop').classList.contains('hidden')"));
  await shot("smoke-ps1-library.png");

  for (const hz of [60, 50]) {
    check(`${hz} Hz: the program draws`, await run(`pipit-demo-${hz}`));
    const picture = await evaluate(`(() => {
      const canvas = document.querySelector('.screen'), box = canvas.getBoundingClientRect(), stage = document.querySelector('.screen-box').getBoundingClientRect();
      return { size: [canvas.width, canvas.height], shape: box.width / box.height, inside: box.width <= stage.width + 1 && box.height <= stage.height + 1,
        block: Array.from(canvas.getContext('2d').getImageData(${RATE_BLOCK.x}, ${RATE_BLOCK.y}, 1, 1).data.slice(0, 3)) };
    })()`);
    // The chip keeps the upper 5 of a colour's 8 bits.
    const near = picture.block.every((c, i) => Math.abs(c - RATE_BLOCK.colors[hz][i]) <= 8);
    check(`${hz} Hz: size, 4:3 shape and colours`, picture.size.join() === `320,${hz === 50 ? 288 : 240}` && Math.abs(picture.shape - 4 / 3) < 0.01 && picture.inside && near, picture);
    // Another program busy on the computer can only slow it: the best of three counts.
    const paces = [];
    const right = (pace) => Math.abs(pace / RATES[hz] - 1) <= TOLERANCE;
    for (let i = 0; i < 3 && !paces.some(right); i++) paces.push(await evaluate(PACE));
    check(`${hz} Hz: the square moves at the console's pace`, paces.some(right), paces);
    await shot(`smoke-ps1-${hz}.png`);
    if (hz === 50) await toLibrary();
    else await playing();
  }

  async function playing() {
    const shown = await evaluate(SHOWN);
    check("nothing is offered that would do nothing", !Object.values(shown.useless).some(Boolean) && shown.headings.join() === "Save states,Settings", shown);
    check("the rest is there", Object.values(shown.kept).every(Boolean));

    // A state saved in a paused picture comes back to the same pixels.
    await click("[data-action=pause]");
    await sleep(300);
    const before = await evaluate(PICTURE);
    await pressKey("F1", "F1", 112, 8);
    check("a state is saved", await until("document.querySelector('.toast')?.textContent === 'State 1 saved'"));
    await click("[data-action=pause]");
    await sleep(700);
    await click("[data-action=pause]");
    await sleep(300);
    const between = await evaluate(PICTURE);
    await pressKey("F1", "F1", 112);
    await until("document.querySelector('.toast')?.textContent === 'State 1 loaded'");
    check("and loaded: the same picture", between !== before && (await until(`${PICTURE} === ${before}`)));
    await click("[data-action=pause]");
    await sleep(500);
    check("the program goes on from it", (await evaluate(PICTURE)) !== before);

    await click("[data-action=fast]");
    await sleep(2500);
    const fast = Number.parseInt(await evaluate("document.querySelector('.toolbar-fps').textContent"), 10);
    await click("[data-action=fast]");
    check("fast-forward is faster", fast > 75, fast);

    // A phone on its side: a touch screen, for which other consoles hide the toolbar.
    const phone = await onPhone(844, 390);
    check("on a phone: the toolbar, no touch controls, the picture large", !phone.touch && phone.toolbar && !phone.menuDisc && Math.abs(phone.shape - 4 / 3) < 0.01 && phone.height > 250 && phone.overflow <= 0, phone);
    await shot("smoke-ps1-phone.png");
    await offPhone();
    await toLibrary();
  }

  // The 3D model: it turns, and one exact picture of it is as recorded.
  const DRAWN = `(() => { const c = document.querySelector('.screen'), p = c.getContext('2d').getImageData(c.width / 2, 100, 1, 1).data; return p[0] + p[1] + p[2] > 0; })()`;
  check("3D: the model draws", await run("pipit-cube", DRAWN));
  check("3D: it turns", await turning());
  await shot("smoke-ps1-cube-turning.png");
  // Upright and on its side.
  for (const [width, height] of [[390, 844], [844, 390]]) {
    const phone = await onPhone(width, height);
    // As wide as an upright phone, or nearly as high as one on its side.
    const large = width < height ? phone.width > width * 0.9 : phone.height > 250;
    check(`3D: on a phone, ${width} x ${height}: whole, large and turning`, !phone.touch && phone.toolbar && Math.abs(phone.shape - 4 / 3) < 0.01 && large && phone.inside && phone.overflow <= 0 && (await turning()), phone);
    await shot(`smoke-ps1-cube-${width < height ? "upright" : "side"}.png`);
  }
  await offPhone();
  await toLibrary();
  await run("pipit-cube-stops", DRAWN);
  await until("!document.querySelector('.stopped-line').classList.contains('hidden')");
  const sum = await evaluate(PICTURE);
  check(`3D: picture ${MODEL.pictures} is the recorded one`, sum === MODEL.sum, sum);
  await shot("smoke-ps1-cube.png");
  await toLibrary();

  /** Whether four looks at the running program, a fifth of a second apart, see four pictures. */
  async function turning() {
    const seen = new Set();
    for (let i = 0; i < 4; i++) {
      seen.add(await evaluate(PICTURE));
      await sleep(200);
    }
    return seen.size === 4;
  }

  /** Makes the page a phone's, and tells how the player looks there. */
  async function onPhone(width, height) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 2, mobile: true });
    await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
    await send("Emulation.setEmulatedMedia", { features: [{ name: "pointer", value: "coarse" }, { name: "hover", value: "none" }] });
    await evaluate("window.dispatchEvent(new Event('resize')); true");
    await sleep(400);
    return evaluate(`(() => {
      const shown = (s) => document.querySelector(s).getClientRects().length > 0;
      const box = document.querySelector('.screen').getBoundingClientRect();
      return { touch: shown('.touch'), toolbar: shown('.toolbar'), menuDisc: shown('.menu-fab'), shape: box.width / box.height, width: box.width, height: box.height,
        inside: box.left >= -1 && box.top >= -1 && box.right <= innerWidth + 1 && box.bottom <= innerHeight + 1, overflow: document.documentElement.scrollWidth - innerWidth };
    })()`);
  }
  async function offPhone() {
    await send("Emulation.clearDeviceMetricsOverride");
    await send("Emulation.setTouchEmulationEnabled", { enabled: false });
    await send("Emulation.setEmulatedMedia", { features: [] });
    await evaluate("window.dispatchEvent(new Event('resize')); true");
  }

  await run("pipit-demo-stops");
  const LINE = "document.querySelector('.stopped-line')";
  await until(`!${LINE}.classList.contains('hidden')`);
  const stopped = await evaluate(`({ line: ${LINE}.innerText, square: ${SQUARE_X} })`);
  check("a program that stops says why and keeps its picture", /needs something Pipit does not do yet \(BIOS function FFh at A0h\)/.test(stopped.line) && stopped.square >= 0, stopped);
  await shot("smoke-ps1-stopped.png");
  // Frames that never come mean a frozen emulator after five seconds, but not here.
  await sleep(7000);
  check("and is not taken for a frozen one", await evaluate(`!document.querySelector('.player').classList.contains('hidden') && !${LINE}.classList.contains('hidden')`));
  await toLibrary();
  await run("pipit-demo-60");
  await sleep(300);
  check("the line is gone for the next program", await evaluate(`${LINE}.classList.contains('hidden')`));
  await toLibrary();

  // The other consoles still have everything.
  await click(".tab[data-tab=gba]");
  if (await evaluate("document.querySelector('.rom-list[data-system=gba] .rom-main') !== null")) {
    await click(".rom-list[data-system=gba] .rom-main");
    await until("document.querySelector('.player').dataset.system === 'gba' && document.querySelector('.screen').width === 240");
    const shown = await evaluate(SHOWN);
    const lost = ["[data-action=ask-works]", "[data-action=link]", ".controller-toggle", "[data-action=settings]", "[data-action=keyboard]", "[data-action=export]", "[data-action=import]", "[data-setting=touchLayout]", "[data-setting=alwaysShowTouch]"].filter((s) => !shown.useless[s]);
    const shape = await evaluate("(() => { const b = document.querySelector('.screen').getBoundingClientRect(); return b.width / b.height; })()");
    check("a GBA game afterwards has all its controls and its own shape", lost.length === 0 && Math.abs(shape - 1.5) < 0.01, { lost, shape });
    await toLibrary();
  }
  return wrong;
}
