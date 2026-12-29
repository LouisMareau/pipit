// IndexedDB storage. Everything stays on the device: ROMs, saves and settings.

import type { ListedSystem } from "../features/gamelist/entry";
import { HEADER_REV, headerIdentity } from "../features/gamelist/identity";
import type { Run } from "../features/gamelist/run";
import type { ProgramEntry, RomEntry, SaveFile, SaveInfo, Settings, System } from "../types";
import { DEFAULT_SETTINGS, programKind } from "../types";

const DB_NAME = "pipit";
// 3 added "programs", 4 "saveFiles" (several saves per game). An upgrade only
// creates the stores that are missing (and, for 4, copies the saves into
// them), so the library, saves and states of an older version stay as they are.
const DB_VERSION = 4;

/** The id the upgrade to version 4 gives the one save each game had before. */
const FIRST_SAVE_ID = "1";

let dbPromise: Promise<IDBDatabase> | null = null;

function open(): Promise<IDBDatabase> {
  if (dbPromise) return dbPromise;
  dbPromise = new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, DB_VERSION);
    request.onupgradeneeded = (event) => {
      const db = request.result;
      for (const [name, keyPath] of [
        ["roms", "id"],
        ["romData", "id"],
        ["saves", "id"],
        ["settings", "key"],
        ["states", "key"],
        ["programs", "id"],
        ["saveFiles", "key"],
      ] as const) {
        if (!db.objectStoreNames.contains(name)) db.createObjectStore(name, { keyPath });
      }
      // Version 4: each game's one save (the store "saves", keyed by the ROM
      // id) becomes its first save file, "Save 1", with the very same bytes.
      // The copy runs inside the upgrade's own transaction, so it lands whole
      // or not at all (then the database stays at version 3 and nothing is
      // lost). The old rows stay where they were, untouched, as a backup that
      // this build reads no more; deleting a game drops its row.
      if (event.oldVersion > 0 && event.oldVersion < 4) {
        const upgrade = request.transaction!;
        const files = upgrade.objectStore("saveFiles");
        const legacy = upgrade.objectStore("saves").getAll();
        legacy.onsuccess = () => {
          for (const row of legacy.result as { id: string; data: ArrayBuffer; updatedAt?: number }[]) {
            const updatedAt = row.updatedAt ?? 0;
            const file: SaveFile = {
              key: saveKey(row.id, FIRST_SAVE_ID),
              romId: row.id,
              saveId: FIRST_SAVE_ID,
              name: "Save 1",
              data: row.data,
              createdAt: updatedAt,
              updatedAt,
            };
            files.put(file);
          }
        };
      }
    };
    request.onsuccess = () => {
      const db = request.result;
      // A newer build opened in another tab wants to upgrade: let go, or its
      // upgrade waits until this tab closes. The next call here reopens.
      db.onversionchange = () => {
        db.close();
        dbPromise = null;
      };
      resolve(db);
    };
    request.onerror = () => {
      dbPromise = null;
      reject(request.error);
    };
  });
  return dbPromise;
}

function tx<T>(store: string, mode: IDBTransactionMode, run: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  return open().then(
    (db) =>
      new Promise<T>((resolve, reject) => {
        const request = run(db.transaction(store, mode).objectStore(store));
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
      }),
  );
}

/**
 * Runs `body` in one readwrite transaction over `stores`, and resolves once it
 * is stored; when anything fails, nothing of it is. Several windows can share
 * the library, so a change that depends on what is stored must read it in here
 * too, or it undoes what another window wrote in between. `body` awaits nothing
 * but this transaction's own requests: it closes as soon as none is pending.
 */
async function change<T>(stores: string[], body: (t: IDBTransaction) => T | Promise<T>): Promise<T> {
  const t = (await open()).transaction(stores, "readwrite");
  const done = committed(t);
  try {
    const result = await body(t);
    await done;
    return result;
  } catch (error) {
    done.catch(() => {});
    try {
      t.abort();
    } catch {
      // It already ended, by the very failure thrown on here.
    }
    throw error;
  }
}

export async function listRoms(): Promise<RomEntry[]> {
  const entries = await tx<RomEntry[]>("roms", "readonly", (s) => s.getAll());
  return entries.sort((a, b) => b.lastPlayed - a.lastPlayed || b.addedAt - a.addedAt);
}

