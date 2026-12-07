# Desktop launch bridge: design

Date: 2026-12-07. Status: implemented and verified on Windows 11 (see Verification). Card F-216.

## Question

The web app cannot start a Windows program or read an arbitrary folder, so the Tauri shell (`desktop/src-tauri`) has to. We need a bridge that is as narrow as Tauri allows, reachable only inside the shell, and unable to run anything the user did not pick through a native dialog. Five sub-questions: capabilities, CSP, dialog, the allowlist, shell detection.

## Answer in one paragraph

Write the bridge as seven own Rust commands with no plugin besides the core (no shell, fs or dialog plugin). Gate them with `AppManifest::commands` in `build.rs` so each needs an `allow-*` permission, grant exactly those (plus `core:event:allow-listen` and `core:event:allow-unlisten`) in one `capabilities/main.json` for the window `main`, with no `remote` entry so any non-local page gets nothing. Because the commands are the real boundary, also set a CSP (today it is `null`) that blocks injected scripts. Open the folder dialog from Rust with `rfd`. The shell keeps an allowlist (folders, then executables inside them) in managed state, persisted as JSON in the app data dir, addressed by random opaque ids; `launch` takes an executable id and plain string args and nothing else. The web side detects the shell with `"__TAURI_INTERNALS__" in window` (the same test `web/src/main.ts:8` already uses), through the one helper the Other-tab card names `isDesktop()`, and imports `@tauri-apps/api` lazily.

## Findings

1. **Today's shell is bare.** `desktop/src-tauri/src/main.rs` is `tauri::Builder::default().run(generate_context!())`; `build.rs` is `tauri_build::build()`; `Cargo.toml` has only `tauri = "2"` and `tauri-build = "2"` (lock: tauri 2.12.1, tauri-build 2.7.1); there is no `capabilities/` folder; `tauri.conf.json` has `app.security.csp: null`, window label defaults to `main`, `devUrl` is `http://localhost:5173`. The web app has one Tauri check: `if (!("__TAURI_INTERNALS__" in window)) registerSW(...)` in `web/src/main.ts:8`, so the service worker is never registered in the shell. <!-- checked: e389791 | desktop/src-tauri/src/main.rs, desktop/src-tauri/build.rs, desktop/src-tauri/Cargo.toml, desktop/src-tauri/tauri.conf.json, web/src/main.ts -->

2. **Capabilities (Q1).** Per the Tauri v2 docs, every command registered with `invoke_handler` is callable by every window unless `build.rs` lists the app's commands via `tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[...]))`. Once listed, each command gets generated permissions `allow-<command>` / `deny-<command>` (underscores become dashes, no plugin prefix) and a call is refused unless a capability grants it. Capability files in `src-tauri/capabilities/` are loaded automatically; remote origins get nothing unless a capability has `remote.urls`. Source: v2.tauri.app/security/capabilities, docs.rs/tauri-build (read as search snippets, not the full pages; see Uncertainties). Decision: list all seven commands in `AppManifest`, one capability `main` with `"windows": ["main"]`, no `remote`, no `core:default` (it carries more than we need).

3. **Events (Q1/Q4).** Choose global events `desktop://started` and `desktop://exited` over per-call `Channel`: they survive a page reload and the web wrappers stay simple (`listen` from `@tauri-apps/api/event`). Cost: the capability must include `core:event:allow-listen` and `core:event:allow-unlisten` (not `core:event:default`, which also allows `emit`). A page that reloads re-syncs with `list_runs`. Events are emitted with `app.emit_to("main", ...)`.

