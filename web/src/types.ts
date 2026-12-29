// Messages between the UI thread and the emulator worker, plus shared types.

import type { GameHeader } from "./features/gamelist/identity";
import type { Unanswered } from "./features/gamelist/run";

/**
 * Key bits, matching `pipit_gba::Keys`; X and Y are the DS's (`pipit_nds::Keys`),
 * L2 and R2 the PlayStation's. The four round ones are told apart by where they sit:
 * A right, B below, X above, Y left. A PlayStation gets its own order of bits, and
 * `features/pad.ts` says which of its buttons sits where, and from what source.
 */
export const Key = {
  A: 1 << 0,
  B: 1 << 1,
  Select: 1 << 2,
  Start: 1 << 3,
  Right: 1 << 4,
  Left: 1 << 5,
  Up: 1 << 6,
  Down: 1 << 7,
  R: 1 << 8,
  L: 1 << 9,
  X: 1 << 10,
  Y: 1 << 11,
  L2: 1 << 12,
  R2: 1 << 13,
} as const;

/** The keys every console but the PlayStation can have. */
export const HANDHELD_KEYS = 0xfff;

export type KeyName = keyof typeof Key;

/**
 * Playing together on DSs, each frame's input number carries the pen as well
 * as the keys: bit 30 says it does, bit 28 that the pen is down, bits 12–19
 * and 20–27 where it is (x, y).
 */
export const PEN_INCLUDED = 1 << 30;
export const PEN_DOWN = 1 << 28;

export const SCREEN_WIDTH = 240;
export const SCREEN_HEIGHT = 160;

/** Several consoles on a link cable, all running the loaded ROM (see `platform/netplay.ts`). */
export interface LinkLoad {
  players: number;
  /** The console this player sees and controls. */
  local: number;
  /** Each console's save data, in player order. */
  saves: (ArrayBuffer | null)[];
  /** The consoles carry Wireless Adapters instead of a link cable (GBA only). */
  wireless?: boolean;
}

/**
 * A DS console's own settings, as games show them: the nickname (up to ten
 * characters), the favourite colour (0–15), the birthday, and the language
 * (0 Japanese, 1 English, 2 French, 3 German, 4 Italian, 5 Spanish).
 */
export interface DsUser {
  nickname: string;
  color: number;
  month: number;
  day: number;
  language: number;
}

/** What goes in a DS's GBA slot: nothing, the Rumble Pak, or a GBA cartridge with its save. */
export interface Slot2Load {
  kind: "empty" | "rumble" | "cartridge";
  rom?: ArrayBuffer;
  save?: ArrayBuffer | null;
}

/**
 * Which console a game is for; `.gb` and `.gbc` files are Game Boy games, `.nds`
 * DS games, and PlayStation programs are known by their first bytes.
 */
export type System = "gba" | "gbc" | "nds" | "ps1";

export const SYSTEM_NAMES: Record<System, string> = { gba: "GBA", gbc: "GBC", nds: "DS", ps1: "PS1" };