/** The files a PlayStation program comes in, by name; its first bytes decide. */
const PS1_FILE = /\.(exe|ps-exe|psexe|psx)$/i;
const PS1_MARKER = "PS-X EXE";
/** The console's memory, and the header in front of it: nothing larger can be loaded. */
const PS1_MAX_SIZE = 0x200000 + 0x800;

/** Which console `data` is for. Throws, with a message for the player, when a PlayStation file cannot be a program. */
function systemOf(name: string, data: ArrayBuffer): System {
  if (readHeaderString(data, 0, PS1_MARKER.length) === PS1_MARKER) {
    if (data.byteLength > PS1_MAX_SIZE) throw new Error(`${name} is too large for a PlayStation program: 2 MB is the most the console can load.`);
    return "ps1";
  }
  if (PS1_FILE.test(name)) throw new Error(`${name} is not a PlayStation program. Those start with "${PS1_MARKER}"; a Windows program or a disc image does not.`);
  return /\.gbc?$/i.test(name) ? "gbc" : /\.nds$/i.test(name) ? "nds" : "gba";
}

/** Puts a game or program in the library. Throws, with a message for the player, when it is refused. */
export async function addRom(file: File): Promise<RomEntry> {
  const data = await file.arrayBuffer();
  const system = systemOf(file.name, data);
  const id = await hash(data);
  // Where `title` and `gameCode` were always read, a Game Boy game's too: they
  // only serve to match games with an older Pipit (see `RomEntry.title`).
  const header = system === "nds" ? 0 : 0xa0;
  const entry: RomEntry = {
    id,
    name: file.name.replace(/\.(gba|gbc|gb|nds|exe|ps-exe|psexe|psx)$/i, ""),
    system,
    title: system === "ps1" ? "" : readHeaderString(data, header, 12),
    gameCode: system === "ps1" ? "" : readHeaderString(data, header + 0xc, 4),
    header: readHeader(system, data),
    size: data.byteLength,
    addedAt: Date.now(),
    lastPlayed: 0,
  };
  await change(["roms", "romData"], async (t) => {
    const roms = t.objectStore("roms");
    // Adding a game that is already there keeps the save it had picked.
    const existing = await request<RomEntry | undefined>(roms.get(id));
    if (existing?.activeSave) entry.activeSave = existing.activeSave;
    t.objectStore("romData").put({ id, data });
    roms.put(entry);
  });
  return entry;
}

function readHeader(system: System, data: ArrayBuffer): RomEntry["header"] {
  return { rev: HEADER_REV, ...headerIdentity(system, new Uint8Array(data)) };
}

/**
 * Gives the games added by an older Pipit their name and number, from their
 * stored ROMs. Only `header` is written. One ROM is loaded at a time (a DS
 * game's can be hundreds of MB), and a game that fails is left as it was.
 */
export async function correctHeaders() {
  for (const { id, header, system } of await listRoms()) {
    if (header?.rev === HEADER_REV) continue;
    try {
      const data = await getRomData(id);
      if (!data) continue;
      const corrected = readHeader(system ?? "gba", data);
      const t = (await open()).transaction("roms", "readwrite");
      const done = committed(t);
      const roms = t.objectStore("roms");
      // Read again in the transaction that writes: the entry may have changed since.
      const entry = await request<RomEntry | undefined>(roms.get(id));
      if (entry) roms.put({ ...entry, header: corrected });
      await done;
    } catch (error) {
      console.warn("could not read a game's header", id, error);
    }
  }
}

export async function getRomData(id: string): Promise<ArrayBuffer | null> {
  const row = await tx<{ id: string; data: ArrayBuffer } | undefined>("romData", "readonly", (s) => s.get(id));
  return row?.data ?? null;
}

export async function touchRom(id: string) {
  await updateRom(id, { lastPlayed: Date.now() });
}

/** Changes some of a library entry's fields; nothing when the game is gone. */
export async function updateRom(id: string, patch: Partial<RomEntry>) {
  await change(["roms"], async (t) => {
    const roms = t.objectStore("roms");
    const entry = await request<RomEntry | undefined>(roms.get(id));
    if (entry) roms.put({ ...entry, ...patch });
  });
}

