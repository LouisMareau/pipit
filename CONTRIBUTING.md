# Contributing

Thanks for looking! A few conventions keep the project easy to navigate.

## Where things go

| You are changing… | Put it in |
|-------------------|-----------|
| How the GBA is emulated (CPU, memory, video, audio, saves, BIOS) | `crates/gba/src/<subsystem>/` |
| How the PlayStation is emulated | the processor in `crates/mips/src/`, the console around it in `crates/ps1/src/` (transfers in `dma.rs`, counters in `timers.rs`, the screen clock in `video.rs`, drawing in `gpu/`, the shown picture in `screen.rs`, the controller port in `sio.rs`, memory cards in `card.rs`, how the BIOS is built in `bios/`) |
| The PlayStation BIOS (read [the rules](docs/ps1-bios/rules.md) first) | `crates/ps1/src/bios/`; no build step, it is assembled when a console is made ([building](docs/ps1-bios/building.md)) |
| The log of unknown BIOS requests, and a player's own BIOS file in the web app | `crates/ps1/src/requests.rs` and `web/src/ui/request-log.ts`; `web/src/features/ps1-bios.ts` |
| Homemade PlayStation programs and their web check | `scripts/lib/ps1-demo.mjs`, `ps1-cube.mjs` (3D) and `ps1-save-demo.mjs`, put together by `ps1-asm.mjs`, checked by `scripts/lib/ps1-web-check.mjs` and `ps1-control-check.mjs`; `scripts/make-ps1-programs.mjs` writes the first and the last as files |
| The PlayStation speed measurement | the scene in `scripts/lib/ps1-scene.mjs`, the page in `web/bench.html` and `web/src/bench.ts`, `pipit bench` in `crates/cli/src/bench.rs` ([how to run it](tests/README.md#measure-the-speed)) |
| The recorded PlayStation test results | `tests/expectations/ps1.txt` (rules in [tests/README.md](tests/README.md#the-recorded-results)) |
| What JavaScript can call | `crates/wasm/` |
| Command-line tooling, test harness glue | `crates/cli/` |
| Anything a user sees or touches | `web/src/ui/` |
| App-level features (save states, fast-forward, rewind, cheats, screenshots) | `web/src/features/` |
| Browser/OS plumbing (storage, audio output, gamepads, files, PWA) | `web/src/platform/` |
| How a game is named and numbered, what a player's answer holds, the rules for the lights | `web/src/features/gamelist/`; Pipit's version and how to raise a release are described with them in [docs/game-list.md](docs/game-list.md) |
| Native commands for the desktop app (folders, launching programs) | `desktop/src-tauri/src/` (`bridge.rs`, `runs.rs`), registered in `src/main.rs`, `build.rs` and `capabilities/main.json` under `desktop/src-tauri/` |
| A kind of program in the Other tab | its name in `web/src/types.ts`, its detection in `desktop/src-tauri/src/games.rs` (steps in [docs/architecture.md](docs/architecture.md#adding-a-program-kind)) |
| Reference material and design notes | `docs/` |
| An outside source the code, tests or scripts rely on | [docs/sources.md](docs/sources.md) |
| Records of how Pipit is made (BIOS routines, prompts, decisions) | [docs/provenance/](docs/provenance/README.md) |
| The PlayStation BIOS's facts, rules and checking | [docs/ps1-bios/](docs/ps1-bios/README.md) |

Add a new source to [docs/sources.md](docs/sources.md) in the same change as the code that uses it; the reviewer checks it.

Never commit ROMs, saves or BIOS files. `.gitignore` blocks the common extensions.

## Code style

- Rust: `cargo fmt` and `cargo clippy --workspace -- -D warnings` must pass.
- TypeScript: `npm run lint` and `npm test` in `web/`.
- Comments explain *why*, and point at the hardware behaviour being modelled
  (cite [GBATEK](https://problemkaputt.de/gbatek.htm) sections where useful).
- Keep modules focused: one hardware block per module.
- PlayStation: take facts from psx-spx's `stable` branch, never its text, and no code from GPL emulators or DuckStation.

## Tests

```bash
sh scripts/fetch-test-roms.sh   # once
cargo test --workspace
```

New emulation behaviour should come with a test — either a unit test next to the code
or an expectation in `tests/expectations/` for a test ROM.

For the PlayStation alone, after fetching and building its test files ([tests/README.md](tests/README.md#playstation)):

```bash
cargo test --release -p pipit-mips -p pipit-ps1
```

## Rust version

The Rust version is pinned, so a new Rust release cannot turn CI red by itself. It is written in four places that must match: `channel` in `rust-toolchain.toml`, and `toolchain` in `.github/workflows/ci.yml` (twice) and `.github/workflows/deploy.yml`.

To raise it, change all four, run every step of `ci.yml` locally, fix what the new compiler or clippy reports (rather than allowing it), and commit the version and the fixes together.

## Before you push

Run what CI runs (`.github/workflows/ci.yml`), from the repository root. Changing a text or a control in the web app can break the smoke test, so run it for those too.

```bash
sh scripts/fetch-test-roms.sh   # a test whose ROM is missing is skipped, not failed
sh scripts/build-ps1-tests.sh   # Linux or WSL; see tests/README.md
sh scripts/build-ps1-demo.sh    # Linux or WSL
sh scripts/fetch-ps1-tests.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --release
cargo build --release -p pipit-wasm --target wasm32-unknown-unknown
cargo build --release -p pipit-ps1 --target wasm32-unknown-unknown
(cd web && npm ci && npm run lint && npm test && npm run build)
```

Then serve the build in a second terminal with `cd web && npx vite preview --port 4173 --strictPort`, and run the smoke test twice, the second time with a simulated slow connection. Each run must end with `SMOKE TEST PASSED`; a failure names the checks that failed. Leave any connected controller untouched meanwhile. The first run also plays the homemade PlayStation programs, with the controller, a memory card save that must survive a reload, and a made-up BIOS file, and leaves their screenshots in `build/smoke-ps1/`. `node scripts/ps1-web.mjs` runs only that part, in under a minute and without a ROM.

```bash
node scripts/smoke-web.mjs tests/roms/gba-tests/ppu/hello.gba "http://localhost:4173/?link=local" build/smoke.png tests/roms/acid2/cgb-acid2.gbc tests/roms/nds/WordleDS.nds
node scripts/smoke-web.mjs tests/roms/gba-tests/ppu/hello.gba "http://localhost:4173/?link=local&lag=0:120" build/smoke-lag.png
```

CI also checks the public game list page; after changing it or the lists, run [its browser check](web/README.md#the-game-lists).

CI also checks that the speed page works on the built app (it does not judge how fast the machine is):

```bash
node scripts/bench-web.mjs
```

After changing "Does this game work?" or how entries are sent, also run its browser check on the built app. CI does not run it. It blocks every outside address, so no entry is ever sent.

```bash
node scripts/game-question-web.mjs
```

## Repairing a reported game

Whoever lands a repair for a game a player reported, person or agent, also records it, so that the game asks to be [tested again](docs/game-list.md#please-test-again). Once the repair is on `main`, from `web/`:

```bash
npm run repaired -- <fingerprint> --commit <rev> <what was repaired>
```

`<fingerprint>` is the report's **File fingerprint**, and `<rev>` the commit on `main` that brought the repair in (the merge, if there was one). Commit the changed `repairs.txt` by itself; it takes effect when pushed. If you do not know which file was reported, ask. Never put a made-up repair in `repairs.txt`. [More](docs/game-list.md#recording-a-repair).

## Commits

Short imperative subject line (`Add Flash 1M write cycle`), body explaining the why
when it is not obvious.

## The README

Keep `README.md` short and easy to read: what the project is, one line per important feature, how to run it, and links. Details go in `docs/`.
