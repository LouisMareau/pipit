// UI-thread handle on the emulator worker: a small typed event emitter.

import type { DsUser, FromWorker, LinkLoad, Slot2Load, System, ToWorker } from "../types";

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
  /** The answer to `requestLog`. */
  requestLog: (text: string) => void;
  error: (message: string) => void;
};

export class EmulatorClient {
  private worker: Worker;
  private handlers: Partial<Handlers> = {};

  constructor() {
    // Vite only bundles workers it can see statically, so this exact form matters.
    this.worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    this.worker.onmessage = (event: MessageEvent<FromWorker>) => {
      const msg = event.data;
      switch (msg.type) {
        case "frame":
          this.handlers.frame?.(msg);
          break;
        case "loaded":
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
        case "requestLog":
          this.handlers.requestLog?.(msg.text);
          break;
        case "error":
          this.handlers.error?.(msg.message);
          break;
      }
    };
    this.worker.onerror = (event) => this.handlers.error?.(event.message);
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
    this.send({ type: "run" });
  }

  pause() {
    this.send({ type: "pause" });
  }

  setKeys(keys: number) {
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
    this.send({ type: "colors", mode, strength });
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