export type ToWorker =
  | {
      type: "load";
      rom: ArrayBuffer;
      save: ArrayBuffer | null;
      bios: ArrayBuffer | null;
      unixSeconds: number;
      system: System;
      link?: LinkLoad;
      /** For a DS: what is in its GBA slot (nothing when absent). */
      slot2?: Slot2Load;
      /** For a DS: the console's firmware image (Pipit's own when absent). */
      firmware?: ArrayBuffer | null;
      /** For a DS: the card's save chip by name, when the player named it ("auto" otherwise). */
      saveType?: string;
    }
  | { type: "run" }
  | { type: "pause" }
  /**
   * The UI's display loop asks for one emulated frame (see `platform/pacer.ts`).
   * On a link, `keys` holds every player's keys for that frame (with the pen
   * packed in, on DSs: see `PEN_INCLUDED`); `snapshot` asks
   * for the state before it to be kept (some keys were guessed) under `frame`.
   */
  | { type: "frame"; keys?: number[]; frame?: number; snapshot?: boolean }
  /**
   * A guess was wrong: go back to the state kept under `toFrame` and re-run the
   * frames from there with `inputs` (one key set per player per frame), keeping
   * the state before each frame whose `snapshots` flag is set.
   */
  | { type: "rollback"; toFrame: number; inputs: number[][]; snapshots: boolean[] }
  /** Guesses up to this frame proved right: their kept states can go. */
  | { type: "confirm"; frame: number }
  /** Show and play another console of the link. */
  | { type: "view"; player: number }
  /** Also send the other consoles' pictures with every frame (shown beside the player's). */
  | { type: "sideScreens"; enabled: boolean }
  | { type: "keys"; keys: number }
  /** The pen on the DS's bottom screen (x 0–255, y 0–191); negative lifts it. */
  | { type: "touch"; x: number; y: number }
  /** Changes what is in the DS's GBA slot while it runs. */
  | { type: "slot2"; slot2: Slot2Load }
  /** Names the DS card's save chip while the game runs (its save is reloaded into it). */
  | { type: "saveType"; name: string }
  /** Asks what user settings a DS firmware image holds (Pipit's own when null); answered with `firmwareUser`. */
  | { type: "firmwareUser"; image: ArrayBuffer | null }
  /** Writes user settings into a DS firmware image (Pipit's own when null); answered with `firmware`. */
  | { type: "setFirmwareUser"; image: ArrayBuffer | null; user: DsUser }
  | { type: "fastForward"; enabled: boolean }
  | { type: "colors"; mode: number; strength: number }
  | { type: "requestSave" }
  /** Asks what a PlayStation program wanted that Pipit's BIOS does not know; answered with `requestLog`. */
  | { type: "requestLog" }
  | { type: "saveState"; slot: number }
  | { type: "loadState"; data: ArrayBuffer }
  | { type: "returnFrame"; pixels: ArrayBuffer }
  /** For the checks in scripts/: the worker never answers again. */
  | { type: "freezeForTest" };

export type FromWorker =
  | { type: "loaded"; title: string; gameCode: string; width: number; height: number }
  /** `maxGapMs`: the longest pause between frames in the last second (stutter diagnostics). */
  | {
      type: "frame";
      pixels: ArrayBuffer;
      /** The picture's size: a PlayStation program can change it at any frame. */
      width: number;
      height: number;
      /** Frames the console draws in a second, which paces the display loop. */
      rate: number;
      /** A PlayStation program runs no more: what it needed that Pipit lacks, or "" when it ended by itself. */
      stopped?: string;
      audio: ArrayBuffer;
      fps: number;
      maxGapMs: number;
      /** On a link with side screens on: the other consoles' pictures. */
      sides?: { player: number; pixels: ArrayBuffer }[];
      /** On a link: how much the in-game link has done so far (see `Emulator.link_activity`). */
      activity?: number;
      /** On a DS: the Rumble Pak moved during this frame. */
      rumble?: boolean;
    }
  /** On a link: a digest of every console's state after `frame` frames (see `netplay.ts`). */
  | { type: "hash"; frame: number; hash: number }
  | { type: "save"; data: ArrayBuffer }
  /** The GBA cartridge in a DS's slot changed its save memory. */
  | { type: "slot2Save"; data: ArrayBuffer }
  /** A DS firmware image to keep: the console wrote to it, or it carries new user settings. */
  | { type: "firmware"; data: ArrayBuffer }
  | { type: "firmwareUser"; user: DsUser }
  | { type: "state"; slot: number; data: ArrayBuffer }
  /** The game asked for something Pipit has no answer to; the whole list so far. */
  | { type: "record"; record: Unanswered }
  /** The emulator crashed, and this worker is of no more use; `at` as in `Stop`. */
  | { type: "crashed"; record: Unanswered; at: string | null }
  /** The requests a PlayStation's BIOS did not know, or "" when there are none. */
  | { type: "requestLog"; text: string }
  | { type: "error"; message: string };

export interface RomEntry {
  /** The SHA-1 of the ROM file in hex. Its first characters go out as an entry's fingerprint, so it must stay that. */
  id: string;
  name: string;
  /** Absent in entries from before the Game Boy core: those are Advance games. */
  system?: System;
  /**
   * What Pipit first read as the title and game code (for a Game Boy game, from
   * the wrong place). Kept as they were only because an older Pipit sending or
   * receiving a game matches on them; everything else uses `header`.
   */
  title: string;
  gameCode: string;
  /**
   * The game's name and number, read from its ROM by the rules numbered `rev`
   * (`HEADER_REV`). Absent only when the ROM's data is gone.
   */
  header?: GameHeader & { rev: number };
  size: number;
  addedAt: number;
  lastPlayed: number;
  /** A DS game's GBA slot: "empty", "rumble" (the Rumble Pak, the default) or a GBA game's id. */
  slot2?: string;
  /** A DS game's save chip, named by the player ("eeprom4k" … "flash64m"); absent or "auto" lets Pipit tell. */
  saveType?: string;
  /** When the save last changed (the game wrote it, or a save was imported or received). */
  savedAt?: number;
  /** When this game or its save last went to or came from another device; the library marks a save changed since. */
  transferredAt?: number;
  /** The save file picked to load and write back to (a `SaveFile.saveId`); absent, or gone, means the first one. */
  activeSave?: string;
}

