#!/usr/bin/env node
// Browser check of "Rebuild and play" (Pipit rebuilding its desktop app, then
// restarting into it to play Pokémon Infinite Fusion 2), on a built web app
// with a stand-in for the desktop shell: a fake `window.__TAURI_INTERNALS__`
// injected before the page loads answers the bridge's commands and sends its
// events. It checks that the button never shows in the browser nor when the
// shell cannot build; that it shows beside Launch and on the hosted game's top
// bar; that the dialog streams the build's last lines and its time; that
// Cancel and Escape cancel; that a failed build or a refused start shows the
// error and does not restart; that a good build restarts with the game's id;
// that the game goes behind the page under the dialog and comes back after;
// and that a start-up intent launches the game hosted. Muted headless Chrome
// over the DevTools protocol. The real shell is not involved.
//
//   node scripts/desktop-build-web.mjs [web dir]
//
// Default: build/web (npm run build in web/). Screenshots go to build/desktop-build.

import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, sleep } from "./lib/cdp.mjs";

const repo = resolve(fileURLToPath(new URL("..", import.meta.url)));
const [webArg] = process.argv.slice(2);
const web = resolve(webArg ?? join(repo, "build", "web"));
const out = join(repo, "build", "desktop-build");
if (!existsSync(join(web, "index.html"))) {
  console.error(`no built app in ${web}: run npm run build in web/ first`);
  process.exit(2);
}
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

// The fake shell. It is on only while localStorage "fake" is "on" (so the
// first visit is a plain browser), and reads its answers from localStorage:
// "fakeBuild" ("yes" when it can build), "fakeStart" (a refusal code for the
// build's start), "fakeRestart" ("code:n": the restart refuses n times with
// that code, then succeeds) and "fakeIntent" (the start-up intent, served once).
// Every call is kept in `__fakeCalls`; `__fakeEmit` sends an event.
const FAKE = `(() => {
  if (localStorage.getItem("fake") !== "on") return;
  const calls = [], handlers = {}, callbacks = {};
  let n = 0;
  const emit = (event, payload) => (handlers[event] || []).forEach((id) => callbacks[id] && callbacks[id]({ event, id, payload }));
  let intent = localStorage.getItem("fakeIntent");
  localStorage.removeItem("fakeIntent");
  const exe = { executableId: "exe_if2", folderId: "dir_if2", fileName: "InfiniteFusion2.exe", folderPath: "D:\\\\Games\\\\IF2" };
  const refuse = (code, message) => Promise.reject({ code, message });
  let [restartCode, restartRefusals] = (localStorage.getItem("fakeRestart") || ":0").split(":");
  restartRefusals = Number(restartRefusals);
  const answer = (cmd, args) => {
    switch (cmd) {
      case "plugin:event|listen": (handlers[args.event] ||= []).push(args.handler); return args.handler;
      case "plugin:event|unlisten": return null;
      case "list_registry": return { folders: [{ folderId: exe.folderId, displayPath: exe.folderPath, exists: true }], executables: [{ executableId: exe.executableId, folderId: exe.folderId, fileName: exe.fileName, exists: true }] };
      case "pick_infinite_fusion": return exe;
      case "list_save_slots": return [];
      case "list_runs": return [];
      case "launch":
        setTimeout(() => {
          emit("desktop://started", { runId: "run_1", executableId: exe.executableId, pid: 1 });
          emit("desktop://hosted", { runId: "run_1", attached: true });
        }, 50);
        return { runId: "run_1", pid: 1 };
      case "stop": setTimeout(() => emit("desktop://exited", { runId: "run_1", executableId: exe.executableId, code: 0, signal: null, stopped: true }), 50); return true;
      case "desktop_build_available": return localStorage.getItem("fakeBuild") === "yes";
      case "desktop_build_start": { const code = localStorage.getItem("fakeStart"); return code ? refuse(code, "Refused by the fake shell (" + code + ").") : true; }
      case "desktop_build_cancel": setTimeout(() => emit("desktop://build", { done: true, ok: false, code: null }), 100); return true;
      case "desktop_build_restart": return restartRefusals-- > 0 ? refuse(restartCode, "Refused by the fake shell (" + restartCode + ").") : true;
      case "startup_intent": { const v = intent; intent = null; return v; }
      default: return true;
    }
  };
  window.__fakeCalls = calls;
  window.__fakeEmit = emit;
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    transformCallback(cb) { const id = ++n; callbacks[id] = cb; return id; },
    async invoke(cmd, args) { calls.push([cmd, args]); return answer(cmd, args); },
  };
})();`;

