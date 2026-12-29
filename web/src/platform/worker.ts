// The emulator runs here, off the UI thread. Frames are requested by the UI's
// display loop (`platform/pacer.ts`), so emulation stays locked to the screen's
// refresh; only fast-forward runs free. Every finished frame (pixels + audio)
// is posted to the UI, and save data whenever the game writes its backup memory.
//
// Nothing on the per-frame path allocates beyond the small audio buffer: frame
// buffers are recycled with the UI thread. (Large per-frame allocations cause
// periodic garbage-collection pauses that show up as stutter.)

import init, { crash_for_test, Emulator, firmware_user, firmware_with_user } from "@wasm/pipit_wasm.js";
import { readUnanswered, sourcePlace } from "../features/gamelist/run";
import type { DsUser, FromWorker, LinkLoad, Slot2Load, System, ToWorker } from "../types";

const SAVE_CHECK_FRAMES = 60;
/** `system` as the WASM side numbers it. */
const SYSTEM_CODES: Record<System, number> = { gba: 0, gbc: 1, nds: 2, ps1: 3 };
/** On a link, how often the state digest is reported for comparison with the partner's. */
const HASH_FRAMES = 60;
/** How often a list of requests in which only the counts grew is sent again. */
const RECORD_FRAMES = 60;
/** The test program that crashes on purpose, and after how many frames. */
const CRASH_TITLE = "PIPIT CRASH";
const CRASH_FRAMES = 120;

let emulator: Emulator | null = null;
let system: System = "gba";
let memory: WebAssembly.Memory | null = null;
let running = false;
let fastForward = false;
let fastForwardTimer: ReturnType<typeof setTimeout> | null = null;
let keys = 0;
/** Several consoles on a link: keys arrive with each frame request, fast-forward is off. */
let linked = false;
/** The console shown, and whether the others' pictures go out with each frame too. */
let view = 0;
let sideScreens = false;
/** Rollback: states kept before frames that ran on guessed keys, by frame number. */
const states = new Map<number, Uint8Array>();
const MAX_STATES = 16;
/** The game's save as last loaded or reported, for refilling a renamed chip. */
let lastSave: ArrayBuffer | null = null;
let colorMode = 1;
let colorStrength = 1;
let frameCounter = 0;
const spareBuffers: ArrayBuffer[] = [];
/** Where the core keeps the requests it could not answer (0: nowhere), in 32-bit words. */
let recordPtr = 0;
let recordLen = 0;
/** Entries used and requests that did not fit, as last sent: a change is sent at once. */
let sentUsed = 0;
let sentMore = 0;
/** The whole list as last sent. */
let sentRecord = "";
let crashesOnPurpose = false;
/** After a crash nothing in this worker can be trusted: it says so once and is replaced. */
let dead = false;
let panickedAt: string | null = null;

// Frame-rate statistics for the toolbar and for stutter diagnostics.
let fpsWindowStart = 0;
let fpsWindowFrames = 0;
let fps = 0;
let lastFrameAt = 0;
let windowMaxGap = 0;
let maxGapMs = 0;

const post = (msg: FromWorker, transfer: Transferable[] = []) => self.postMessage(msg, transfer);

// The WASM module calls this when it panics, just before it stops.
(self as unknown as { pipitPanicked: (file: string, line: number) => void }).pipitPanicked = (file, line) => {
  panickedAt = sourcePlace(file, line);
};

self.onmessage = (event: MessageEvent<ToWorker>) => {
  if (!dead) handle(event.data).catch(crashed);
};
// Whatever runs outside a message, such as a fast-forward burst.
self.addEventListener("error", (event) => {
  event.preventDefault();
  crashed();
});
self.addEventListener("unhandledrejection", (event) => {
  event.preventDefault();
  crashed();
});

/**
 * The emulator crashed. The list of requests is read straight from memory: the
 * module's own functions cannot be relied on any more. The error itself is not
 * passed on, since its message can hold values from the game.
 */
function crashed() {
  if (dead) return;
  dead = true;
  stopFastForward();
  post({ type: "crashed", record: readUnanswered(recordWords()), at: panickedAt });
}

/** A fault that stops the module, rather than an answer such as "not a state of this game". */
function isCrash(error: unknown): boolean {
  return error instanceof WebAssembly.RuntimeError || error instanceof RangeError;
}

