# Pipit

A clean, free Game Boy Advance and Game Boy Color emulator that runs in the browser, on your phone and on
the desktop — from one codebase. A Nintendo DS core is being built on the same foundations and already
plays games in the browser, 3D included, with the pen on the bottom screen, local wireless between
the players of a game, and a GBA game from your library in the GBA slot.

- **Accurate.** A from-scratch ARM7TDMI core, cycle-counted memory bus, scanline video
  and full audio, verified against open test ROM suites. Retail games and custom
  ROMs (decomp builds, ROM hacks) are both first-class targets.
- **Portable.** The core is plain Rust with no I/O. It compiles natively and to
  WebAssembly, so the web app, the desktop app and the test runner share it.
- **Yours.** No bundled games, no bundled BIOS. ROMs you open stay on your device.
  To play on another device, hold a game in the library and send it, with the save you
  picked for it (a game can keep several), straight to the other one: a code or a QR
  code pairs them, both show the same three words to check nobody is in between, and
  the bytes never touch a server.
  MIT licensed.

> Pipit is not affiliated with or endorsed by Nintendo.

## The Other tab

The startup page has an **Other** tab for programs that are not consoles. In the desktop app it
is a saved list: add a program from the folder where you installed it, then start it, see
whether it is running, stop it, or remove it from the list. A second button adds the fan game
Pokémon Infinite Fusion 2: you pick its folder and Pipit finds the game's program itself, and
that game plays inside Pipit's own game screen, with Pipit's keyboard, controller, touch and
volume (in the game's settings button on the top bar, as for console games),
instead of in a window of its own.
Each game is in the list once; that button hides while the game is listed. When Infinite Fusion 2
has more than one save file, its card unfolds a list so you choose the save to start on. Pipit
backs up all saves first, sets the others aside while the game runs and puts them back when it
closes (or at the next start after a crash); it never edits a save. In a desktop app built
from a source checkout, a **Rebuild and play** button next to Launch builds Pipit again, restarts
it into the new build and starts the game there ([how it works](desktop/README.md#rebuild-and-play)).

It works only in the desktop app. In a browser or on a phone the tab says that starting other
programs needs the desktop app, and nothing more. Pipit starts only what you installed
yourself. It bundles none of these programs and downloads none, and removing an entry never
touches their files. See [desktop/README.md](desktop/README.md#the-launch-bridge) for how it
works and [docs/legal.md](docs/legal.md) for the line it stays inside.

## Layout

```
crates/   Rust workspace — the emulator
  arm/    pipit-arm   the ARM interpreter the GBA and DS cores share (ARMv4T and ARMv5TE)
  gba/    pipit-gba   the GBA core: memory/ video/ audio/ cartridge/ bios/ …
  gbc/    pipit-gbc   the Game Boy / Game Boy Color core
  nds/    pipit-nds   the Nintendo DS core: both CPUs, the 2D and 3D engines, sound, touch, clock, saves, wireless
  wasm/   pipit-wasm  WebAssembly bindings for the web app
  cli/    pipit-cli   headless runner: tests, screenshots, benchmarks
web/      The app (Vite + TypeScript PWA): ui/ features/ platform/
desktop/  Tauri desktop shell around the web app (installers for Windows/macOS/Linux)
tests/    Test ROM suites and expected results
docs/     Architecture, GBA reference notes, compatibility list
scripts/  Developer helper scripts
build/    All build outputs (gitignored)
```

Each piece has one home: emulation logic only ever lives in `crates/gba`, anything a
user sees lives in `web/`, and nothing is written outside `build/` when building.

## Getting started

Requirements: [Rust](https://rustup.rs) (stable) and [Node.js](https://nodejs.org) 20+.

```bash
# Emulator core + test runner
cargo build --release
cargo test --workspace

# Fetch open-source test ROMs (needed for the test suite)
sh scripts/fetch-test-roms.sh

# Run a ROM headless for 600 frames and save a screenshot
cargo run --release -p pipit-cli -- run game.gba --frames 600 --screenshot build/shot.png

# Web app (dev server with hot reload)
cd web && npm install && npm run dev

# Desktop app (installers land in build/target/release/bundle)
cd desktop && npm install && npm run build
```

## Status

Playable. The core passes the open CPU, memory, BIOS, video and save test suites and
runs commercial games (Pokémon Emerald is the reference title) at well over full speed.
The web app loads ROMs from the device, plays with keyboard, touch or gamepad, keeps
saves in the browser and installs as an offline app. See
[docs/roadmap.md](docs/roadmap.md) for what is next.

End-to-end check of the web app in a headless browser:

```bash
cd web && npm run build && npx vite preview &
node scripts/smoke-web.mjs tests/roms/gba-tests/ppu/hello.gba
```

## License

[MIT](LICENSE). Test ROM suites under `tests/roms` keep their own licenses.