/** Every store with rows of a game. */
const GAME_STORES = ["roms", "romData", "saveFiles", "saves", "states", "settings"];

export async function deleteRom(id: string) {
  await change(GAME_STORES, (t) => dropGame(t, id));
}

/** Deletes every row of a game, in a transaction over `GAME_STORES`. */
function dropGame(t: IDBTransaction, id: string) {
  t.objectStore("roms").delete(id);
  t.objectStore("romData").delete(id);
  t.objectStore("saveFiles").delete(gameRange(id));
  // The pre-version-4 row the upgrade left behind as a backup.
  t.objectStore("saves").delete(id);
  t.objectStore("states").delete(gameRange(id));
  t.objectStore("settings").delete(lastRunKey(id));
  t.objectStore("settings").delete(stoppedRunKey(id));
  t.objectStore("settings").delete(replacedKey(id));
}

// What is remembered of a game's runs, for a problem report: its last one, and the
// last that ended in a crash or a freeze.

const lastRunKey = (id: string) => `run:${id}`;
const stoppedRunKey = (id: string) => `stopped-run:${id}`;

export async function putRun(id: string, run: Run) {
  await tx("settings", "readwrite", (s) => s.put({ key: lastRunKey(id), run }));
  if (run.stop) await tx("settings", "readwrite", (s) => s.put({ key: stoppedRunKey(id), run }));
}

export async function getRuns(id: string): Promise<{ last: Run | null; stopped: Run | null }> {
  const read = async (key: string) => (await tx<{ run: Run } | undefined>("settings", "readonly", (s) => s.get(key)))?.run ?? null;
  return { last: await read(lastRunKey(id)), stopped: await read(stoppedRunKey(id)) };
}

// A game's battery saves. Each game has none, one or several save files (see
// `SaveFile`); `RomEntry.activeSave` picks the one the game loads and writes
// back to, and without it (or when it is gone) the oldest one is picked.
// `getSave` and `putSave` act on the picked save.

function saveKey(romId: string, saveId: string): string {
  return `${romId}:${saveId}`;
}

/** The rows of one game in a store keyed `<romId>:…` (`saveFiles`, `states`). */
function gameRange(romId: string): IDBKeyRange {
  return IDBKeyRange.bound(`${romId}:`, `${romId}:\uffff`);
}

function request<T>(r: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
}

function committed(t: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    t.oncomplete = () => resolve();
    // No `onerror`: a failed request reaches it before `t.error` is set. The
    // abort that always follows has the reason.
    t.onabort = () => reject(t.error ?? new Error("The save was not stored"));
  });
}

/**
 * Runs `body` in one transaction over a game's entry and its save files, so a
 * write cannot land on a save that another write just picked away or deleted.
 */
async function withSaves<T>(
  mode: IDBTransactionMode,
  romId: string,
  body: (files: SaveFile[], entry: RomEntry | undefined, stores: { roms: IDBObjectStore; files: IDBObjectStore }) => T,
): Promise<T> {
  const db = await open();
  const t = db.transaction(["roms", "saveFiles"], mode);
  const done = committed(t);
  const stores = { roms: t.objectStore("roms"), files: t.objectStore("saveFiles") };
  const [entry, files] = await Promise.all([
    request<RomEntry | undefined>(stores.roms.get(romId)),
    request<SaveFile[]>(stores.files.getAll(gameRange(romId))),
  ]);
  files.sort((a, b) => a.createdAt - b.createdAt || a.saveId.localeCompare(b.saveId));
  let result: T;
  try {
    result = body(files, entry, stores);
  } catch (error) {
    done.catch(() => {});
    t.abort();
    throw error;
  }
  await done;
  return result;
}

function picked(files: SaveFile[], entry: RomEntry | undefined): SaveFile | undefined {
  return files.find((f) => f.saveId === entry?.activeSave) ?? files[0];
}

function info(file: SaveFile, active: SaveFile | undefined): SaveInfo {
  return {
    saveId: file.saveId,
    name: file.name,
    size: file.data?.byteLength ?? 0,
    createdAt: file.createdAt,
    updatedAt: file.updatedAt,
    active: file === active,
  };
}