async function handle(msg: ToWorker) {
  switch (msg.type) {
    case "load":
      await load(msg.rom, msg.save, msg.bios, msg.unixSeconds, msg.system, msg.link, msg.slot2, msg.firmware, msg.saveType);
      break;
    case "run":
      running = true;
      lastFrameAt = 0;
      if (fastForward) startFastForward();
      break;
    case "pause":
      running = false;
      stopFastForward();
      sendRecord();
      break;
    case "frame":
      if (!running || fastForward || !emulator) break;
      if (msg.snapshot && msg.frame !== undefined) keep(msg.frame);
      if (msg.keys) msg.keys.forEach((k, i) => emulator?.set_player_keys(i, k));
      step();
      break;
    case "rollback":
      rollback(msg.toFrame, msg.inputs, msg.snapshots);
      break;
    case "confirm":
      for (const frame of states.keys()) if (frame <= msg.frame) states.delete(frame);
      break;
    case "view":
      view = msg.player;
      emulator?.set_view(msg.player);
      postFrame();
      break;
    case "sideScreens":
      sideScreens = msg.enabled;
      break;
    case "keys":
      keys = msg.keys;
      if (!linked) emulator?.set_keys(keys);
      break;
    case "touch":
      // On a link the pen travels with the keys (see `PEN_INCLUDED`): only alone.
      if (!linked) emulator?.set_touch(msg.x, msg.y);
      break;
    case "slot2":
      applySlot2(msg.slot2);
      break;
    case "saveType":
      // The chip starts blank: the game's save goes back into it.
      if (emulator?.set_save_type(msg.name) && lastSave) emulator.load_save_data(new Uint8Array(lastSave));
      break;
    case "firmwareUser": {
      await ensureWasm();
      const parts = firmware_user(msg.image ? new Uint8Array(msg.image) : undefined).split("\t");
      post({ type: "firmwareUser", user: { nickname: parts[0] ?? "", color: Number(parts[1]), month: Number(parts[2]), day: Number(parts[3]), language: Number(parts[4]) } });
      break;
    }
    case "setFirmwareUser": {
      await ensureWasm();
      const u = msg.user;
      const image = firmware_with_user(msg.image ? new Uint8Array(msg.image) : undefined, u.nickname, u.color, u.month, u.day, u.language);
      const data = image.buffer as ArrayBuffer;
      post({ type: "firmware", data }, [data]);
      break;
    }
    case "fastForward":
      if (linked) break;
      fastForward = msg.enabled;
      if (fastForward && running) startFastForward();
      else stopFastForward();
      break;
    case "colors":
      colorMode = msg.mode;
      colorStrength = msg.strength;
      if (emulator) {
        emulator.set_color_correction(colorMode, colorStrength);
        postFrame();
      }
      break;
    case "requestSave":
      // A memory card is always there: one that nothing was put on is no save.
      if (system !== "ps1" || lastSave || emulator?.take_save_dirty()) sendSave();
      break;
    case "requestLog": {
      const text = emulator?.unknown_requests() ?? "";
      // The first line names the game; alone, it means that nothing was unknown.
      post({ type: "requestLog", text: text.trim().includes("\n") ? text.trim() : "" });
      break;
    }
    case "saveState": {
      const data = emulator?.save_state();
      if (data) post({ type: "state", slot: msg.slot, data: data.buffer as ArrayBuffer }, [data.buffer as ArrayBuffer]);
      break;
    }
    case "loadState":
      try {
        emulator?.load_state(new Uint8Array(msg.data));
        emulator?.refresh_frame();
        postFrame();
        // Fast-forward halts at a program that has stopped; this state may run.
        if (fastForward && running) startFastForward();
      } catch (error) {
        if (isCrash(error)) throw error;
        // A PlayStation's state belongs to one BIOS too, which its own message cannot say plainly.
        const other = system === "ps1" && /save state is for/.test(String(error));
        post({ type: "error", message: other ? "This state was made with another BIOS, so it does not load with this one" : String(error) });
      }
      break;
    case "returnFrame":
      // A buffer of the previous game's size (one still in flight when the
      // game changed) would corrupt frames: only the right size goes back in.
      if (spareBuffers.length < 8 && msg.pixels.byteLength === emulator?.frame_len()) spareBuffers.push(msg.pixels);
      break;
    case "freezeForTest":
      // Not an empty loop: the bundler would leave that out.
      for (;;) lastFrameAt = performance.now();
  }
}

