// UI-thread handle on the emulator worker: a small typed event emitter. When the
// emulator crashes or freezes, its worker is ended and a new one takes its place.

import type { Stop, Unanswered } from "../features/gamelist/run";
import type { DsUser, FromWorker, LinkLoad, Slot2Load, System, ToWorker } from "../types";
import { TICK_MS, Watchdog } from "./watchdog";

type Handlers = {
  frame: (frame: Extract<FromWorker, { type: "frame" }>) => void;
  loaded: (title: string, gameCode: string, width: number, height: number) => void;
  save: (data: ArrayBuffer) => void;
  /** The GBA cartridge in the DS's slot changed its save memory. */
  slot2Save: (data: ArrayBuffer) => void;
  /** A DS firmware image to keep. */
  firmware: (data: ArrayBuffer) => void;
  /** The answer to `requestFirmwareUser`. */
  firmwareUser: (user: DsUser) => void;
  state: (slot: number, data: ArrayBuffer) => void;
  hash: (frame: number, hash: number) => void;
  /** The game's requests Pipit could not answer, whenever the list changes. */
  record: (record: Unanswered) => void;
  /**
   * The game is gone, and a new worker without a game is ready. `record` is null
   * after a freeze: the last one reported stands.
   */
  stopped: (stop: Stop, record: Unanswered | null) => void;
  /** The answer to `requestLog`. */
  requestLog: (text: string) => void;
  error: (message: string) => void;
};

export class EmulatorClient {
  private worker!: Worker;
  private handlers: Partial<Handlers> = {};
  private watchdog = new Watchdog();
  private watching: ReturnType<typeof setInterval> | null = null;
  /** Between `load` and `loaded` no frame can be expected. */
  private loading = false;
  /** What a new worker has to be told again. */
  private keys = 0;
  private colors: { mode: number; strength: number } | null = null;

  constructor() {
    this.start();
  }

  private start() {
    // Vite only bundles workers it can see statically, so this exact form matters.
    const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    this.worker = worker;
    worker.onmessage = (event: MessageEvent<FromWorker>) => {
      if (worker !== this.worker) return;
      const msg = event.data;
      switch (msg.type) {
        case "frame":
          this.watchdog.answered(msg.stopped !== undefined);
          this.handlers.frame?.(msg);
          break;
        case "loaded":
          this.loading = false;
          this.watchdog.answered();
          this.handlers.loaded?.(msg.title, msg.gameCode, msg.width, msg.height);
          break;
        case "save":
          this.handlers.save?.(msg.data);
          break;
        case "slot2Save":
          this.handlers.slot2Save?.(msg.data);
          break;
        case "firmware":
          this.handlers.firmware?.(msg.data);
          break;
        case "firmwareUser":
          this.handlers.firmwareUser?.(msg.user);
          break;
        case "state":
          this.handlers.state?.(msg.slot, msg.data);
          break;
        case "hash":
          this.handlers.hash?.(msg.frame, msg.hash);
          break;
        case "record":
          this.handlers.record?.(msg.record);
          break;
        case "crashed":
          this.replace({ how: "crashed", at: msg.at }, msg.record);
          break;
        case "requestLog":
          this.handlers.requestLog?.(msg.text);
          break;
        case "error":
          this.handlers.error?.(msg.message);
          break;
      }
    };
    worker.onerror = (event) => this.handlers.error?.(event.message);
  }

  /** The worker is lost: ends it, starts another, and says what happened. */
  private replace(stop: Stop, record: Unanswered | null) {
    this.stopWatching();
    this.loading = false;
    this.worker.terminate();
    this.start();
    if (this.colors) this.setColorCorrection(this.colors.mode, this.colors.strength);
    this.setKeys(this.keys);
    this.handlers.stopped?.(stop, record);
  }

  private startWatching() {
    this.watchdog.reset(performance.now());
    this.watching ??= setInterval(() => {
      if (this.watchdog.tick(performance.now(), !document.hidden)) this.replace({ how: "froze" }, null);
    }, TICK_MS);
  }

  private stopWatching() {
    if (this.watching !== null) clearInterval(this.watching);
    this.watching = null;
    this.watchdog.reset(performance.now());
  }

  on<K extends keyof Handlers>(event: K, handler: Handlers[K]) {
    this.handlers[event] = handler;
  }