/** A new save file, created after every other one of `files` so the list keeps its order. */
function newSaveFile(romId: string, name: string, data: ArrayBuffer | null, files: SaveFile[]): SaveFile {
  const now = Date.now();
  let saveId: string;
  do saveId = `${now.toString(36)}${Math.random().toString(36).slice(2, 6)}`;
  while (files.some((f) => f.saveId === saveId));
  const createdAt = Math.max(now, ...files.map((f) => f.createdAt + 1));
  return { key: saveKey(romId, saveId), romId, saveId, name, data, createdAt, updatedAt: now };
}

/** A game's save files without their data, oldest first, the picked one marked. */
export async function listSaves(romId: string): Promise<SaveInfo[]> {
  return withSaves("readonly", romId, (files, entry) => {
    const active = picked(files, entry);
    return files.map((f) => info(f, active));
  });
}

export async function getSaveFile(romId: string, saveId: string): Promise<SaveFile | null> {
  return (await tx<SaveFile | undefined>("saveFiles", "readonly", (s) => s.get(saveKey(romId, saveId)))) ?? null;
}

/** Writes one save file's data (it must exist), and notes on the entry when a save last changed. */
export async function putSaveFile(romId: string, saveId: string, data: ArrayBuffer) {
  await withSaves("readwrite", romId, (files, entry, { roms, files: store }) => {
    const file = files.find((f) => f.saveId === saveId);
    if (!file) throw new Error(`No save ${saveId} for ${romId}`);
    const now = Date.now();
    store.put({ ...file, data, updatedAt: now });
    if (entry) roms.put({ ...entry, savedAt: now });
  });
}

/** Adds a save file (empty without `data`); it is not picked unless it is the game's only one. */
export async function createSave(romId: string, name: string, data?: ArrayBuffer): Promise<SaveInfo> {
  return withSaves("readwrite", romId, (files, entry, { roms, files: store }) => {
    const file = newSaveFile(romId, name, data ?? null, files);
    store.put(file);
    if (data && entry) roms.put({ ...entry, savedAt: file.updatedAt });
    return info(file, picked([...files, file], entry));
  });
}

export async function renameSave(romId: string, saveId: string, name: string) {
  await withSaves("readwrite", romId, (files, _entry, { files: store }) => {
    const file = files.find((f) => f.saveId === saveId);
    if (file) store.put({ ...file, name });
  });
}

/** Drops a save file for good; when it was the picked one, the oldest left is picked. */
export async function deleteSave(romId: string, saveId: string) {
  await withSaves("readwrite", romId, (_files, entry, { roms, files: store }) => {
    store.delete(saveKey(romId, saveId));
    if (entry?.activeSave === saveId) {
      const { activeSave: _gone, ...rest } = entry;
      roms.put(rest);
    }
  });
}

/** Picks the save file a game loads and writes back to from its next start. */
export async function setActiveSave(romId: string, saveId: string) {
  await withSaves("readwrite", romId, (files, entry, { roms }) => {
    if (!files.some((f) => f.saveId === saveId)) throw new Error(`No save ${saveId} for ${romId}`);
    if (entry) roms.put({ ...entry, activeSave: saveId });
  });
}

/**
 * Where an updated game went: its new entry, and the id each of its saves has
 * there. Another window may still be running the old build (`writeRunningSave`).
 */
interface Replaced {
  key: string;
  newId: string;
  saveIds: Record<string, string>;
}

const replacedKey = (oldId: string) => `replaced:${oldId}`;

/**
 * The library entry a running game has now, and the id its save has there:
 * another window may have updated the game to another build since it started.
 * Null when it is no longer in the library. `t` covers `roms` and `settings`.
 */
async function follow(t: IDBTransaction, romId: string, saveId: string | null): Promise<{ entry: RomEntry; saveId: string | null } | null> {
  const seen = new Set<string>();
  for (;;) {
    const entry = await request<RomEntry | undefined>(t.objectStore("roms").get(romId));
    if (entry) return { entry, saveId };
    seen.add(romId);
    const moved = await request<Replaced | undefined>(t.objectStore("settings").get(replacedKey(romId)));
    if (!moved || seen.has(moved.newId)) return null;
    romId = moved.newId;
    saveId = (saveId && moved.saveIds[saveId]) || null;
  }
}