/**
 * One of a game's battery saves (not a save state), kept in the store
 * `saveFiles` under `${romId}:${saveId}`. A game has none, one or several.
 */
export interface SaveFile {
  key: string;
  romId: string;
  saveId: string;
  name: string;
  /** Null for a new empty save: the game starts without one and its first write fills it. */
  data: ArrayBuffer | null;
  createdAt: number;
  /** When the data last changed; 0 for a save from before saves were dated. */
  updatedAt: number;
}

/** A save file without its data, as the library lists it (oldest first). */
export interface SaveInfo {
  saveId: string;
  name: string;
  /** Bytes; 0 for an empty save. */
  size: number;
  createdAt: number;
  updatedAt: number;
  /** The picked one, loaded when the game starts and written back to. */
  active: boolean;
}

/**
 * What sort of program an entry of the Other tab is: "generic" (a folder and a
 * file the user named) or a game the shell finds in a folder by itself
 * ("infinite-fusion-2", Pokémon Infinite Fusion 2). Read with `programKind()`,
 * so a kind this build does not know still shows as a generic entry.
 */
export type ProgramKind = "generic" | "infinite-fusion-2";
export const PROGRAM_KINDS: ProgramKind[] = ["generic", "infinite-fusion-2"];

/** The name a new Pokémon Infinite Fusion 2 entry gets; the user may rename it. */
export const INFINITE_FUSION_NAME = "Pokémon Infinite Fusion 2";

/**
 * A program the Other tab launches through the desktop shell. The page never
 * holds a path it can launch: `folderId` and `executableId` are the shell's
 * ids (kept across restarts in its registry), and `folderPath` is only a label.
 */
export interface ProgramEntry {
  /** The page's own id; it stays when the folder is picked again. */
  id: string;
  /** The user's label. */
  name: string;
  kind: ProgramKind;
  /** The shell's id of the picked folder. */
  folderId: string;
  /** The folder as the user picked it, for showing and error messages only; never sent to the shell. */
  folderPath: string;
  /** The program inside that folder, such as "Game.exe". */
  fileName: string;
  /** The shell's id of the program; replaced when the folder is picked again. */
  executableId: string;
  /** The arguments as the user typed them; split only at launch. */
  args: string;
  addedAt: number;
  /**
   * Pokémon Infinite Fusion 2 only: the save slot to open ("File B"). The
   * shell sets the other slots aside while the game runs; without a pick the
   * game opens the slot it saved last.
   */
  saveSlot?: string;
}

/** An entry's kind, with anything unknown read as "generic". */
export function programKind(entry: { kind?: string }): ProgramKind {
  return PROGRAM_KINDS.find((kind) => kind === entry.kind) ?? "generic";
}

/** Keys in the order the remapping screens list them (X and Y are the DS's). */
export const KEY_NAMES: KeyName[] = ["A", "B", "X", "Y", "L", "R", "Start", "Select", "Up", "Down", "Left", "Right"];
/** The same for the PlayStation: cross, circle, square, triangle, L1, R1 and so on. */
export const PS1_KEY_NAMES: KeyName[] = ["B", "A", "Y", "X", "L", "R", "L2", "R2", "Start", "Select", "Up", "Down", "Left", "Right"];

/** Emulator actions that keys and controller buttons can drive besides GBA keys. */
export type EmulatorAction = "FastForward" | "Pause";
export const EMULATOR_ACTIONS: EmulatorAction[] = ["FastForward", "Pause"];

/** Everything a controller button can be bound to. */
export type ControllerAction = KeyName | EmulatorAction;

/** Which controller button (Gamepad API index) drives each action. */
export interface ControllerMapping {
  buttons: Partial<Record<ControllerAction, number>>;
  /** The left stick also works as the D-pad. */
  stickDpad: boolean;
}