const browser = await launch("about:blank", { width: 1100, height: 750, mute: true });
const send = (method, params = {}) => browser.send(method, params);

let failures = 0;
let part = "";
const check = (label, ok, detail = "") => {
  console.log(`${ok ? "PASS" : "FAIL"} [${part}] ${label}${detail ? `: ${detail}` : ""}`);
  if (!ok) failures++;
};

const evaluate = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
};
const waitFor = async (expression, label, tries = 50) => {
  for (let i = 0; i < tries; i++) {
    if (await evaluate(expression).catch(() => false)) return;
    await sleep(100);
  }
  throw new Error(`timed out waiting for ${label}`);
};
const shot = async (name) => {
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(out, name), Buffer.from(data, "base64"));
};
const key = async (code, keyCode) => {
  await send("Input.dispatchKeyEvent", { type: "keyDown", code, key: code, windowsVirtualKeyCode: keyCode });
  await send("Input.dispatchKeyEvent", { type: "keyUp", code, key: code, windowsVirtualKeyCode: keyCode });
};
const shown = (sel) => `(() => { const e = document.querySelector(${JSON.stringify(sel)}); return !!e && e.getClientRects().length > 0; })()`;
const text = (sel) => evaluate(`document.querySelector(${JSON.stringify(sel)})?.textContent ?? ""`);
/** A press as a user makes it: the button takes the focus, then the click. */
const press = (sel) => evaluate(`(() => { const b = document.querySelector(${JSON.stringify(sel)}); b.focus(); b.click(); return true; })()`);
const calls = (cmd) => evaluate(`(window.__fakeCalls || []).filter((c) => c[0] === ${JSON.stringify(cmd)}).map((c) => c[1] ?? null)`);
const build = (payload) => evaluate(`window.__fakeEmit("desktop://build", ${JSON.stringify(payload)}); true`);
/** "closed", or the dialog's phase: running, cancelling, restarting, failed. */
const phase = () => evaluate(`(() => { const d = document.querySelector(".rebuild-dialog")?.closest(".modal-backdrop"); return d && !d.classList.contains("hidden") ? d.dataset.phase : "closed"; })()`);
const focused = (action) => evaluate(`document.activeElement?.dataset.action === ${JSON.stringify(action)}`);

/** Loads the app with the fake shell set as given (`fake: "off"` is a plain browser). */
const open = async ({ fake = "on", build = "yes", start = "", restart = "", intent = "" } = {}) => {
  await send("Page.navigate", { url: `${origin}/` });
  await waitFor("!!window.pipit", "the app");
  const store = { fake, fakeBuild: build, fakeStart: start, fakeRestart: restart, fakeIntent: intent };
  await evaluate(`(() => { for (const [k, v] of Object.entries(${JSON.stringify(store)})) v ? localStorage.setItem(k, v) : localStorage.removeItem(k); return true; })()`);
  await send("Page.reload");
  await sleep(300);
  await waitFor("!!window.pipit", "the app");
  await sleep(500);
};
const otherTab = async () => {
  await evaluate(`document.querySelector('[data-tab="other"]').click(); true`);
  await sleep(300);
};

// 1. Where the button shows: never in a browser, nor when the shell cannot build.
async function where() {
  part = "where";
  await open({ fake: "off" });
  check("the browser has no Rebuild button on any card", (await evaluate(`document.querySelectorAll("[data-action=rebuild]").length`)) === 0);
  check("nor on the hosted top bar", !(await evaluate(shown("[data-action=hosted-rebuild]"))));

  await open({ build: "no" });
  await otherTab();
  // Added through its own action, with the fake shell's folder pick.
  if (!(await evaluate(`!!document.querySelector("[data-program]")`))) {
    await evaluate(`document.querySelector('[data-action="add-infinite-fusion"]').click(); true`);
    await waitFor(`!!document.querySelector("[data-program]")`, "the game's entry");
  }
  await sleep(300);
  check("a shell that cannot build: the entry's button stays hidden", (await evaluate(`document.querySelectorAll("[data-action=rebuild]").length`)) === 1 && !(await evaluate(shown("[data-action=rebuild]"))));

  await open();
  await otherTab();
  check("a shell that can build: the button shows on the entry", await evaluate(shown("[data-action=rebuild]")));
  check("beside Launch", await evaluate(`document.querySelector("[data-action=rebuild]").parentElement === document.querySelector("[data-action=run]").parentElement`));
  check("it says what it does", (await text("[data-action=rebuild]")) === "Rebuild and play" && /Rebuild Pipit and play/.test(await evaluate(`document.querySelector("[data-action=rebuild]").getAttribute("aria-label")`)));
  await shot("entry.png");
}

