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
  ps1/    pipit-ps1   the PlayStation core, still early: small programs that draw, no discs or sound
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

## PlayStation: add a program and watch it draw

Pipit can run a small PlayStation program in the web app, with a controller and a memory card. Pipit is not connected to, affiliated with or endorsed by Sony. It comes with no programs or games. Programs start on Pipit's own BIOS, so no BIOS file is needed.

### Try the controller and the memory card

Pipit has a small program of its own for this. It shows a white square, lights up each button you hold, and saves the square's place on the memory card.

1. Make the program. From the project folder, run `node scripts/make-ps1-programs.mjs`. It writes `build/ps1-programs/pipit-controller-card.exe`.
2. Start the app: `cd web`, then `npm install` and `npm run dev` (the [web app page](../web/README.md#running) lists what this needs). Open the address it prints, usually `http://localhost:5173`.
3. Choose the **PS1** tab, press **Add a program (.exe)** and pick the file. No BIOS file is asked for.
4. Click **pipit-controller-card** in the list. The first time, it says **NO SAVE ON THE CARD YET**.
5. Move the square:
   - **Keyboard:** the arrow keys.
   - **Controller:** the D-pad or the left stick. Press any button once first, to wake it.
   - **Touch:** the D-pad on the screen. On a computer, tick **⋯ > Always show touch controls** to see it.
6. Save with **Cross**: the X key, the bottom button of a controller, or the cross on the screen. The text changes to **SAVED ON THE CARD** and an orange mark stays where the square was.
7. Move the square away. Press the back arrow to return to the library, then reload the page.
8. Choose **PS1** and start the program again. It says **A SAVE WAS FOUND ON THE CARD**, and the square is back on the mark.

The keys for the other buttons are: Circle Z, Square Q, Triangle W, L1 A, R1 S, L2 E, R2 D, Start Enter, Select Backspace. You can change them under **⋯ > Change key bindings**.

**On a phone,** use a published copy of Pipit that has this version. Put the `.exe` file on the phone, then follow steps 3 to 8.

### Try a demo made by someone else

A free demo to try is `RenderPolygon16BPP.exe`, from Peter Lemon's public `PSX` repository on GitHub, in the folder `GPU/16BPP/RenderPolygon`. No licence was seen there, so Pipit does not include it: you get the one file yourself. **Nobody on this project has run it in Pipit yet.** It was picked because it asks the least of the emulator: it draws shapes and needs no controller, sound, disc or BIOS.

1. Get `RenderPolygon16BPP.exe` from that folder.
2. Open Pipit in the browser (from a copy of the source: `cd web && npm install && npm run dev`, see [web/README.md](../web/README.md#running)).
3. Choose the **PS1** tab.
4. Press **Add a program (.exe)** and pick the file.
5. Click the program in the list. It should draw on the screen and go on until you leave.

### While a program runs

You can pause, fast-forward, use three save states (Shift+F1 to F3 saves, F1 to F3 loads), take a screenshot and go full screen. The PlayStation has its own keys, controller buttons and touch layout, so changing them leaves the other consoles' as they were. On a controller, fast-forward is pressing the left stick. The memory card is kept in the browser like any other save. The list under a program shows its cards, and each can be exported and imported as a file of 128 KB (`.mcr`).

**A BIOS file of your own** is an option and never needed. Under **BIOS** on the PS1 tab you can set one and remove it again. It has to be exactly 512 KB. It stays in the browser: Pipit never sends or exports it. A save state made with it can hold parts of it, and a state made with one BIOS does not load with another. It has been tried with made-up files only.

If something goes wrong:

- **The file is refused.** Only PlayStation program files are taken: they start with `PS-X EXE` and are about 2 MB at most. A Windows program or a disc image is not one.
- **"This program stopped: it needs something Pipit does not do yet".** The program asked for a part that is not built. The words in brackets name it.
- **A program goes wrong.** **⋯ > Unknown BIOS requests…** lists what it asked for that Pipit's BIOS does not know, how often, and with what values. It can be copied into a report.

What Pipit does not do yet: discs, sound, videos and 3D (the console's geometry processor), so games do not run. The controller is the digital one, without sticks, and there is one of them. A program that reads the interrupted program's values from its own error routine does not work on Pipit's BIOS. PlayStation programs have no link play, sending to another device or "Does this game work?" answer. How long drawing takes is an estimate of ours, not a measurement. What the tests show and do not show is in [tests/README.md](../tests/README.md#playstation).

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