/** Where a running game and its save are in the library now (see `follow`), without writing anything. */
export async function findRunningGame(romId: string, saveId: string | null): Promise<{ entry: RomEntry; saveId: string | null } | null> {
  return follow((await open()).transaction(["roms", "settings"], "readonly"), romId, saveId);
}

/**
 * Writes the save of a running game, which another window may have changed
 * since it started. A game updated to another build is followed to its new
 * entry; a game without a save, or whose save was deleted, starts a new one
 * rather than losing what it wrote. Returns where the save went, or null, with
 * nothing written, when the game is no longer in the library.
 */
export async function writeRunningSave(romId: string, saveId: string | null, data: ArrayBuffer): Promise<{ romId: string; saveId: string } | null> {
  return change(["roms", "saveFiles", "settings"], async (t) => {
    const store = t.objectStore("saveFiles");
    const running = await follow(t, romId, saveId);
    if (!running) return null;
    const { entry } = running;
    const files = await request<SaveFile[]>(store.getAll(gameRange(entry.id)));
    const file = files.find((f) => f.saveId === running.saveId) ?? newSaveFile(entry.id, `Save ${files.length + 1}`, null, files);
    const now = Date.now();
    store.put({ ...file, data, updatedAt: now });
    t.objectStore("roms").put({ ...entry, savedAt: now });
    return { romId: entry.id, saveId: file.saveId };
  });
}

/** The picked save's data; null when the game has no save, or the picked one is still empty. */
export async function getSave(romId: string): Promise<ArrayBuffer | null> {
  return withSaves("readonly", romId, (files, entry) => picked(files, entry)?.data ?? null);
}

/**
 * Writes the picked save, and notes on the entry when it last changed (see
 * `RomEntry.savedAt`). A game without a save yet gets its first one, "Save 1".
 */
export async function putSave(romId: string, data: ArrayBuffer) {
  await withSaves("readwrite", romId, (files, entry, { roms, files: store }) => {
    const file = picked(files, entry) ?? newSaveFile(romId, "Save 1", null, files);
    const now = Date.now();
    store.put({ ...file, data, updatedAt: now });
    if (entry) roms.put({ ...entry, savedAt: now, activeSave: file.saveId });
  });
}

/**
 * A newer build of a game took the old one's place: its saves, states and
 * settings move over to the new entry, and the old entry goes, leaving a record
 * of where to (`Replaced`): all of it, or nothing when any of it fails.
 */
export async function replaceRom(oldId: string, newId: string) {
  if (oldId === newId) return;
  await change(GAME_STORES, async (t) => {
    const roms = t.objectStore("roms");
    const saveFiles = t.objectStore("saveFiles");
    const states = t.objectStore("states");
    const [old, entry, oldFiles, newFiles, oldStates] = await Promise.all([
      request<RomEntry | undefined>(roms.get(oldId)),
      request<RomEntry | undefined>(roms.get(newId)),
      request<SaveFile[]>(saveFiles.getAll(gameRange(oldId))),
      request<SaveFile[]>(saveFiles.getAll(gameRange(newId))),
      request<StateEntry[]>(states.getAll(gameRange(oldId))),
    ]);
    if (!old || !entry) return;
    let activeSave = old.activeSave;
    const saveIds: Replaced["saveIds"] = {};
    for (const file of oldFiles) {
      // The new entry may hold saves of its own: a clashing id gets a fresh one.
      let saveId = file.saveId;
      if (newFiles.some((f) => f.saveId === saveId)) {
        saveId = newSaveFile(newId, file.name, null, newFiles).saveId;
        if (activeSave === file.saveId) activeSave = saveId;
      }
      saveIds[file.saveId] = saveId;
      const moved: SaveFile = { ...file, key: saveKey(newId, saveId), romId: newId, saveId };
      saveFiles.put(moved);
      newFiles.push(moved);
    }
    for (const state of oldStates) states.put({ ...state, key: `${newId}:${state.slot}`, romId: newId });
    const { id: _id, title: _title, gameCode: _code, header: _header, size: _size, activeSave: _active, ...kept } = old;
    roms.put({ ...entry, ...kept, ...(activeSave ? { activeSave } : {}), id: newId });
    dropGame(t, oldId);
    const replaced: Replaced = { key: replacedKey(oldId), newId, saveIds };
    t.objectStore("settings").put(replaced);
  });
}

