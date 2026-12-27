# Building Pipit

## What Pipit is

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
  the bytes are encrypted all the way, passing through a relay only when a direct
  connection is not possible.
  MIT licensed.

## Getting started

Requirements: [Rust](https://rustup.rs) through rustup, which picks the version pinned in `rust-toolchain.toml`, and [Node.js](https://nodejs.org) 20+.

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

## Layout

```
crates/   Rust workspace — the emulator
  arm/    pipit-arm   the ARM interpreter the GBA and DS cores share (ARMv4T and ARMv5TE)
  gba/    pipit-gba   the GBA core: memory/ video/ audio/ cartridge/ bios/ …
  gbc/    pipit-gbc   the Game Boy / Game Boy Color core
  nds/    pipit-nds   the Nintendo DS core: both CPUs, the 2D and 3D engines, sound, touch, clock, saves, wireless
  mips/   pipit-mips  the MIPS R3000A interpreter, the PlayStation's processor
  ps1/    pipit-ps1   the PlayStation core, first stage: runs test programs only
  common/ pipit-common  what the cores share: the save state file format, recorded test results
  wasm/   pipit-wasm  WebAssembly bindings for the web app
  cli/    pipit-cli   headless runner: tests, screenshots, benchmarks
web/      The app (Vite + TypeScript PWA): ui/ features/ platform/
desktop/  Tauri desktop shell around the web app (installers for Windows/macOS/Linux)
tests/    Test ROM suites and expected results
docs/     Architecture, GBA reference notes, compatibility list
scripts/  Developer helper scripts
build/    All build outputs (gitignored)
```

Each piece has one home: emulation logic only ever lives in the core crates, anything a
user sees lives in `web/`, and nothing is written outside `build/` when building.

The PlayStation core has no pictures, sound, discs or games yet. To run one of its test programs, see [tests/README.md](../tests/README.md#playstation).

## Status

Playable. The core passes the open CPU, memory, BIOS, video and save test suites and
runs commercial games (Pokémon Emerald is the reference title) at well over full speed.
The web app loads ROMs from the device, plays with keyboard, touch or gamepad, keeps
saves in the browser and installs as an offline app. See
[roadmap.md](roadmap.md) for what is next.

End-to-end check of the web app in a headless browser:

```bash
cd web && npm run build && npx vite preview &
node scripts/smoke-web.mjs tests/roms/gba-tests/ppu/hello.gba
```
