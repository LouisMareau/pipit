# Saved list of external programs: design

Date: 2026-12-07. Status: implemented and verified on the desktop dev build (see Verification). Card: Saved list of external programs (items st_926c96d6, st_bf5ffa4c).

## Question

The Other tab must become a launcher: the user adds a program (installed folder plus the executable in it), names it, and Pipit remembers it on this device, starts it, shows whether it runs, and says clearly when it has gone missing. Before the engineers start we need to fix: the entry fields, where and how it is stored, how a missing folder or program is detected, how run state maps to entries, what happens to a running entry across a restart, and the `kind` values.

## Answer in one paragraph

Keep entries in a new IndexedDB store `programs` (database version 2 to 3, no data migration, `onupgradeneeded` already creates missing stores) with the fields `id, name, kind, folderId, folderPath, fileName, executableId, args, addedAt`. The page never holds a path it can launch: `folderId` and `executableId` are the shell's ids, and the shell persists them in `registry.json`, so they survive a restart as long as the file is still there; `folderPath` is only a label. Missing is detected from `list_registry` when the panel opens (id absent or `exists: false`) and from the `launch` error codes `unknown_executable`, `unknown_folder`, `file_missing`, `outside_folder`; the fix is `pick_folder` then `check_executable(folderId, fileName)`, which yields a fresh `executableId` stored on the same entry. Run state is a map from `executableId` to run, built from `list_runs` at panel open and kept by one `onStarted` and one `onExited` listener. After a restart of Pipit itself a running program shows as idle, because the shell's run table lives in memory. **One gap blocks the add flow: the bridge has no command that lists the files in a folder, so the user cannot choose the executable.** A small new shell command (`list_executables`) is needed before the add dialog, or the user types the file name.

## Findings

1. **What the bridge gives the page** (seven commands, two events, ids only): `pickFolder`, `checkExecutable(folderId, fileName)`, `listRegistry`, `forget(id)`, `launch(executableId, args)`, `stop(runId)`, `listRuns`, `onStarted`, `onExited`, each returning `{ok, value}` or `{ok: false, code}`, with `not_available` outside the shell. Source: `web/src/platform/desktop.ts`, `desktop/README.md`, `docs/research/desktop-launch-bridge.md`. <!-- checked: e389791 | web/src/platform/desktop.ts, desktop/README.md, docs/research/desktop-launch-bridge.md -->

2. **There is no way to see inside a folder (gap).** `pick_folder` returns an id and a display path; `check_executable` takes a file name the caller already knows; `list_registry` lists only what was registered. So "choose the executable in the folder" cannot be a pick from a list with today's commands. Decision: add `list_executables(folderId)` to the shell, returning the file names of the programs directly in that folder (Windows: `.exe` only, non-recursive, sorted, capped at about 200), with error `unknown_folder`; it needs the same wiring as the others (`build.rs` command list, `allow-list-executables` in `capabilities/main.json`, README row, a wrapper `listExecutables` in `desktop.ts`). It reveals names only, never paths. Fallback if the team prefers not to touch the shell: a text field for the file name, with `not_found` as the error. The list is the better experience and keeps the page from guessing.

3. **Ids survive a restart.** The shell saves folders and programs in `registry.json` in the app data folder after every change and, on load, re-verifies each entry and drops the dead ones (bridge note, finding 6). So an entry's `executableId` is valid after a restart as long as the file is still in its folder. `pick_folder` on a folder already registered returns the same id and `check_executable` on the same file returns the same `executableId` (verification table). <!-- checked: e389791 | docs/research/desktop-launch-bridge.md -->

4. **Storage.** `web/src/platform/storage.ts` opens database `pipit` at `DB_VERSION = 2` and its `onupgradeneeded` creates every store that does not exist yet from a list of `[name, keyPath]`. Adding `["programs", "id"]` and bumping to 3 therefore migrates nothing and touches no ROM, save or state. Functions to add, in the same style as the ROM ones: `listPrograms()` (sorted by `addedAt`), `putProgram(entry)`, `deleteProgram(id)`. Pitfalls to handle or accept: (a) the connection has no `onversionchange` handler, so a second tab holding version 2 open blocks the upgrade until it is closed; adding `db.onversionchange = () => db.close()` in `open()` is cheap and worth doing; (b) a browser that already ran version 3 refuses an older build (`VersionError`), which only matters if someone rolls back the site; (c) IndexedDB is per origin, and the desktop shell serves the page from `http://localhost:5173` in `tauri dev` and from `http://tauri.localhost` in the release build, so entries made in one are not seen in the other, while `registry.json` is shared. Harmless, but the tester should not be surprised. I did not check whether the save export or the device transfer code (`features/`, `platform/transfer.ts`) enumerates stores; the engineer should grep for `objectStoreNames` and `getAll` before shipping. <!-- checked: e389791 | web/src/platform/storage.ts -->