export interface StateEntry {
  key: string;
  romId: string;
  slot: number;
  data: ArrayBuffer;
  savedAt: number;
}

// States belong to the running game, which another window may have updated or
// removed since it started: all three look under the entry it has now (`follow`).

/** Stores a state; false, with nothing written, when the game is no longer in the library. */
export async function putState(romId: string, slot: number, data: ArrayBuffer): Promise<boolean> {
  return change(["roms", "settings", "states"], async (t) => {
    const running = await follow(t, romId, null);
    if (!running) return false;
    const { id } = running.entry;
    const state: StateEntry = { key: `${id}:${slot}`, romId: id, slot, data, savedAt: Date.now() };
    t.objectStore("states").put(state);
    return true;
  });
}

export async function getState(romId: string, slot: number): Promise<StateEntry | null> {
  return (await readStates<StateEntry | undefined>(romId, (states, id) => states.get(`${id}:${slot}`))) ?? null;
}

/** Every saved state of a game, without their data. */
export async function listStates(romId: string): Promise<{ slot: number; savedAt: number }[]> {
  const rows = await readStates<StateEntry[]>(romId, (states, id) => states.getAll(gameRange(id)));
  return (rows ?? []).map((r) => ({ slot: r.slot, savedAt: r.savedAt }));
}

/** Reads from a game's states; null when the game is no longer in the library. */
async function readStates<T>(romId: string, read: (states: IDBObjectStore, id: string) => IDBRequest<T>): Promise<T | null> {
  const t = (await open()).transaction(["roms", "settings", "states"], "readonly");
  const running = await follow(t, romId, null);
  return running && request(read(t.objectStore("states"), running.entry.id));
}

export async function loadSettings(): Promise<Settings> {
  const row = await tx<{ key: string; value: Partial<Settings> } | undefined>("settings", "readonly", (s) =>
    s.get("settings"),
  );
  return { ...DEFAULT_SETTINGS, ...(row?.value ?? {}) };
}

export async function saveSettings(settings: Settings) {
  await tx("settings", "readwrite", (s) => s.put({ key: "settings", value: settings }));
}

/** The last published game list that could be read, as `putListCopy` got it; null when there is none. */
export async function getListCopy(console: ListedSystem): Promise<string | null> {
  const row = await tx<{ key: string; text: string } | undefined>("settings", "readonly", (s) => s.get(`list:${console}`));
  return row?.text ?? null;
}

export async function putListCopy(console: ListedSystem, text: string) {
  await tx("settings", "readwrite", (s) => s.put({ key: `list:${console}`, text }));
}

/** The Other tab's programs, oldest first. */
export async function listPrograms(): Promise<ProgramEntry[]> {
  const entries = await tx<ProgramEntry[]>("programs", "readonly", (s) => s.getAll());
  return entries.map((e) => ({ ...e, kind: programKind(e) })).sort((a, b) => a.addedAt - b.addedAt);
}

/** Adds a program, or replaces the one with the same id. */
export async function putProgram(entry: ProgramEntry) {
  await tx("programs", "readwrite", (s) => s.put(entry));
}

/** Drops a program from the list; its files on disk are not touched. */
export async function deleteProgram(id: string) {
  await tx("programs", "readwrite", (s) => s.delete(id));
}

async function hash(data: ArrayBuffer): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-1", data);
  return Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, "0")).join("");
}

function readHeaderString(data: ArrayBuffer, offset: number, length: number): string {
  const bytes = new Uint8Array(data, offset, Math.min(length, Math.max(0, data.byteLength - offset)));
  let out = "";
  for (const b of bytes) {
    if (b === 0) break;
    out += String.fromCharCode(b);
  }
  return out;
}

/** A file the app keeps on the device, such as the DS firmware image. */
export async function getFile(key: string): Promise<ArrayBuffer | null> {
  const row = await tx<{ key: string; data: ArrayBuffer } | undefined>("settings", "readonly", (s) => s.get(`file:${key}`));
  return row?.data ?? null;
}

export async function putFile(key: string, data: ArrayBuffer) {
  await tx("settings", "readwrite", (s) => s.put({ key: `file:${key}`, data }));
}

export async function deleteFile(key: string) {
  await tx("settings", "readwrite", (s) => s.delete(`file:${key}`));
}