4. **CSP (Q2).** With `csp: null` any script on the page can call `invoke`; the capability only limits which commands, not who is calling. So the command checks are the boundary (findings 6 to 9), and a CSP is the second line that stops injected script from existing at all. The app's needs, from the code: module scripts and a module worker from the same origin (`web/src/platform/emulator-client.ts:34`, no `blob:` workers); WebAssembly in that worker (`worker.ts:10,213`), so `'wasm-unsafe-eval'`; an audio worklet from a same-origin URL (`audio.ts:15`); PeerJS signalling to a host the user can configure (`netplay.ts:138-156`, default the public PeerJS server) so `connect-src` must allow `https:` and `wss:` (WebRTC media itself is not governed by `connect-src`); an `<img>` of an icon, QR codes as inline SVG, screenshots and exports as `blob:` downloads; and style set from script and markup. Proposed value for `tauri.conf.json`:

   ```json
   "security": {
     "csp": "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self' ipc: http://ipc.localhost https: wss:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'",
     "devCsp": "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self' ipc: http://ipc.localhost ws://localhost:5173 https: wss:; object-src 'none'; base-uri 'none'"
   }
   ```

   `ipc:` and `http://ipc.localhost` are what Tauri's IPC needs (Tauri CSP docs); `devCsp` exists so Vite's HMR websocket is allowed in `tauri dev`. Vite dev only needs external module scripts, so no `'unsafe-inline'` for scripts. The service worker is not registered in the shell (finding 1), so the CSP does not touch it; the browser and phone builds do not read `tauri.conf.json` at all, so they are unaffected. `style-src 'unsafe-inline'` is kept because markup written with `innerHTML` may carry `style=""` attributes (27 style-related lines in `web/src/ui`); drop it later only after a sweep. `https:` in `connect-src` means an injected script could still send data out over https; that is accepted, the CSP's job here is to keep foreign script out, and exfiltration of ROMs is not the bridge's concern. <!-- checked: e389791 | web/src/platform/emulator-client.ts, web/src/platform/worker.ts, web/src/platform/audio.ts, web/src/platform/netplay.ts, web/vite.config.ts, web/index.html -->