5. **The entry type** (`web/src/types.ts`):

   ```ts
   export type ProgramKind = "generic";
   export interface ProgramEntry {
     id: string;            // random, made by the page (crypto.randomUUID())
     name: string;          // the user's label, 1 to 60 characters
     kind: ProgramKind;     // "generic" for now
     folderId: string;      // the shell's id of the picked folder
     folderPath: string;    // the folder as the user picked it, for showing and for error messages only
     fileName: string;      // the program inside that folder, e.g. "Game.exe"
     executableId: string;  // the shell's id; replaced when the folder is picked again
     args: string;          // what the user typed, kept as text
     addedAt: number;
   }
   ```

   `id` is the page's own and never changes, so cards, edits and event handlers keep their identity when `executableId` is replaced. `folderPath` is a snapshot: it can go stale if the folder moves, and it is never sent to the shell. `args` is stored as the user's text and turned into the `string[]` the bridge wants only at launch: a line split on spaces with double quotes grouping, a backslash only escaping a quote (so Windows paths such as `C:\Games` survive), at most 64 items of 4096 bytes. Storing text keeps the edit box exactly as typed; the parse is one small function with a unit-sized check. `bad_args` from the shell is shown as "These arguments are too long or contain a character the program cannot take". Do not add `lastPlayed` or `running` fields: running is not persisted (finding 8).

6. **`kind`.** Allowed values: `"generic"` only, for now. Stored as a string and read with a fallback (`entry.kind ?? "generic"`, and an unknown value is treated as generic), so a later kind such as `"emulator"` can add its own detection and artwork without a store migration, and an older build that meets a newer kind still shows the card. Each future kind is a small object in `web/src/features/` keyed by kind (`detect(folder files)`, `artwork`), not a subclass; nothing of this is built now.

7. **Detecting a missing folder or program.** Three places, one function `programStatus(entry, registry)` returning `ok | folder_missing | program_missing | needs_pick`:
   - *Panel open and on window focus*: `listRegistry()`. The entry's `executableId` is absent from `executables` (the shell dropped it on load, or it was forgotten) means `program_missing`/`needs_pick`; present with `exists: false` means `program_missing`; its folder absent or `exists: false` means `folder_missing`. One call serves every card.
   - *At launch*: the codes `unknown_executable`, `unknown_folder`, `file_missing`, `outside_folder` mean the entry cannot be launched as it is: show the same error state. `not_available` (the shell refused or is absent) is a different message ("The desktop app could not be reached"). `already_running` is not an error: show running and use the returned `runId`. `spawn_failed` shows "Windows would not start it" with the message text kept in a tooltip, and the entry stays usable.
   - *Readable text*: "The folder `<folderPath>` is gone or has moved." / "`<fileName>` is no longer in `<folderPath>`." Offer one button, "Pick the folder again". A Windows launcher that hands off (the System32 `notepad.exe` stub) will exit at once with code 0; the card shows idle, which is true to the shell, and a later pass could add "started, handed off" (bridge note, Verification point 1).

8. **The re-pick flow.** Button runs `pickFolder()`; on `null` (cancel) nothing changes. Then `checkExecutable(newFolderId, entry.fileName)`; on success the entry gets the new `folderId`, `folderPath` and `executableId` and keeps `name`, `args`, `kind` and `id`; on `not_found` say "That folder has no `<fileName>`" and, if `list_executables` exists, let the user choose another file from it (same dialog as Add). Afterwards `forget` the old `executableId` when it still exists in the registry and no other entry uses it, so the registry does not collect dead rows. If the user picks the same folder again after restoring it, the shell returns the same ids and nothing needs replacing.