// 2. The dialog over the library: lines, time, Cancel, Escape, failure, success.
async function dialog() {
  part = "dialog";
  await press("[data-action=rebuild]");
  await sleep(200);
  check("the dialog opens, building", (await phase()) === "running");
  const starts = await calls("desktop_build_start");
  check("the build starts with no argument from the page", starts.length === 1 && (starts[0] === null || Object.keys(starts[0]).length === 0), JSON.stringify(starts));
  check("Cancel has the focus", await focused("rebuild-cancel"));
  for (let i = 1; i <= 15; i++) {
    await build({ line: `line ${i}` });
    await build({ line: " " }); // npm's blank lines are left out
  }
  const log = await text(".rebuild-log");
  check("streamed lines appear, the last 12", log.split("\n").length === 12 && log.startsWith("line 4\n") && log.endsWith("line 15"), JSON.stringify(log));
  await sleep(1200);
  check("the time taken ticks", /^0:0[1-9]$/.test(await text(".rebuild-time")), await text(".rebuild-time"));
  await shot("running.png");
  await press("[data-action=rebuild-cancel]");
  await sleep(400);
  check("Cancel calls cancel", (await calls("desktop_build_cancel")).length === 1);
  check("the dialog closes on the build's end", (await phase()) === "closed");
  check("the focus goes back to the button", await focused("rebuild"));

  await press("[data-action=rebuild]");
  await sleep(200);
  check("a new build starts with an empty log", (await text(".rebuild-log")) === "");
  await key("Escape", 27);
  await sleep(400);
  check("Escape cancels too", (await calls("desktop_build_cancel")).length === 2 && (await phase()) === "closed");

  await press("[data-action=rebuild]");
  await sleep(200);
  await build({ line: "error: expected one of `,` or `)`, found `{`" });
  await build({ done: true, ok: false, code: 101 });
  await sleep(200);
  check("a failed build shows the error", (await phase()) === "failed" && /failed \(exit code 101\)\. Pipit stays as it was/.test(await text(".rebuild-status")), await text(".rebuild-status"));
  check("with the output's tail", /found `\{`/.test(await text(".rebuild-log")));
  check("Close has the focus and Cancel is gone", (await focused("rebuild-close")) && !(await evaluate(shown("[data-action=rebuild-cancel]"))));
  check("and nothing restarts", (await calls("desktop_build_restart")).length === 0);
  await shot("failed.png");
  await key("Escape", 27);
  await sleep(200);
  check("Escape closes it", (await phase()) === "closed" && (await focused("rebuild")));

  await press("[data-action=rebuild]");
  await sleep(200);
  check("Cancel is back after a failure", await evaluate(shown("[data-action=rebuild-cancel]")));
  await build({ done: true, ok: true, code: 0 });
  await sleep(200);
  check("a good build restarts with the game's id", JSON.stringify(await calls("desktop_build_restart")) === JSON.stringify([{ executableId: "exe_if2" }]), JSON.stringify(await calls("desktop_build_restart")));
  check("and says it is restarting", (await phase()) === "restarting" && /Restarting/.test(await text("#rebuild-title")));
}