5. **Dialog (Q3): use `rfd` called from Rust, not `tauri-plugin-dialog`.** The plugin is itself a wrapper over `rfd`; registering it adds JS-callable commands (`open`, `save`, `message`) that need their own permission entries and let the page pass options. With `rfd::AsyncFileDialog::new().set_parent(&window).pick_folder().await` the page can ask only "open the picker", never choose its title, start directory or filters, and gets back no path it could feed elsewhere. Run it in an `async` command (it must not block the main thread; `rfd`'s async API handles the macOS main-thread rule). Make the dialog modal to the main window with `set_parent`. Add `rfd` with default features; check `cargo tree -d` for a second copy of `rfd` and `gtk` on Linux against what Tauri pulls in.

6. **Allowlist (Q4).** The shell owns two tables in a `Mutex<Registry>` held in `app.manage(...)`:
   - `folders`: `folder_id -> { path (as the dialog returned it), canonical (dunce::canonicalize result) }`
   - `executables`: `executable_id -> { folder_id, file_name, canonical }`
   - Ids are opaque, random, 128 bits, hex, prefixed `f_` or `x_` (use `getrandom`; no sequence numbers). The registry is persisted as `registry.json` in `app.path().app_data_dir()`, written after every change (write to a temp file, then rename). The page cannot write there (no fs plugin). On load every entry is re-verified (folder exists, executable still a file inside the canonical folder) and dead entries are dropped. The page stores only ids and its own labels (the F-217 saved list), never trusting that an id still works: every command re-validates. Use `dunce::canonicalize` instead of `std::fs::canonicalize` on Windows so the `\\?\` prefix is not given to `current_dir` (several programs misbehave with it); compare on the canonical form, display the dialog form.

7. **How `check_executable` stays inside the folder.** Reject a `file_name` that is empty, contains `/`, `\`, `:` or NUL, is `.` or `..`, or ends in a dot or space; require `Path::new(name).components()` to be exactly one `Normal` component. Join to the canonical folder, canonicalise again (resolves symlinks and junctions), require `is_file()` and `canonical.parent() == folder.canonical` (so the file sits directly in the folder, not deeper). On Windows accept only `.exe`: batch files go through `cmd.exe`, whose argument parsing is the known BatBadBut hole, and a launcher for emulators and games does not need them. On other platforms require the executable bit. Registering the same canonical file twice returns the existing id. Refuse a folder that is a drive root or a filesystem root at `pick_folder` time (error `folder_too_broad`).

8. **How `launch` stays safe.** Page input is `executable_id` and `args: string[]` only. Re-run the canonical checks from finding 7 right before spawning (a file can change after registration; a swap between check and spawn cannot be closed fully, note it). Spawn with `std::process::Command::new(&canonical_exe).args(&args).current_dir(&folder.path)`: never `cmd /c`, never a shell, each arg its own argv entry. Limit args: at most 64 entries, each at most 4096 UTF-8 bytes, no NUL (error `bad_args`). Residual risk: a script on the page can pass arbitrary args to an executable the user registered; accepted, and the reason for the CSP and for not registering batch files. Do not set `CREATE_NO_WINDOW`; the programs are GUI. Stdio: `Stdio::null()` for all three (a launcher, not a terminal; avoids full-pipe hangs).

9. **Stop and window close.** The waiter thread owns the child and blocks in `wait()`, so `stop` cannot call `Child::kill` on it. Use the `shared_child` crate (`wait` and `kill` both take `&self`), keep `Arc<SharedChild>` in the run table. On Windows `stop` first runs `%SystemRoot%\System32\taskkill.exe /PID <pid> /T /F` (fixed program, numeric argument) to take the process tree, and falls back to `kill()`; elsewhere `kill()`. Closing the Pipit window kills nothing: launched programs are the user's own and outlive the launcher (a game launched from a launcher keeps running). Say so in `README`. Exit codes: `ExitStatus::code()` is `i32`; a Windows exit code above `0x7FFFFFFF` arrives negative (the web side shows `code >>> 0` if it wants hex). On Unix a signal death gives `code: null, signal: n`.

10. **Detection and other origins (Q5).** Tauri injects `window.__TAURI_INTERNALS__` into pages it loads; `withGlobalTauri` is not set so `window.__TAURI__` does not exist and must not be used. The helper is `isDesktop()` in `web/src/platform/desktop.ts` (one helper, shared with the Other-tab card; the card text's `isDesktopShell()` is renamed to it) and returns `typeof window !== "undefined" && "__TAURI_INTERNALS__" in window`. `@tauri-apps/api` is loaded with dynamic `import()` only after `isDesktop()` is true, so the browser bundle's start-up path has no Tauri code (Vite splits it into a lazy chunk). A remote or other-origin page loaded into the window (navigation, an iframe) may also see the internals object, but the capability has no `remote.urls`, so every command, including `listen`, is refused with an error; the wrappers must catch that and report `not_available`. Keep `frame-ancestors 'none'` and never add `remote.urls`. Source for the remote rule: Tauri capabilities docs (snippet).

11. **Dev origin.** In `tauri dev` the page comes from `http://localhost:5173`; Tauri treats `devUrl` as the local app origin, so the same capability applies. One third-party report says a local-only capability did not match when a frontend came from a local HTTP port in a packaged build; this app's packaged build uses the bundled assets, so it does not apply, but the verification item should test the capability in both `tauri dev` and a `tauri build` binary.

## Command list

All commands are `async`, take only the arguments listed, and return `Result<T, BridgeError>`. `BridgeError` serialises as `{ "code": string, "message": string, "runId"?: string }` (the `message` is for logs; the web side switches on `code`). Rust names are snake_case; the JS `invoke` arguments are camelCase (Tauri's default conversion). Ids are strings. Permission for each: `allow-<name with dashes>`.

| Command | Arguments | Returns | Error codes |
|---|---|---|---|
| `pick_folder` | none | `{ folderId, displayPath }` or `null` if the user cancelled | `folder_too_broad`, `folder_unreadable`, `dialog_failed` |
| `check_executable` | `folderId: string`, `fileName: string` | `{ executableId, folderId, fileName, folderPath }` | `unknown_folder`, `bad_file_name`, `not_found`, `not_a_file`, `outside_folder`, `unsupported_type` |
| `list_registry` | none | `{ folders: [{ folderId, displayPath, exists }], executables: [{ executableId, folderId, fileName, exists }] }` | none |
| `forget` | `id: string` (a folder id also drops its executables) | `true` | `unknown_id` |
| `launch` | `executableId: string`, `args: string[]` (default `[]`) | `{ runId, pid }` | `unknown_executable`, `file_missing`, `outside_folder`, `already_running` (the error also carries `runId`, the live run), `bad_args`, `spawn_failed` |
| `stop` | `runId: string` | `true` | `unknown_run`, `stop_failed`; stopping a run that already exited is `unknown_run` |
| `list_runs` | none | `[{ runId, executableId, pid }]` of runs still alive | none |

Events (global, to window `main`; listened with `core:event:allow-listen`):

- `desktop://started`: `{ runId, executableId, pid }`, emitted after the process is spawned, before `launch` returns (the web wrapper should start listening before it calls `launch`, or use the return value).
- `desktop://exited`: `{ runId, executableId, code: number | null, signal: number | null, stopped: boolean }`; `stopped` is true when the exit followed a `stop` call. Always emitted exactly once per run, including when the process dies at once.

Run ids are random like the other ids with prefix `r_`. At most one live run per `executableId`.

### Files to add or change (Rust side)

- `desktop/src-tauri/build.rs`: `tauri_build::try_build(Attributes::new().app_manifest(AppManifest::new().commands(&["pick_folder","check_executable","list_registry","forget","launch","stop","list_runs"])))`.
- `desktop/src-tauri/capabilities/main.json`: `{ "$schema": "../gen/schemas/desktop-schema.json", "identifier": "main", "description": "Launch bridge for the main window", "windows": ["main"], "permissions": ["allow-pick-folder","allow-check-executable","allow-list-registry","allow-forget","allow-launch","allow-stop","allow-list-runs","core:event:allow-listen","core:event:allow-unlisten"] }`.
- `desktop/src-tauri/Cargo.toml`: add `rfd`, `dunce`, `getrandom`, `shared_child`, `serde` (derive), `serde_json`.
- `desktop/src-tauri/src/main.rs` plus a module (for example `bridge.rs`) with the registry, commands and `.invoke_handler(tauri::generate_handler![...])`, `.manage(...)`.
- `desktop/src-tauri/tauri.conf.json`: CSP and `devCsp` as in finding 4.

### Web side (for the engineer on `web/src/platform/desktop.ts`)

- `isDesktop(): boolean` as in finding 10.
- Wrappers `pickFolder`, `checkExecutable`, `listRegistry`, `forget`, `launch`, `stop`, `listRuns`, `onStarted(cb)`, `onExited(cb)` each returning `{ ok: true, value } | { ok: false, code }`, where `code` is a `BridgeError.code` or `not_available` (not in the shell, or the call was refused). They never throw and never log to the console in a plain browser.
- `import("@tauri-apps/api/core")` and `import("@tauri-apps/api/event")` only inside the wrappers; add `@tauri-apps/api` v2 to `web/package.json` dependencies.
- The dev-only test hook: `if (import.meta.env.DEV) window.pipitDesktop = { ... }`.

## Uncertainties

- Permission identifiers (`allow-<command>`, `core:event:allow-listen`, `core:event:allow-unlisten`) and the `remote.urls` rule come from the official docs and tauri-build docs as search snippets plus community pull requests; the pages themselves were not read in full. Confirm on first build: Tauri writes the full list of valid identifiers to `desktop/src-tauri/gen/schemas/`; an unknown identifier fails the build. *Settled by Verification: the build accepts them, and a non-local page is refused ("allowed on: URL: local").*
- That `emit_to("main", ...)` is received by a `listen` from `@tauri-apps/api/event` with only `allow-listen` granted: believed true, test it. *Settled: received, in `tauri dev` and in the release build.*
- Whether `style-src` without `'unsafe-inline'` would work: not tested; kept permissive.
- Whether `devCsp` plus Tauri's nonce injection breaks the Vite dev client: untested. *Settled: `tauri dev` loads, and Vite connects with no console error.*
- Behaviour of `taskkill /T` on programs that spawn a detached launcher child: not tested. The verification item should try `notepad.exe` (single process) and, if cheap, an exe that spawns a child. *Partly settled: `taskkill /T` takes a direct child (`cmd` → `ping`). Windows 11's `notepad.exe` hands off to the Store app and exits at once, so a detached hand-off is reported as an exit and cannot be stopped from Pipit.*
- Exact crate versions of `rfd` and `shared_child` that fit Tauri 2.12's lock file: the engineer picks the newest that does not duplicate `gtk` or `windows` crates.

## Recommendations (each a small task)

1. Implement `build.rs`, `capabilities/main.json`, CSP and the registry with `pick_folder`, `check_executable`, `list_registry`, `forget` (item st_cdc4cb48), exactly as the table above.
2. Implement `launch`, `stop`, `list_runs` and the two events (item st_0588d2ca) with `shared_child`.
3. Write `web/src/platform/desktop.ts` from the web-side list (item st_a8ca7926); rename `isDesktopShell()` in the card text to `isDesktop()` and reuse it for the Other tab.
4. In verification (item st_eee450ef) add: a call from the dev console of a page navigated to an `https://` origin is refused; `launch` with an unregistered id and with a path string returns `unknown_executable`; `check_executable` with `..\x.exe`, `a/b.exe`, `x.exe:stream`, and a `.bat` is refused; run `tauri dev` and a built binary.
5. Later, sweep `style=""` markup to drop `'unsafe-inline'` from `style-src`.

## Verification (item st_eee450ef)

**Status: every acceptance criterion passes** on Windows 11 (WebView2), Tauri 2.12.1, base commit e389791 plus this card's uncommitted changes. The runtime checks were driven from throwaway scripts, not committed. They reached the desktop window's page over WebView2's DevTools port (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<n>`) and called `window.pipitDesktop` there, as one would from the dev console. They answered the native folder dialog with window messages: `WM_SETTEXT` on its Folder box (control 1152, class `Edit`) and `BM_CLICK` on "Select Folder" (1) or "Cancel" (2). UI Automation exposes those three only as panes with no patterns, and the list items in the dialog reuse small ids, so match by class and name. The test folder was `…\rooms\…\Jeux é 日本`, holding a copy of `cmd.exe` named `Mon Jeu é.exe` (exact exit codes, a working-directory probe and a child process for `stop`), a copy of `notepad.exe`, `marker.txt` and `start.bat`.

| Check from the item | Result | Evidence |
|---|---|---|
| Pick a folder through the native dialog (`tauri dev`) | **pass** | `pickFolder()` returned `{folderId: "f_…", displayPath: "…\Jeux é 日本"}`, path shown exactly. Cancelling the dialog returned `{ok: true, value: null}`. Picking the same folder again returned the same id. |
| Register a program in it | **pass** | `checkExecutable(id, "Mon Jeu é.exe")` returned `x_…` with `fileName: "Mon Jeu é.exe"`; registering it again returned the same id. |
| Launch, started and exited events with the exit code | **pass** | `launch(x, ["/c","if","exist","marker.txt","exit","5"])` gave `{runId, pid}`, then `desktop://started` and `desktop://exited` with `code: 5, stopped: false`. Code 5 only comes back if the working directory is the picked folder. `launch(x, ["/c","exit","7"])` exited with `code: 7`. After a page reload, one `onStarted` and one `onExited` listener got exactly one `started <pid>` and one `exited 3` for one run. |
| Paths with spaces and non-ASCII characters | **pass** | Folder `Jeux é 日本` and program `Mon Jeu é.exe` throughout (dialog, register, launch, working directory, `listRegistry`). |
| `stop` | **pass** | `launch(x, ["/c","ping","-n","60","127.0.0.1"])` had a `PING.EXE` child. A second `launch` of the same entry gave `already_running` with the live `runId`, and `listRuns()` listed the run. `stop(runId)` returned `true`, then `exited` came with `stopped: true` (code 1), and the `PING.EXE` child was gone too, so `taskkill /T` took the tree. `stop` again gave `unknown_run`. |
| An id or path the user never picked is refused | **pass** | `launch` with `x_unknown`, `C:\Windows\System32\cmd.exe`, the full path of the registered `Mon Jeu é.exe`, `cmd.exe /c calc` and a folder id: all `unknown_executable`. `checkExecutable` with `..\x.exe`, `a/b.exe`, `a\b.exe`, `Mon Jeu é.exe:stream`, `""` and `.`: `bad_file_name`. `start.bat`: `unsupported_type`. `missing.exe`: `not_found`. An unknown folder id: `unknown_folder`. Args over 64 entries, with a NUL, or over 4096 bytes: `bad_args`. After `forget(folderId)` the program's id gives `unknown_executable` and a second `forget` gives `unknown_id`. |
| Nothing outside the seven commands | **pass** | From the app's own page, `invoke("plugin:shell\|execute")` is refused ("Plugin not found") and `invoke("plugin:event\|emit")` is refused (needs `core:event:allow-emit`). |
| Another origin in the window gets nothing | **pass** | With the window navigated to `https://example.com/`, `__TAURI_INTERNALS__` exists, but `list_registry`, `list_runs`, `launch`, `pick_folder` and `plugin:event\|listen` are all refused: "not allowed on window "main", webview "main", URL: https://example.com/ … allowed on: [windows: "main", URL: local]". |
| Plain browser: "not available", no console errors | **pass** | Headless Chrome with `--mute-audio` on the Vite page: `isDesktop()` is `false` and all nine calls return `{ok: false, code: "not_available"}`. No `@tauri-apps` module is fetched, and the console has only Vite's two `debug` lines. *`scripts/lib/cdp.mjs` has no `--mute-audio`, so the check used its own launcher with the same flags plus that one.* |
| Release build (`tauri build --no-bundle`, bundled files, real CSP) | **pass** | Builds in about 2 minutes. On `http://tauri.localhost/`, `list_registry` and `list_runs` answer, `launch("x_00")` gives `unknown_executable`, `listen` is allowed, and the dialog opens and cancels to `null`. `window.pipitDesktop` is absent (dev only). The emulator worker starts, and no console error or CSP warning appears on load. |
| `cargo build` / `test` / `clippy` / `fmt` in `desktop/src-tauri` | **pass** | `cargo build --offline` exit 0. `cargo test --offline`: 11 passed. `cargo clippy --offline --all-targets -- -D warnings` and `cargo fmt --check` are clean. |
| `cargo test --workspace` at the root | **pass** | Exit 0, 111 tests passed across 14 test binaries, with the test ROMs copied into `tests/roms`. |
<!-- checked: e389791 | desktop/src-tauri/src/bridge.rs, desktop/src-tauri/src/runs.rs, desktop/src-tauri/src/main.rs, desktop/src-tauri/capabilities/main.json, desktop/src-tauri/tauri.conf.json, web/src/platform/desktop.ts, web/src/main.ts -->

What the runs showed beyond the table:

1. **The card's example, `notepad.exe`, is a poor test program on Windows 11.** A copy launched from the picked folder exited with code 0 within 3 seconds: the System32 stub hands off to the Store Notepad, and the bridge reports the stub's exit correctly. No Notepad window was left running. Launchers that hand off like this will look "exited" to Pipit while the real program runs on; say so in the UI later (for example "started, handed off") rather than treating it as a failure.
2. **Events go to every listener on the page.** The bridge emits each event once. A page that registers `onExited` twice without calling the returned `unlisten` gets it twice; the UI card should keep one listener per page.
3. **The dialog opens in the last folder used** (Windows remembers it per app), so a test that clicks "Select Folder" without setting the path picks whatever folder that was.
4. **Read-through notes kept from the first version of this section:** `stop` holds the run's lock while `taskkill` runs, so the exit report can lag by that time (harmless, not measured). Also, `pick_folder` refuses only drive roots: a user who picks `C:\Windows\System32` makes `cmd.exe` registrable by page script, with page-chosen args. Refusing the Windows directory, the `Program Files` roots and the home root, or confirming the program name natively, is a design question for the review. It was not tested here.

Registry clean-up: every folder registered during the runs was forgotten, and `%APPDATA%\app.pipit.desktop\registry.json` ends with empty lists.

## Changes

2026-12-07: first version.
2026-12-07: added the Verification section (read-through only; runtime checks not run, see its status line).
2026-12-07: Verification rerun for real: every check passes in `tauri dev`, in the release binary, in a plain browser and in the cargo builds and tests. Status line and settled uncertainties updated, and the read-through notes kept.