/** Standard-mapping defaults (Xbox / PlayStation / Switch Pro all follow it). */
export const DEFAULT_MAPPING: ControllerMapping = {
  buttons: {
    A: 0,
    B: 1,
    X: 2,
    Y: 3,
    L: 4,
    R: 5,
    Select: 8,
    Start: 9,
    Up: 12,
    Down: 13,
    Left: 14,
    Right: 15,
    FastForward: 7, // RT / R2
  },
  stickDpad: true,
};

/** The same for the PlayStation: each button where the console has it. */
export const PS1_DEFAULT_MAPPING: ControllerMapping = {
  buttons: {
    B: 0,
    A: 1,
    Y: 2,
    X: 3,
    L: 4,
    R: 5,
    L2: 6,
    R2: 7,
    Select: 8,
    Start: 9,
    Up: 12,
    Down: 13,
    Left: 14,
    Right: 15,
    FastForward: 10, // pressing the left stick, as R2 is taken
  },
  stickDpad: true,
};

/** Human names for standard-mapping button indices. */
export const GAMEPAD_BUTTON_NAMES: Record<number, string> = {
  0: "A / ✕",
  1: "B / ○",
  2: "X / □",
  3: "Y / △",
  4: "LB / L1",
  5: "RB / R1",
  6: "LT / L2",
  7: "RT / R2",
  8: "Back / Share / −",
  9: "Start / Options / +",
  10: "Left stick",
  11: "Right stick",
  12: "D-pad up",
  13: "D-pad down",
  14: "D-pad left",
  15: "D-pad right",
  16: "Home",
};

/** Everything a keyboard key can be bound to: GBA keys plus emulator actions. */
export type KeyboardAction = KeyName | EmulatorAction;

/** Keyboard binding per action, as `KeyboardEvent.code` values ("" = unbound). */
export type KeyboardMapping = Record<KeyboardAction, string>;

export const DEFAULT_KEYBOARD: KeyboardMapping = {
  A: "KeyZ",
  B: "KeyX",
  X: "KeyW",
  Y: "KeyQ",
  L: "KeyA",
  R: "KeyS",
  Start: "Enter",
  Select: "Backspace",
  Up: "ArrowUp",
  Down: "ArrowDown",
  Left: "ArrowLeft",
  Right: "ArrowRight",
  L2: "",
  R2: "",
  FastForward: "Space",
  Pause: "KeyP",
};

/** The PlayStation's own bindings: as above, with L2 and R2 beside L1 and R1. */
export const PS1_DEFAULT_KEYBOARD: KeyboardMapping = { ...DEFAULT_KEYBOARD, L2: "KeyE", R2: "KeyD" };

/** What a console's buttons are called in the remapping screens, which has them, and what they start with. */
export interface ControlScheme {
  actions: (KeyName | EmulatorAction)[];
  labels: Record<KeyName | EmulatorAction, string>;
  controller: ControllerMapping;
  keyboard: KeyboardMapping;
}

const LABELS: ControlScheme["labels"] = {
  A: "A",
  B: "B",
  X: "X",
  Y: "Y",
  L: "L",
  R: "R",
  L2: "L2",
  R2: "R2",
  Start: "Start",
  Select: "Select",
  Up: "D-pad up",
  Down: "D-pad down",
  Left: "D-pad left",
  Right: "D-pad right",
  FastForward: "Fast-forward (hold)",
  Pause: "Pause",
};

/** The GBA, Game Boy and DS share one set of bindings; the PlayStation has its own. */
export const HANDHELD_SCHEME: ControlScheme = {
  actions: [...KEY_NAMES, ...EMULATOR_ACTIONS],
  labels: LABELS,
  controller: DEFAULT_MAPPING,
  keyboard: DEFAULT_KEYBOARD,
};
export const PS1_SCHEME: ControlScheme = {
  actions: [...PS1_KEY_NAMES, ...EMULATOR_ACTIONS],
  labels: { ...LABELS, A: "Circle", B: "Cross", X: "Triangle", Y: "Square", L: "L1", R: "R1" },
  controller: PS1_DEFAULT_MAPPING,
  keyboard: PS1_DEFAULT_KEYBOARD,
};
export const schemeOf = (system: System | undefined): ControlScheme => (system === "ps1" ? PS1_SCHEME : HANDHELD_SCHEME);