async function load(
  rom: ArrayBuffer,
  save: ArrayBuffer | null,
  bios: ArrayBuffer | null,
  unixSeconds: number,
  console: System,
  link?: LinkLoad,
  slot2?: Slot2Load,
  firmware?: ArrayBuffer | null,
  saveType?: string,
) {
  try {
    await ensureWasm();
  } catch (error) {
    refused(error);
    return;
  }
  recordPtr = recordLen = 0;
  sentUsed = sentMore = 0;
  sentRecord = "";
  emulator?.free();
  // Nothing may use the freed one when the new game is refused below.
  emulator = null;
  lastSave = save;
  system = console;
  // Frame buffers are sized for the console; the pool may hold the other size.
  spareBuffers.length = 0;
  states.clear();
  view = link?.local ?? 0;
  const biosBytes = bios ? new Uint8Array(bios) : undefined;
  const firmwareBytes = firmware ? new Uint8Array(firmware) : undefined;
  linked = link !== undefined && link.players > 1;
  try {
    emulator = Emulator.linked(
      new Uint8Array(rom),
      linked && link ? link.players : 1,
      linked && link ? link.local : 0,
      biosBytes,
      SYSTEM_CODES[system],
      link?.wireless === true,
      firmwareBytes,
    );
  } catch (error) {
    if (isCrash(error)) throw error;
    refused(error);
    return;
  }
  recordPtr = emulator.unanswered_ptr();
  recordLen = emulator.unanswered_len();
  crashesOnPurpose = emulator.title() === CRASH_TITLE;
  // A chip the player named: before the saves, which fill it.
  if (saveType && saveType !== "auto") emulator.set_save_type(saveType);
  if (link && linked) {
    link.saves.forEach((data, i) => {
      if (data) emulator?.load_player_save_data(i, new Uint8Array(data));
    });
  } else if (save && !emulator.load_save_data(new Uint8Array(save))) {
    // Not started on an empty card: the program would write over the save.
    emulator.free();
    emulator = null;
    recordPtr = recordLen = 0;
    refused(new Error("its save is not a PlayStation memory card"));
    return;
  }
  emulator.set_time(unixSeconds);
  applySlot2(slot2);
  emulator.set_keys(keys);
  emulator.set_color_correction(colorMode, colorStrength);
  frameCounter = 0;
  post({
    type: "loaded",
    title: emulator.title(),
    gameCode: emulator.game_code(),
    width: emulator.width(),
    height: emulator.height(),
  });
}

function refused(error: unknown) {
  post({ type: "error", message: `Could not start the game: ${String(error)}` });
}

/** The core's list of requests, in WASM memory: a new view each time, as memory can grow. */
function recordWords(): Uint32Array {
  return memory && recordPtr ? new Uint32Array(memory.buffer, recordPtr, recordLen) : new Uint32Array(0);
}

/** After each frame: a new entry goes out at once, grown counts about once a second. */
function checkRecord() {
  if (!recordPtr) return;
  const words = recordWords();
  const grown = words[0] !== sentUsed || (sentMore === 0 && words[1] !== 0);
  if (grown || (words[0] !== 0 && frameCounter % RECORD_FRAMES === 0)) sendRecord();
}

/** Sends the list of requests, unless the UI has it as it is. */
function sendRecord() {
  const record = readUnanswered(recordWords());
  const text = JSON.stringify(record);
  if (record.requests.length === 0 || text === sentRecord) return;
  sentRecord = text;
  sentUsed = record.requests.length;
  sentMore = record.more;
  post({ type: "record", record });
}

function crashOnPurpose() {
  if (crashesOnPurpose && frameCounter >= CRASH_FRAMES) crash_for_test();
}

/** Loads the WASM module once. */
async function ensureWasm() {
  if (memory) return;
  const wasm = await init();
  memory = wasm.memory;
}

/** Puts what the UI chose in the DS's GBA slot (every console of a link alike). */
function applySlot2(slot2?: Slot2Load) {
  if (!emulator || !slot2) return;
  const kind = slot2.kind === "rumble" ? 1 : slot2.kind === "cartridge" ? 2 : 0;
  emulator.set_slot2(kind, slot2.rom ? new Uint8Array(slot2.rom) : undefined, slot2.save ? new Uint8Array(slot2.save) : undefined);
}

/** Fast-forward: run as many frames as fit in a few milliseconds, then yield. */
function startFastForward() {
  if (fastForwardTimer !== null) return;
  const burst = () => {
    fastForwardTimer = null;
    if (!running || !fastForward || !emulator || emulator.stopped() !== undefined) return;
    const deadline = performance.now() + 12;
    let n = 0;
    while (performance.now() < deadline && n < 8) {
      step();
      n++;
    }
    fastForwardTimer = setTimeout(burst, 0);
  };
  fastForwardTimer = setTimeout(burst, 0);
}

function stopFastForward() {
  if (fastForwardTimer !== null) clearTimeout(fastForwardTimer);
  fastForwardTimer = null;
}