// 3. Refusals from the shell are shown, and nothing restarts.
async function refusals() {
  part = "refusals";
  await open({ start: "busy" });
  await otherTab();
  await press("[data-action=rebuild]");
  await sleep(300);
  check("a refused start (busy) is told", (await phase()) === "failed" && /already running/.test(await text(".rebuild-status")), await text(".rebuild-status"));
  await press("[data-action=rebuild-close]");

  await open({ start: "aside_failed" });
  await otherTab();
  await press("[data-action=rebuild]");
  await sleep(300);
  check("an unknown refusal shows the shell's message", (await phase()) === "failed" && /aside_failed/.test(await text(".rebuild-status")), await text(".rebuild-status"));
  await press("[data-action=rebuild-close]");

  // A game in its own window holds the restart back; once closed, Restart
  // now restarts into the build already made, without building again.
  await open({ restart: "game_running:2" });
  await otherTab();
  await press("[data-action=rebuild]");
  await sleep(200);
  await build({ done: true, ok: true, code: 0 });
  await sleep(300);
  check("a restart refused for a game in its own window waits", (await phase()) === "refused", await phase());
  check("it says to close the game, then press Restart now", (await text(".rebuild-status")) === "A game is running in its own window. Close it, then press Restart now.", await text(".rebuild-status"));
  check("Restart now shows, with the focus, beside Close", (await focused("rebuild-retry")) && (await evaluate(shown("[data-action=rebuild-close]"))) && !(await evaluate(shown("[data-action=rebuild-cancel]"))));
  await shot("refused.png");
  await press("[data-action=rebuild-retry]");
  await sleep(300);
  check("a second refusal stays waiting, Restart now still focused", (await phase()) === "refused" && (await focused("rebuild-retry")));
  check("each press asked the shell again", (await calls("desktop_build_restart")).length === 2);
  await key("Escape", 27);
  await sleep(200);
  check("Escape closes the waiting dialog", (await phase()) === "closed" && (await focused("rebuild")));

  await open({ restart: "game_running:1" });
  await otherTab();
  await press("[data-action=rebuild]");
  await sleep(200);
  await build({ done: true, ok: true, code: 0 });
  await sleep(300);
  await press("[data-action=rebuild-retry]");
  await sleep(300);
  const restarts = await calls("desktop_build_restart");
  check("Restart now restarts with the game's id", restarts.length === 2 && restarts.every((a) => a?.executableId === "exe_if2") && (await phase()) === "restarting", JSON.stringify(restarts));
  check("without building again", (await calls("desktop_build_start")).length === 1);
  check("Restart now and Close are gone while restarting", !(await evaluate(shown("[data-action=rebuild-retry]"))) && !(await evaluate(shown("[data-action=rebuild-close]"))));

  await open({ restart: "not_built:1" });
  await otherTab();
  await press("[data-action=rebuild]");
  await sleep(200);
  await build({ done: true, ok: true, code: 0 });
  await sleep(300);
  check("a restart with no build to run fails plainly", (await phase()) === "failed" && /not ready/.test(await text(".rebuild-status")) && !(await evaluate(shown("[data-action=rebuild-retry]"))) && (await focused("rebuild-close")), await text(".rebuild-status"));
}

// 4. Over the hosted game: the button on its top bar, the game behind the dialog.
async function hosted() {
  part = "hosted";
  await open();
  await otherTab();
  await evaluate(`document.querySelector("[data-action=run]").click(); true`);
  await waitFor(shown(".hosted-player"), "the hosted screen");
  await sleep(400);
  check("the hosted top bar shows the button", await evaluate(shown("[data-action=hosted-rebuild]")));
  await press("[data-action=hosted-rebuild]");
  await sleep(300);
  const layers = (await calls("host_place")).map((a) => a.layer);
  check("the game goes behind the page under the dialog", layers.at(-1) === "behind", layers.join());
  check("the dialog shows inside the game screen", await evaluate(`!!document.querySelector(".hosted-player .rebuild-dialog") && ${shown(".rebuild-dialog")}`));
  await shot("hosted.png");
  await build({ line: "Compiling pipit-desktop v0.1.0" });
  await build({ done: true, ok: false, code: 1 });
  await sleep(200);
  await key("Escape", 27);
  await sleep(300);
  check("Escape did not reach the game", !(await calls("host_key")).some((a) => a.code === "Escape"));
  const after = (await calls("host_place")).map((a) => a.layer);
  check("after a failure the game comes back in front", (await phase()) === "closed" && after.at(-1) === "front", after.join());
  check("with the focus on the game", await evaluate(`document.activeElement?.classList.contains("hosted-hole")`));
  check("and still playing", await evaluate(shown(".hosted-player")) && (await calls("stop")).length === 0);

  await press("[data-action=hosted-rebuild]");
  await sleep(200);
  await build({ done: true, ok: true, code: 0 });
  await sleep(300);
  check("a good build there restarts with the game's id", JSON.stringify(await calls("desktop_build_restart")) === JSON.stringify([{ executableId: "exe_if2" }]));
}

// 5. A Pipit restarted to play: the intent starts the game hosted.
async function intent() {
  part = "start-up";
  await open({ intent: "exe_if2" });
  await sleep(600);
  const launches = await calls("launch");
  check("the intent launches the game hosted", launches.length === 1 && launches[0].executableId === "exe_if2" && launches[0].hosted === true, JSON.stringify(launches));
  check("in the game screen", await evaluate(shown(".hosted-player")));
  check("it is asked once", (await calls("startup_intent")).length === 1);
  await shot("intent.png");

  await open({ intent: "exe_gone" });
  await sleep(600);
  check("an id no entry has launches nothing", (await calls("launch")).length === 0 && !(await evaluate(shown(".hosted-player"))));
}

await send("Page.addScriptToEvaluateOnNewDocument", { source: FAKE });
for (const run of [where, dialog, refusals, hosted, intent]) {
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