9. **Run state.** Keyed by `executableId`, because that is what both events carry (`{runId, executableId, pid}` and `{runId, executableId, code, signal, stopped}`). A module `web/src/features/programs.ts` owns `Map<executableId, {runId, pid}>`:
   - one `onStarted` and one `onExited` registration for the page's life (the bridge emits to every listener, so a second registration doubles every event); keep the returned `unlisten` functions;
   - register the listeners first, then call `listRuns()` to seed the map (so a start between the two is not lost), then render;
   - `onExited` removes the entry and remembers `{code, signal, stopped}` as "last result" in memory; a non-zero code that was not `stopped` shows "Exited with code N" (print `code >>> 0` in hex when it is negative); zero or a stop shows plain idle;
   - the Stop button calls `stop(runId)`; the card goes idle on the exit event, not on the call's return;
   - `launch` returns `{runId, pid}`; use it to set running immediately in case the event comes first, and ignore a duplicate;
   - two entries that point at the same file share one `executableId` (registering the same file twice returns the same id), so both show running and both disable Launch, which matches the shell's rule of one live run per program. State this on the card ("running from another entry") only if the engineer finds it confusing; do not block creating the second entry.

10. **A running program when Pipit restarts.** Closing the window kills nothing and the run table lives in the shell's memory, so after a full restart of Pipit the programs may still run but `list_runs` is empty: the card shows idle and Launch starts a second instance. A reload of only the page (shell still alive) is covered by `list_runs`. Decision: accept and say so in the docs; do not add process discovery. If the user wants it later, it needs a new shell command and would be per-platform work.

11. **Removal.** Confirm text: `Remove "<name>" from the list? The program and its files stay where they are.` Use the existing `ConfirmDialog` (`web/src/ui/confirm-dialog.ts`, instantiated in `ui/app.ts`) rather than `window.confirm`, which the ROM removal in `ui/library.ts:294` still uses, so the dialog is accessible and styled; the engineer decides how `Library` reaches it (a callback like `onPlay`). Removing an entry deletes the row, then `forget(executableId)` if no other entry uses it, and `forget(folderId)` only when no remaining entry uses that folder (`forget` on a folder drops its programs). A running program is not stopped by removal; disable Remove while running, or say "It keeps running" in the confirm text. Prefer disabling. `forget` only edits the shell's list, never the disk.

12. **Browser build.** `otherPanel()` already returns the explanation when `isDesktop()` is false; the new code must keep that branch first and never call `listPrograms()` or open the `programs` store from the browser panel. The store itself is created in every browser (the version bump runs everywhere) but stays empty; that is fine. <!-- checked: e389791 | web/src/ui/library.ts -->

13. **Order of work.** Storage and the pure parts (entry type, args parse, `programStatus`) come first and can be tested without the shell. `list_executables` (Rust plus wrapper plus capability) must land before the add dialog. The cards, then the missing-state handling, build on the same module.

## Uncertainties

- Whether the save export or the device transfer code walks all stores: not read. Confirm with `Grep` on `objectStoreNames`, `getAll` and the export code before the store ships.
- The exact line limit and sort of `list_executables` are a proposal, not a measured need; a folder of an installed game may hold hundreds of `.exe` files (redistributables, crash reporters). Check on a real install and consider showing the biggest or most plausible first.
- Whether `onversionchange` needs more than closing the connection (the open promise is cached in `dbPromise`, so after closing it must be reset to `null`). The engineer should write it so the next call reopens.
- Handed-off launchers (Store apps, launchers that start a child and exit): the shell cannot tell, so the card will show idle although the program runs. Not solved here.
- `pick_folder` accepts any folder that is not a drive root (bridge note, point 4): a user can add a program from `C:\Windows\System32`. The review item of the bridge card owns that question; this feature does not widen it, but `list_executables` should not make it easier to browse such folders, so it returns names only for folders the user picked.

## Recommendations