function step() {
  // A program that has stopped keeps its last picture.
  if (!emulator || emulator.stopped() !== undefined) return;
  crashOnPurpose();
  emulator.run_frame();
  frameCounter++;
  checkRecord();

  const now = performance.now();
  if (lastFrameAt) windowMaxGap = Math.max(windowMaxGap, now - lastFrameAt);
  lastFrameAt = now;
  fpsWindowFrames++;
  if (now - fpsWindowStart >= 1000) {
    fps = Math.round((fpsWindowFrames * 1000) / (now - fpsWindowStart));
    maxGapMs = Math.round(windowMaxGap);
    windowMaxGap = 0;
    fpsWindowStart = now;
    fpsWindowFrames = 0;
  }

  postFrame();
  // A program that has just stopped gets no later look at what it saved last.
  if (frameCounter % SAVE_CHECK_FRAMES === 0 || emulator.stopped() !== undefined) {
    if (emulator.take_save_dirty()) sendSave();
    if (emulator.take_slot2_save_dirty()) sendSlot2Save();
    if (emulator.take_firmware_dirty()) sendFirmware();
  }
  // No digest while some keys are still guesses: it could be corrected later.
  if (linked && frameCounter % HASH_FRAMES === 0 && states.size === 0) {
    post({ type: "hash", frame: frameCounter, hash: emulator.state_hash() });
  }
}

/** Keeps the current state under `frame` (the number of frames run so far). */
function keep(frame: number) {
  if (!emulator) return;
  states.set(frame, emulator.save_link_state());
  while (states.size > MAX_STATES) states.delete(states.keys().next().value!);
}

/**
 * Goes back to the state kept under `toFrame` and re-runs the frames from
 * there, silently, with the given keys; then shows where that leads.
 */
function rollback(toFrame: number, inputs: number[][], snapshots: boolean[]) {
  const state = states.get(toFrame);
  if (!emulator || !state) {
    post({ type: "error", message: `Cannot roll back to frame ${toFrame}` });
    return;
  }
  emulator.load_link_state(state);
  for (const frame of states.keys()) if (frame >= toFrame) states.delete(frame);
  frameCounter = toFrame;
  inputs.forEach((row, i) => {
    if (snapshots[i]) keep(frameCounter);
    row.forEach((k, player) => emulator?.set_player_keys(player, k));
    crashOnPurpose();
    emulator?.run_frame_silent();
    frameCounter++;
  });
  checkRecord();
  emulator.refresh_frame();
  postFrame();
}

function postFrame() {
  if (!emulator || !memory) return;
  const len = emulator.frame_len();
  const copy = (ptr: number) => {
    let buffer = spareBuffers.pop();
    if (!buffer || buffer.byteLength !== len) {
      // The picture changed size: the other spares have the old one too.
      spareBuffers.length = 0;
      buffer = new ArrayBuffer(len);
    }
    new Uint8Array(buffer).set(new Uint8Array(memory!.buffer, ptr, len));
    return buffer;
  };
  const pixels = copy(emulator.frame_ptr());
  const audio = emulator.drain_audio().buffer as ArrayBuffer;
  const transfer: Transferable[] = [pixels, audio];
  let sides: { player: number; pixels: ArrayBuffer }[] | undefined;
  if (linked && sideScreens) {
    sides = [];
    for (let player = 0; player < emulator.players(); player++) {
      if (player === view) continue;
      emulator.render_side(player);
      const side = copy(emulator.side_ptr());
      sides.push({ player, pixels: side });
      transfer.push(side);
    }
  }
  const activity = linked ? emulator.link_activity() : undefined;
  const rumble = emulator.take_rumble();
  post(
    {
      type: "frame",
      pixels,
      width: emulator.width(),
      height: emulator.height(),
      rate: emulator.frame_rate(),
      stopped: emulator.stopped(),
      audio,
      fps,
      maxGapMs,
      sides,
      activity,
      rumble,
    },
    transfer,
  );
}

function sendSlot2Save() {
  const data = emulator?.slot2_save_data()?.buffer as ArrayBuffer | undefined;
  if (data) post({ type: "slot2Save", data }, [data]);
}

function sendFirmware() {
  const data = emulator?.firmware()?.buffer as ArrayBuffer | undefined;
  if (data) post({ type: "firmware", data }, [data]);
}

function sendSave() {
  const data = emulator?.save_data()?.buffer as ArrayBuffer | undefined;
  if (data) {
    lastSave = data.slice(0);
    post({ type: "save", data }, [data]);
  }
}