export type TouchLayout = "auto" | "gba" | "gbasp";
/** A touch layout after "auto" has been resolved from the orientation. */
export type ResolvedTouchLayout = "gba" | "gbasp";

/** Everything the layout editor can move and resize. */
export type ControlId = "screen" | "dpad" | "abpad" | "l" | "r" | "l2" | "r2" | "select" | "start";
export const CONTROL_IDS: ControlId[] = ["screen", "dpad", "abpad", "l", "r", "l2", "r2", "select", "start"];

/** Position and size as fractions (0-1) of the stage, the player minus the toolbar. */
export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Where everything was put. L2 and R2 are there only in the PlayStation's layouts. */
export type CustomLayout = Record<Exclude<ControlId, "l2" | "r2">, Box> & Partial<Record<"l2" | "r2", Box>>;

/** The PlayStation has more buttons, so its layouts are kept apart. */
export type LayoutKey = ResolvedTouchLayout | `ps1-${ResolvedTouchLayout}`;

/** "gba" reproduces the muted colours of the original LCD; "off" shows raw palettes. */
export type ColorCorrection = "off" | "gba";

export interface Settings {
  volume: number;
  /** Integer pixel scaling instead of filling the available space. */
  integerScale: boolean;
  /** Show touch controls on devices with a mouse as well. */
  alwaysShowTouch: boolean;
  /** Where the touch controls go: beside the screen (GBA) or below it (GBA SP). */
  touchLayout: TouchLayout;
  /** Layouts arranged in the editor, per touch layout; absent = the stock layout. */
  touchLayouts: Partial<Record<LayoutKey, CustomLayout>>;
  colorCorrection: ColorCorrection;
  /** How far towards the LCD look, 0-100. */
  colorStrength: number;
  /** Playing together: show the other players' screens beside your own. */
  sideScreens: boolean;
  /** Button mappings, keyed by controller id. */
  controllerMappings: Record<string, ControllerMapping>;
  keyboardMapping: KeyboardMapping;
  /** The same two for the PlayStation, whose buttons are others. */
  ps1ControllerMappings: Record<string, ControllerMapping>;
  ps1KeyboardMapping: KeyboardMapping;
  /** Playing together: where players find each other, and an optional relay. */
  connection: ConnectionSettings;
}

/**
 * `server`: a PeerJS introduction server as a URL (empty = the public one).
 * `relayUrl` and its credentials: a TURN relay for players behind strict NATs
 * (empty = none; the hosting guide explains running one).
 */
export interface ConnectionSettings {
  server: string;
  relayUrl: string;
  relayUsername: string;
  relayCredential: string;
}

export const DEFAULT_CONNECTION: ConnectionSettings = { server: "", relayUrl: "", relayUsername: "", relayCredential: "" };

export const DEFAULT_SETTINGS: Settings = {
  volume: 0.8,
  integerScale: false,
  alwaysShowTouch: false,
  touchLayout: "auto",
  touchLayouts: {},
  colorCorrection: "gba",
  colorStrength: 100,
  sideScreens: false,
  controllerMappings: {},
  keyboardMapping: DEFAULT_KEYBOARD,
  ps1ControllerMappings: {},
  ps1KeyboardMapping: PS1_DEFAULT_KEYBOARD,
  connection: DEFAULT_CONNECTION,
};

/** Number of save-state slots offered in the UI. */
export const STATE_SLOTS = 3;

/** The DS card save chips a player can name, with their labels (see `RomEntry.saveType`). */
export const SAVE_TYPES: [string, string][] = [
  ["auto", "Auto (detected)"],
  ["eeprom4k", "EEPROM 4 Kbit (512 B)"],
  ["eeprom64k", "EEPROM 64 Kbit (8 KB)"],
  ["eeprom512k", "EEPROM 512 Kbit (64 KB)"],
  ["fram256k", "FRAM 256 Kbit (32 KB)"],
  ["eeprom1m", "EEPROM 1 Mbit (128 KB)"],
  ["flash2m", "Flash 2 Mbit (256 KB)"],
  ["flash4m", "Flash 4 Mbit (512 KB)"],
  ["flash8m", "Flash 8 Mbit (1 MB)"],
  ["flash16m", "Flash 16 Mbit (2 MB)"],
  ["flash32m", "Flash 32 Mbit (4 MB)"],
  ["flash64m", "Flash 64 Mbit (8 MB)"],
];