1. Add a shell item (engineer, before the add dialog): `list_executables(folderId)` with its capability, README row and `listExecutables` wrapper, and a test that a folder with spaces and non-ASCII names lists correctly. It is a new item on the card; the existing checklist does not cover it.
2. Storage item: add `ProgramKind`/`ProgramEntry` to `web/src/types.ts`, the `programs` store and `DB_VERSION = 3` to `storage.ts`, `listPrograms`/`putProgram`/`deleteProgram`, and an `onversionchange` handler that closes and resets `dbPromise`.
3. A pure module `web/src/features/programs.ts`: `parseArgs(text): string[]`, `programStatus(entry, registry)`, and the run map with one-time listeners seeded by `listRuns()`.
4. Add dialog: pick folder, list executables (or type the name), name defaulting to the file name without `.exe`, args field; edit dialog allows name, args and re-pick.
5. Cards: Launch/Stop, running indicator, last-exit text, error states with "Pick the folder again", Remove through `ConfirmDialog`; disable Remove while running.
6. Docs: say that entries are per origin (dev and release builds do not share them), that a restart of Pipit forgets which programs it started, and that removing an entry never touches the files.

## Verification

Run on Windows 11 against the work folder's code (`web/src` and `desktop/src-tauri/src` compared identical to the tested copy). The desktop runs used the debug shell from `cargo build` in `desktop/src-tauri` with the Vite dev server on `http://localhost:5173`, which is what `npm run dev` in `desktop/` starts. They were driven over WebView2's DevTools port (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=… --mute-audio`, with a throwaway `WEBVIEW2_USER_DATA_FOLDER`). The real native folder picker was answered by setting its "Folder:" box and sending it `IDOK`, not by mouse. The test folder was `…\Jeux d’essai é ü\Mon Programme ñ` and the program a copy of `cmd.exe` named `Outil é.exe`, launched with `/c ping -n 4 127.0.0.1`, `/c exit 7` and `/c ping -n 60 127.0.0.1` as arguments.

| Check from the item | Result | Evidence |
|---|---|---|
| Add an entry through the folder picker, folder with spaces and non-ASCII characters | **pass** | The native picker returned the folder; the dialog showed `…\Jeux d’essai é ü\Mon Programme ñ` exactly. Saving `Outil é.exe` listed the card as `Outil é.exe · …\Mon Programme ñ`. |
| Launch, see running | **pass** | The card took the `running` class and the status read "Running" within the first poll. |
| Idle on exit | **pass** | With `ping -n 4` the card went back to "Launch" with an empty status about 3.2 s after the click. With `/c exit 7` it showed "Exited with code 7". |
| Stop | **pass** | Stop on `ping -n 60` returned the card to idle in about 330 ms with no exit text. Remove was `aria-disabled` while it ran. |
| Restart Pipit, entry kept | **pass** | After killing the shell process and starting it again, the card was back with the same name, file and folder, and it launched and stopped again. *The restart was a forced kill, not a window close; no program was running across it, so the "running is forgotten after a restart" case (finding 10) was not exercised.* |
| Rename the folder: readable error, re-pick | **pass** | After renaming the folder to `Mon Programme déplacé` and reloading, the card read "The folder …\Mon Programme ñ is gone or has moved.", Launch was hidden and "Pick the folder again…" shown. Re-picking the renamed folder cleared the error, the card showed the new path, the entry kept its name and arguments, and it launched from the new place. |
| Remove with confirm | **pass** | The confirm dialog asked `Remove "Outil é" from the list? The program and its files stay where they are.`; after Remove the list read "Nothing added yet.", `Outil é.exe` was still on disk, and the shell's `registry.json` was back to empty folders and executables. |
| No console errors in the desktop page | **pass** | No error, warning or exception on the page across the whole run. |
| Browser build: no add button, no errors | **pass** | Headless Chrome with `--mute-audio` on the same dev server: the Other panel shows only "Starting other programs from Pipit needs the desktop app.", with no add button, no dialog, no cards and no `@tauri-apps` module fetched. The console had only Vite's two debug lines. |
| `npm run lint` in `web/` | **pass** | Exit 0 on a copy of the work folder after `npm ci --offline`; this includes the WASM rebuild and `tsc --noEmit`. |
| `cargo build` in `desktop/src-tauri` | **pass** | `cargo build --offline`: exit 0, no warnings. |
| Release build (`tauri build`) | **not run** | Not part of the item. Entries made in the dev build will not show there, because the release page has another origin (finding 4c). |
| Real mouse and keyboard in the native picker | **not run** | The picker was answered programmatically, as described above. |

## Changes

2026-12-07: first version.
2026-12-07: Verification section added (st_bf5ffa4c); status line updated.