  private send(msg: ToWorker, transfer: Transferable[] = []) {
    this.worker.postMessage(msg, transfer);
  }

  /**
   * Loads a game. On a link, `link` names every console's save and the
   * `unixSeconds` both players agreed on, so the cartridge clocks match.
   */
  load(
    rom: ArrayBuffer,
    save: ArrayBuffer | null,
    bios: ArrayBuffer | null,
    system: System = "gba",
    link?: LinkLoad,
    unixSeconds = Math.floor(Date.now() / 1000),
    slot2?: Slot2Load,
    firmware?: ArrayBuffer | null,
    saveType?: string,
  ) {
    this.loading = true;
    this.watchdog.reset(performance.now());
    this.send({ type: "load", rom, save, bios, unixSeconds, system, link, slot2, firmware, saveType }, [rom]);
  }

  /** Names the DS card's save chip while the game runs. */
  setSaveType(name: string) {
    this.send({ type: "saveType", name });
  }

  /** Asks what user settings a DS firmware image holds; the `firmwareUser` handler gets them. */
  requestFirmwareUser(image: ArrayBuffer | null) {
    this.send({ type: "firmwareUser", image });
  }

  /** Writes user settings into a DS firmware image; the `firmware` handler gets the image. */
  setFirmwareUser(image: ArrayBuffer | null, user: DsUser) {
    this.send({ type: "setFirmwareUser", image, user });
  }

  /** Changes what is in the DS's GBA slot while the game runs. */
  setSlot2(slot2: Slot2Load) {
    this.send({ type: "slot2", slot2 }, slot2.rom ? [slot2.rom] : []);
  }

  run() {
    this.startWatching();
    this.send({ type: "run" });
  }

  pause() {
    this.stopWatching();
    this.send({ type: "pause" });
  }

  setKeys(keys: number) {
    this.keys = keys;
    this.send({ type: "keys", keys });
  }

  /** The pen on the DS's bottom screen, or lifted (negative coordinates). */
  setTouch(x: number, y: number) {
    this.send({ type: "touch", x, y });
  }

  setFastForward(enabled: boolean) {
    this.send({ type: "fastForward", enabled });
  }

  /**
   * Asks the worker to emulate one frame (called from the display loop); on a
   * link, with every player's keys, and whether to keep the state before it.
   */
  requestFrame(keys?: number[], frame?: number, snapshot?: boolean) {
    if (!this.loading) this.watchdog.asked(performance.now());
    this.send({ type: "frame", keys, frame, snapshot });
  }

  /** Undoes guessed frames: back to `toFrame`, then forward again with `inputs`. */
  rollback(toFrame: number, inputs: number[][], snapshots: boolean[]) {
    this.send({ type: "rollback", toFrame, inputs, snapshots });
  }

  /** Frames up to this one are final; their kept states can go. */
  confirm(frame: number) {
    this.send({ type: "confirm", frame });
  }

  /** Shows and plays another console of the link. */
  setView(player: number) {
    this.send({ type: "view", player });
  }

  /** Whether the other consoles' pictures come with every frame. */
  setSideScreens(enabled: boolean) {
    this.send({ type: "sideScreens", enabled });
  }

  /** 0 = raw colours, 1 = GBA LCD look at `strength` 0-1. */
  setColorCorrection(mode: number, strength: number) {
    this.colors = { mode, strength };
    this.send({ type: "colors", mode, strength });
  }

  /** For the checks in scripts/: the worker stops answering, as a frozen one does. */
  freezeForTest() {
    this.send({ type: "freezeForTest" });
  }

  requestSave() {
    this.send({ type: "requestSave" });
  }

  /** Asks what a PlayStation program wanted that Pipit's BIOS does not know. */
  requestLog() {
    this.send({ type: "requestLog" });
  }

  /** Asks for a save state; it arrives through the `state` handler with the slot. */
  saveState(slot: number) {
    this.send({ type: "saveState", slot });
  }

  loadState(data: ArrayBuffer) {
    this.send({ type: "loadState", data }, [data]);
  }

  /** Hands a drawn frame buffer back to the worker for reuse. */
  returnFrame(pixels: ArrayBuffer) {
    this.send({ type: "returnFrame", pixels }, [pixels]);
  }
}
