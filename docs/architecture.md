# Architecture

Pipit is split into a pure emulation core and thin front-ends around it.

```
            ┌──────────────────────────┐
            │  web/ (PWA)   desktop/   │   UI, input, audio output, storage
            └────────────┬─────────────┘
                         │ frames, samples, key state, save data
            ┌────────────▼─────────────┐
            │  crates/wasm  crates/cli │   bindings / tooling
            └────────────┬─────────────┘
            ┌────────────▼─────────────┐
            │  crates/gba   crates/gbc │   the GBA; the Game Boy (Color);
            │  crates/nds   crates/ps1 │   the DS and PlayStation (in progress)
            └────────────┬─────────────┘
            ┌────────────▼─────────────┐
            │  crates/arm   crates/mips│   the ARM interpreter the GBA and DS share;
            └──────────────────────────┘   the PlayStation's MIPS R3000A
```

## The core (`crates/gba`)

`Gba` owns every hardware block and exposes a small API: load a cartridge, run one
frame, read the framebuffer and audio samples, set the key state, get or set save
data, serialize to a save state.

| Module | Hardware | Notes |
|--------|----------|-------|
| `cpu/` | ARM7TDMI | ARM + Thumb interpreters, 3-stage pipeline, all 7 modes, exceptions |
| `memory/` | Bus & wait states | Region decode, 8/16/32-bit access, mirrors, open bus, prefetch buffer |
| `video/` | LCD (PPU) | Modes 0–5, 4 BGs, affine, 128 OBJs, windows, blending, mosaic; renders per scanline |
| `audio/` | Sound | 4 PSG channels + 2 Direct Sound FIFOs, mixer, resampler |
| `cartridge/` | Game Pak | ROM, SRAM / Flash 64K & 128K / EEPROM 4K & 64K, RTC, save-type detection |
| `bios/` | BIOS | High-level emulation of all SWI calls, replacement boot/IRQ stub; optional real BIOS |
| `dma.rs` | 4 DMA channels | Immediate, VBlank, HBlank, FIFO, video capture timing |
| `timers.rs` | 4 timers | Prescalers, cascade, IRQs, FIFO feeding |
| `irq.rs` | Interrupt controller | IE / IF / IME, halt, IRQ delay |
| `keypad.rs` | Keys | KEYINPUT / KEYCNT with IRQ conditions |
| `sio.rs` | Serial port | Multi-play (link cable) mode and 32-bit normal mode (the Wireless Adapter's), with timing and IRQ; UART, JOY bus and general purpose are register stubs |
| `rfu.rs` | Wireless Adapter | One adapter as its console sees it: the "NINTENDO" login, command and acknowledgement words, the clock hand-over for waits |
| `link.rs` | Link | Up to four consoles run in lockstep in one process, joined by a cable (multi-play words) or by adapters |
| `wireless.rs` | Radio | What goes between adapters: who hosts, who joins which slot, the rounds that carry data frames, disconnects |
| `scheduler.rs` | — | Event queue driving everything above on a shared cycle counter |

### Timing model

The CPU is the only component that "runs". Everything else registers events on the
scheduler (end of HBlank, timer overflow, DMA start, FIFO drain …) at absolute cycle
times. After every instruction the CPU checks whether the next event is due. This keeps
the hot loop small, which matters for WebAssembly on phones.

Memory accesses return their cost (N/S cycles, wait states, prefetch hits) so the
CPU's cycle count is accurate without ticking components each cycle.

### Compatibility targets

1. Open test suites: jsmolka `gba-tests`, FuzzARM, armwrestler, and later AGS-style
   timing tests.
2. Retail games, with Pokémon Ruby/Sapphire/Emerald/FireRed/LeafGreen as the first
   milestone (Flash 128K, RTC, DMA-driven audio engine, EEPROM for other titles).
3. Decomp-built and hacked ROMs. These are tested against mGBA by their authors, so
   where documentation is ambiguous Pipit follows mGBA's behaviour.

## The Game Boy core (`crates/gbc`)

`Gbc` has the same shape of API as `Gba` and the same rules: no I/O, serde save
states (through `crates/common`, which holds the state file format the
cores share), deterministic. The machine is stepped per CPU M-cycle: every memory
access ticks the bus once, and the tick advances the timer, the picture, the sound
and the serial port, so instruction timing falls out of the access pattern.

| Module | Hardware | Notes |
|--------|----------|-------|
| `cpu.rs` | SM83 | Every instruction, interrupts with the EI delay and the HALT bug, STOP for the speed switch |
| `memory.rs` | Bus | Memory map, WRAM banks, I/O dispatch, OAM DMA, general and HBlank DMA, double speed |
| `cartridge.rs` | Game Pak | MBC1/2/3/5 (MBC30 sizes included), battery RAM, the MBC3 clock with the usual save trailer |
| `video.rs` | PPU | Modes and STAT dot by dot, lines drawn at the start of their mode 3; colour palettes, attributes, both VRAM banks |
| `audio.rs` | APU | Two pulse channels, wave, noise, the frame sequencer, stereo at 32768 Hz |
| `timer.rs`, `joypad.rs`, `serial.rs` | — | DIV/TIMA with the edge quirks; the joypad; a serial port that keeps what test ROMs print |
| `link.rs` | Link cable | Two consoles in lockstep, the one behind in time always stepping next, so either may clock a transfer |

A colour game runs on a Game Boy Color; a classic game runs on a classic Game Boy
with its four shades. No boot ROM is used. Tests: Blargg's `cpu_instrs`,
`instr_timing` and `mem_timing`, both acid2 pictures, and the mooneye acceptance
tests, of which the ones about where within an instruction an access lands are
listed as known failures.

## The DS core (`crates/nds`)

Two CPUs share one machine. `memory/mod.rs` holds everything both see (main RAM,
the shared WRAM and its split, the TCMs, VRAM, the card, IPC, one interrupt
controller, timer set and DMA controller per CPU); `memory/arm9.rs` and
`memory/arm7.rs` are the two memory maps, each a `pipit_arm::Bus` over that
state. The ARM9 is an `Arch::V5TE` core, the ARM7 an `Arch::V4T` one, both from
`crates/arm`.

| Module | Hardware | Notes |
|--------|----------|-------|
| `memory/` | Buses | The shared state, the two maps, the I/O registers as each CPU sees them, the DMA runner |
| `video/` | LCD, the two 2D engines | Scanline timing and the engines' registers (`mod.rs`), the VRAM banks and their page tables (`vram.rs`), backgrounds (`bg.rs`), objects (`obj.rs`), composition through windows and colour effects, display modes, capture and master brightness (`render.rs`); pixels are kept at 18 bits until the screen |
| `cart.rs` | DS card | The header (what direct boot loads), ROMCTRL and the data port: plain `B7` reads and the chip id |
| `ipc.rs` | IPC | IPCSYNC and the two 16-word FIFOs with their interrupts |
| `sound.rs` | Sound | Sixteen channels (PCM8/16, ADPCM, square, noise) read through the ARM7's view of memory, the mixer, the two captures; one stereo sample per 1024 bus cycles |
| `spi.rs`, `firmware.rs` | SPI bus | The power management chip, the firmware flash (a default image when the user has none) and the touch screen controller; transfers complete at once, the hold bit keeps a chip selected across bytes |
| `rtc.rs` | Real-time clock | The bit-banged S-35180 protocol, status and alarm registers, a once-a-second event for its interrupt; time runs on emulated cycles from a Unix time the front-end sets |
| `backup.rs`, `savedb.rs` | Card saves | The save chip behind AUXSPI: EEPROM (4 Kbit to 1 Mbit), FRAM or Flash, named by the games table or the player, otherwise told apart by the first write's address bytes or a save file's size; infrared cards' pass-through |
| `gpu3d/` | 3D engine | `geometry.rs`: the command set, matrices, lighting, clipping, polygon assembly; `render.rs`: the scanline rasterizer with depth, texturing (`texture.rs`), shading modes, blending, shadows, edge marking and fog; the frame goes to engine A's BG0 at the swap |
| `wifi.rs` | Wireless | The hardware at 04800000h as games drive it: the registers, the 8 KB buffer RAM, the microsecond counter and its beacon interrupts, the transmit locations and the receive ring, and the multiplayer exchange it runs by itself (command, replies, acknowledgement); frames go out through `take_outbox` and come in through `receive`, with no radio in between |
| `link.rs` | Link | Up to sixteen consoles within range of each other, in lockstep in 15 µs steps: a frame sent during a step reaches the others at its end; the same state and rollback API as the GBA link |
| `slot2.rs` | GBA slot | A GBA cartridge through the GBA core's `Cartridge` (its ROM at 08000000h, its Flash or SRAM behind 0A000000h), the Rumble Pak (the address with bit 1 low; toggles of a write move the actuator), or nothing; EXMEMCNT bit 7 gives the slot to one CPU, the other reads zeros |
| `math.rs` | Divider, square root | The ARM9's 280h–2BFh block; results are immediate |
| `dma.rs`, `timers.rs`, `irq.rs` | Per CPU | The ARM9's eight DMA timings and 21-bit counts, the ARM7's four and 16-bit; 32-bit IE/IF |
| `bios/` | BIOS | Replacement images with only the exception vectors and interrupt dispatchers; every SWI in `bios/swi.rs`; optional real BIOS images |
| `scheduler.rs` | — | The shared clock, in ARM9 cycles (two per bus cycle) |

The web app shows both screens stacked in one 256 × 384 picture; a pointer on the
bottom half is the pen (`Emulator::set_touch`), and the key bits add X and Y above
the Advance's ten.

### Timing model

Each CPU has its own clock in ARM9 cycles (the ARM7 adds two per bus cycle). They
run alternately in slices of 64 cycles or up to the next event, whichever is
sooner; a halted CPU jumps to the end of the slice. Between slices the scheduler
advances and runs the events that came due (scanlines, timers, card words), so
nothing one CPU does is seen by the other more than a slice late. The ARM9's
caches are not modelled: accesses outside the TCMs cost one bus cycle per
16-bit transfer, plus one for a non-sequential one to main memory.

## The PlayStation core (`crates/mips`, `crates/ps1`)

The core runs console programs (`PS-X EXE` files) that print text, draw, in 3D too, read a controller and use memory cards. There are no sound, discs or video decoder, and Pipit's own BIOS has no disc services, so games do not run. Its front-ends are the web app (the PS1 tab, which the desktop app wraps) and `pipit exe`.

`crates/mips` is the processor alone, kept apart so that a PlayStation 2 core can use it later: clock speed, revision and the presence of the 3D unit (the geometry coprocessor, coprocessor 2) are options (`Config`). Memory, its costs and the interrupt line reach it through the `Bus` trait. The 3D unit is part of the processor, not behind the bus.

| Module | What it holds |
|--------|---------------|
| `mips/src/lib.rs` | `Cpu`, the whole processor state in a flat layout with no pointers; the `Bus` and `Backend` traits |
| `mips/src/interpreter.rs` | The instructions, with branch and load delays and the time multiplication and division take |
| `mips/src/cop0.rs` | Exceptions and interrupts |
| `mips/src/icache.rs` | The instruction cache |
| `mips/src/gte.rs` | The 3D unit: its registers and their odd read and write forms, its 22 commands, the limits, overflow flags and division, and how long each command takes |
| `mips/src/gte/delays.rs` | When a write to the 3D unit takes effect, and what waits for a running command |
| `ps1/src/memory.rs` | The memory map (RAM, scratchpad, ROM area, device registers) and what each access costs |
| `ps1/src/irq.rs` | The interrupt controller |
| `ps1/src/dma.rs` | The memory transfer channels, run in slices with the processor stopped. `Dma<N>` takes the channel count (7 here) and reaches devices through the `Host` trait |
| `ps1/src/timers.rs` | The counters. `Timers<N>` takes their count (3 here) and gets its clocks and gates through the `Clocks` trait |
| `ps1/src/video.rs` | The screen clock: lines, fields and blanking at about 60 or 50 frames a second, display settings, the vertical blank interrupt |
| `ps1/src/events.rs` | The order in which things happen beside the processor, and which device is wired to which channel and counter |
| `ps1/src/gpu/` | The graphics chip: its ports (`mod.rs`), the drawing command list (`command.rs`), video memory (`vram.rs`), the software renderer (`software.rs`) and drawing times (`cost.rs`) |
| `ps1/src/sio.rs` | The controller port and the digital pad |
| `ps1/src/card.rs` | Memory cards: their content, formatting and answers |
| `ps1/src/requests.rs` | The log of requests Pipit's BIOS does not know |
| `ps1/src/bios/` | Pipit's own BIOS: its program, the slow parts in Rust, and how it is built ([ps1-bios/building.md](ps1-bios/building.md)) |
| `ps1/src/screen.rs` | The shown picture, made from the displayed part of video memory |
| `ps1/src/exe.rs` | Loads a `PS-X EXE` program file |
| `ps1/src/report.rs` | Reads pass and fail out of what a test program prints |
| `ps1/src/compare.rs` | Runs two consoles side by side and reports the first difference |
| `ps1/src/speed.rs` | A renderer that can count its work or leave the drawing out, for the speed measurement; real play goes through it too |
| `ps1/src/placeholders.rs` | Stand-ins for hardware not built yet |
| `ps1/src/standin.rs` | Test scaffolding that answers the few BIOS calls the test programs make; not the start of a BIOS |

`Ps1` owns the machine (`Cpu` and `Bus`), a backend and a renderer, and offers a small API: load a program, step, run or run one frame, take the picture and its frame rate, take the printed text, set the held buttons, hand out and load the memory card, save and load a state. It starts a program on the test scaffolding (`new`), on Pipit's own BIOS (`with_bios`) or on a BIOS file of the player's (`with_own_bios`). A state is refused by a console that holds another program or BIOS. It holds the machine, with video memory, the memory cards and any transfer, drawing or exchange in progress, but not the backend, the renderer or the shown picture.

**The BIOS.** `ps1/src/bios/` is a program for the console's own processor with Rust behind it for the slow parts. It is put together by Pipit's own assembler each time a console is made, so it needs no other compiler and no CI step, and no image is kept in the project. It has start-up, the request tables, ordinary services, interrupts, events, threads, timers, controllers and memory cards, and no disc services. A request it does not know goes to the log (`requests.rs`): each one once, with how often it came and its first four arguments, and a line for the game's number, which is `none` until a disc can be read. The web app shows it under **Unknown BIOS requests…**, and `pipit exe` prints it at the end. How it was made is in [legal.md](legal.md#how-the-bios-was-made), and how to work on it in [ps1-bios/building.md](ps1-bios/building.md).

**Controllers and memory cards.** A new console has a digital pad and an empty, formatted card in the first slot and nothing in the second. A program reaches both through the port's registers and interrupt 7. The card's bytes are handed out and loaded like any other save, and a save state holds them, also in the middle of a transfer.

**A player's own BIOS.** `with_own_bios` takes a 512 KB image in place of Pipit's. It is an option and never needed. A save state holds all of RAM, so one made on such an image can hold parts of it.

**Time.** The processor's cycle count is the only clock. Each device says when something next happens in it, the processor runs up to the first of these, and what is due is handled at its own time.

**The 3D unit.** It is switched on by `Config::gte`; without it every instruction for it is refused. Its timing follows what nugget's tests measured on consoles:

- A value read from the unit reaches the processor's register one instruction later, like a load.
- A value written to it lands late: the instruction right behind the write never sees it.
- A command may still see the old value of an input written just before. How many instructions have to lie between depends on the command and the register (none, one or two).
- A command takes a fixed number of cycles. Reading the unit, storing from it and giving it another command wait until it is over; writing to it does not.
- An interrupt that is due in front of a command lets the command run once, with the return address pointing at it, so the handler has to skip it.

A command takes all its inputs when it is issued. On a console some are read later, so a write while the command runs can change its result there and not here. The unit's registers, its pending writes and the running command are part of the processor's state, so a save state taken in the middle of either continues identically. PlayStation states are now format version 4, and older ones are refused: version 3 was used for two forms, one with the 3D unit and one with the controller port and memory cards. The reasons are in [research/ps1-3d-design.md](research/ps1-3d-design.md).

**Drawing.** The graphics ports turn what a program writes into a list of plain `Command`s, and only that list reaches the renderer (the `Renderer` trait), so another renderer can replace the software one. Video memory belongs to the console. A command is drawn as soon as the chip takes it, and the chip then stays busy for an estimated time; further words wait in its queue, and a full queue makes the processor or the transfer wait.

**In the web app.** `crates/wasm` runs it in the same worker as the other consoles. Each frame carries its size and rate: the screen keeps a 4:3 shape whatever the size, and the pacer follows 60 or 50 frames a second. Programs start on Pipit's BIOS, or on the player's own file if they set one (`features/ps1-bios.ts`). The PlayStation has bindings and touch layouts of its own, and `features/pad.ts` turns the app's keys into the pad's bits. The memory card in the first slot is the program's save. Controls that would do nothing (link play, sound, sending to another device) are hidden.

**Measuring speed.** `web/bench.html` is a second page of the web build: it runs a fixed heavy 3D scene (`scripts/lib/ps1-scene.mjs`) in a worker of its own (`platform/bench-worker.ts`) and reports the time per frame (`features/speed.ts`). `pipit bench` runs the same scene natively. See [tests/README.md](../tests/README.md#measure-the-speed).

**The interpreter is the reference.** Running code sits behind the `Backend` trait, so a translator to WebAssembly can be added later. `compare` starts two consoles from the same state and steps them by instruction or by block, checking the processor and devices at every step and the memories every 1,024 steps and at the end. A backend's own data is not part of a save state. There is no translator yet.

The design and the reasons for each rule are in [research/ps1-core-design.md](research/ps1-core-design.md) and [research/ps1-video-design.md](research/ps1-video-design.md), the sources in [sources.md](sources.md), and how to run the tests in [tests/README.md](../tests/README.md#playstation).

## Front-ends

- `web/` runs the core inside a Web Worker. Emulation is locked to the display:
  the UI thread's `requestAnimationFrame` loop (`platform/pacer.ts`) asks the
  worker for one frame per refresh on 60 Hz screens (every second refresh on
  120 Hz; time-based on other rates), which avoids the periodic duplicated frame
  that wall-clock pacing of 59.73 Hz content on a 60 Hz screen produces. The
  0.46 % speed difference is absorbed by the `AudioWorklet`, which nudges its
  resampling rate by up to ±1 % to keep its buffer near 125 ms. Frames are posted
  as transferable buffers and recycled. ROMs and saves live in IndexedDB on the
  device unless the player sends a game or plays together. A game can keep several saves, one
  row each in the `saveFiles` store (`<romId>:<saveId>`); the entry's
  `activeSave` names the one the game loads and writes back to, and the
  worker's save data is written to the save that was picked when the game
  started. They are the game's own battery saves, not save states. The version
  4 upgrade copied every earlier save in as the game's first. See
  [web/README.md](../web/README.md#several-saves-per-game).
- Sending a game to another device (`platform/transfer.ts`) rides on the same
  peer-to-peer connection as playing together, under its own codes. The two
  devices agree a key of their own with an ECDH exchange bound to the code
  and derive three words from it that both show, so an introduction server
  sitting in the middle would be seen; every message after the hello is
  AES-GCM encrypted with a counter nonce, chunks are bound to their index and
  acknowledged in a window, and the whole item is checked against its SHA-256
  before the receiver's library takes it. The dialog (`ui/transfer-dialog.ts`)
  shows the code and its QR code, the words, and what the receiving library
  already holds.
- Playing together (`platform/netplay.ts`) does not send cable traffic over the
  network: both players' consoles run on both machines, joined by the core's
  in-process link, and only button states cross the wire. The host chooses
  whether that link is a cable or Wireless Adapters; the adapters are emulated
  in the core too (`rfu.rs`, `wireless.rs`), so the wire carries the same
  button states either way; DS consoles are within wireless range of each
  other (the DS crate's `wifi.rs` and `link.rs`), and the pen travels with
  the keys. Emulation is
  deterministic, so both machines compute the same two games and each shows its
  own console; keys are applied a few frames late to hide latency, and everyone
  compares state digests every second to catch drift. Keys that are late are
  guessed (each player is assumed to hold what they last sent) for up to eight
  frames rather than waited for; the worker keeps the state before any such
  frame, and a wrong guess rolls back to it and re-runs silently with the keys
  now known (`Link::save_state`/`load_state` capture every console and the
  cable). The host raises the delay as soon as the pings call for it and lowers
  it after a calm while. The host is the hub for up
  to four players: guests connect to it, it relays their keys to one another,
  pings everyone and picks the delay from the slowest path when the host starts
  the game. Joining sends the guest's save and ROM digest; the start sends every
  save, the delay and the cartridge clock. Connections are WebRTC data channels
  introduced by a PeerJS server (the host's code is its id), the public one or
  your own (see hosting-online-play.md); `?link=local` joins tabs of one browser
  instead, which is what the smoke test uses.
- `desktop/` wraps the same web app with Tauri (installers via `npm run build`). It also holds an optional native bridge that lets the web app start a program the user picked; the browser and phone builds never use it (see `desktop/README.md` and
  [the Other tab](#the-other-tab-and-the-desktop-launch-bridge) below).

## Game names, versions and lights

The library reads each game's name and number from its header, and every web build is stamped with a version. The rules that turn players' answers into a light are in `web/src/features/gamelist/`, with no screen or network, so Node can run them as well as the app. "Does this game work?" (`ui/report-dialog.ts`) builds an entry and hands it to the sender (`features/sender.ts`). Nothing goes out until the player presses its button. See [game-list.md](game-list.md).

**From entry to list.**

```
ui/report-dialog.ts → features/sender.ts → a GitHub issue (the player submits it)
    → .github/workflows/deploy.yml → scripts/site-list.mjs
        → gamelist/issue.ts (issue → report, or a reason to leave it out)
        → gamelist/list.ts and rules.ts (reports → one list per console)
    → <site>/list/gbc.json, gba.json, nds.json
        → ui/game-lists/main.ts and gamelist/page.ts: the page at <site>/games/
```

The lists are static files beside the app, rebuilt from all issues at every publish ([how](deploying.md#the-game-lists)). Their fields are in [game-list.md](game-list.md#files-and-fields). The service worker neither precaches them nor answers their address with the app (`LIST_PATH` in `gamelist/address.ts`).

**Repairs.** The job also reads `repairs.txt` from the repository (`gamelist/repairs.ts`), and `summarise` then counts only the answers from a Pipit that has the repair. The list page uses the same function to mark the older ones. What players see and how a repair is recorded are in [game-list.md](game-list.md#please-test-again).

**If a database replaces GitHub entries**, these change:

- the sender: another `Sender` in `features/sender.ts`;
- the reading: `gamelist/issue.ts` and `scripts/lib/github.mjs` give way to something that makes the same reports (`account`, `at`, `seq`, `entry`) from the database;
- the job: when and where `deploy.yml` publishes, and how an entry is removed (today a GitHub label);
- the link filter is called from `issue.ts`, so the new reader must call `hasLink` itself.

`entry.ts`, `rules.ts`, `list.ts` and the files' fields can stay, so pages that read the lists need no change while the address and fields are kept.

### Lights in the library

The app downloads the lists and matches them on the device, so no request names a game. What a player sees is in [game-list.md](game-list.md#lights-in-the-library), the reasons in [research/game-lights-in-app.md](research/game-lights-in-app.md).

| Part | What it does |
|------|--------------|
| `features/gamelist/keep.ts` | `ListKeeper`: reads the kept copies, downloads the three lists, keeps the good ones. It is given `fetch`, the storage and the clock, and nothing about the library |
| `features/gamelist/lookup.ts` | `lightOf`: the listed game that is this very file, or nothing |
| `platform/game-lists.ts` | `followLists`: connects the keeper to the network, the storage and the window |
| `ui/library.ts` | starts it, and `paintLight` puts the light on a card |

- **Where from.** A browser reads `list/` on the site it is served from. The desktop app's bundled copy has no lists, so it reads `PUBLISHED_SITE` (`gamelist/address.ts`); this relies on GitHub Pages letting other origins read its files.
- **When.** At each start, and when the app is looked at again more than an hour after the last attempt. Always all three files, an empty library included, with no query string, cookies or referrer. Startup and the library do not wait for them.
- **The kept copy** is the file's text in the `settings` store of IndexedDB, under `list:<console>`. It never expires. It is painted first, then replaced by what is downloaded. A failed, missing or unreadable download leaves it; a valid empty list replaces it. The service worker stores no list, as the list page must never be shown an old one.
- **Matching.** `groupKey` of the console, the header's name and number, and the fingerprint taken from the entry's `id`. There is no looser match, or a ROM hack could take the original's light.
- **Showing.** The lists go through `readList`, as on the list page. The card takes only the light from them; its name and colour come from `LIGHTS`. When lists arrive, the lights are repainted in place, so an open save list and the focus stay.
- **Errors** are silent: with no list, there are no lights.

`npm test` covers the keeper and the lookup, and `scripts/game-lights-web.mjs` checks the cards in a browser ([how to run it](../web/README.md#the-game-lists)).

### The list page

`<site>/games/` shows the lists to anyone, without an account; what a visitor sees is in [game-list.md](game-list.md#the-list-page), the reasons in [research/game-list-pages.md](research/game-list-pages.md). It is a second page of the Vite build (`web/games/index.html`), apart from the app: it starts no emulator, registers no service worker, opens no database and imports nothing from `platform/`. Its styles share only the colours in `ui/tokens.css` with the app.

- **Which list.** The address ends in `#gbc`, `#gba` or `#nds`; none, or an unknown one, shows `gba`.
- **Reading it.** `ui/game-lists/main.ts` fetches `list/<console>.json` with `cache: "no-cache"`, so the browser asks the server instead of showing a copy it holds. `readList` in `features/gamelist/page.ts` checks the file field by field, as whatever answers there may not be a list. A broken game is left out and counted, a broken answer is left out, and unknown fields are dropped.
- **Plain text.** Names, numbers, fingerprints, versions and players' lines are what strangers sent. They go in with `textContent` only, never as HTML, an attribute or a link. A light's name and colour come from `LIGHTS`, never from the file.
- **Offline.** Once the app has been visited, the service worker holds the page like the rest of the app, but no list, so the page says that the list cannot be loaded. Two rules in `web/vite.config.ts` make that work: `pagePath(base)` keeps the page's address from being answered with the app, and a small route redirects `games` without its last slash to `games/`.
- **Reaching it.** **Which games work?** in the library header (`ui/library.ts`) opens the list of the tab's console, or `gba` from the PS1 and Other tabs. The desktop app has no such link: its bundled copy has no lists.

`npm test` covers `page.ts`, and `scripts/game-lists-web.mjs` checks the page in a browser; how to run it and to preview the page on made-up answers is in [web/README.md](../web/README.md#the-game-lists).

### Adding a console to the lists

The page, the job and the library link take their consoles from `CONSOLES`, so little of the work is on the page. The PlayStation is left out today (`ListedSystem` excludes `ps1`) because a program's header holds no name or number to tell it apart. **Decide first how a PlayStation program is named.** Then:

1. Give it a name and number in `headerIdentity` (`web/src/features/gamelist/identity.ts`).
2. Let the entry take it: `ListedSystem` and `CONSOLES` in `gamelist/entry.ts`.
3. Add its words to `CONSOLE_WORDS` in `gamelist/form.ts`, which the compiler asks for, and the same words to the console choices in `.github/ISSUE_TEMPLATE/game-report.yml`. That one row gives the list page its tab.
4. Put **Does this game work?** back on its cards: `ui/library.ts` removes the button from PlayStation programs.
5. Add a made-up entry to `web/tests/fixtures/issues.json`, because the browser check expects a game in every list, and update the tests that name the three consoles.
6. Update the places that name the consoles in words: [game-list.md](game-list.md) and [the legal notes](legal.md#your-games-and-files).

The publishing job then writes `list/<console>.json` with no change of its own.

## Problem reports: what Pipit could not answer

After **No** or **Crashed**, a player may add a report on the run to their answer. It has two parts: the requests the game made that Pipit could not answer, and how the run stopped. What each line means is in [reading-a-report.md](reading-a-report.md), the reasons in [research/game-problem-report.md](research/game-problem-report.md).

### The record

`crates/common/src/unanswered.rs` holds `Unanswered`: up to 32 different requests (kind, processor, number, count) and a count of those that did not fit. It knows nothing about any console.

- Each core notes a request only on a path that already did nothing with it, and only for a listed set of requests. Harmless ones and ordinary unused registers are left out, so a normal program records none.
- **No piece of the game goes in.** No instruction, address, memory or save data; an unknown instruction is noted with number 0.
- It is not machine state. It is a `#[serde(skip)]` field on each console's bus, so it is in no save state or state hash, and a loaded state keeps the running game's list. A new game starts with an empty one. Frames run again after a rollback do not raise counts.
- It lives in one block of memory that never moves. `crates/wasm` gives its place (`unanswered_ptr`, `unanswered_len`), and the worker reads it straight from WebAssembly memory, which still works after the core has crashed. `pipit run` prints a list that is not empty.

### When the game stops

- **A crash.** `platform/worker.ts` catches it in play, fast-forward, rollback and loading. A panic hook in `crates/wasm` hands over the place only, never the message, and `features/gamelist/run.ts` keeps it only when it is a file under `crates/`. The worker reads the record, posts it once and does nothing more.
- **A freeze.** `platform/watchdog.ts` calls it after five seconds without a frame that was asked for. A paused game, a hidden page and waiting for a partner do not count. A game that never finishes loading is not noticed.
- **After either,** `platform/emulator-client.ts` replaces the worker and the app returns to the library. Nothing is asked of the lost emulator, so the save stays as the page last received it; a save made in the last second before a crash can be lost.

The page stores two rows per game in the `settings` store, `run:<id>` (the last run) and `stopped-run:<id>` (the last crash or freeze). Both go when the game is removed. `features/gamelist/report.ts` turns one of them into text of at most 1,500 characters, and the [sender](game-list.md#the-sender) shortens it further if the GitHub address needs it.

### Adding a console's requests

A new console, such as the PlayStation, reuses the record, the text and the window:

1. Give its new kinds codes from 32 up in `crates/common/src/unanswered.rs`. Codes in sent reports never change.
2. Keep an `Unanswered` in the console as `#[serde(skip)]`, carry it over when a state is loaded, and set it quiet while frames run again.
3. Call `note` only where a request would otherwise be dropped. Run every test program you have and explain each request it lists, or leave that request out.
4. Name the kinds (and processors, if several) in `KINDS` and `UNITS` of `web/src/features/gamelist/report.ts`, and in `describe_unanswered` in `crates/cli/src/machine.rs`. `npm test` fails when a kind has no name in `report.ts`.
5. Pass the pointer and length through `crates/wasm`.
6. Add the console to the entry, which refuses consoles it does not know ([adding a console to the lists](#adding-a-console-to-the-lists)).
7. Add homemade programs to `scripts/make-report-roms.mjs`.

## The Other tab and the desktop launch bridge

The **Other** tab on the startup page lists programs that are not consoles. It
is the one part of Pipit that starts something outside the page, so it is split
in two halves with a narrow line between them.

- **The shell** (`desktop/src-tauri/src/`). `bridge.rs` keeps the folders the
  user picked and the programs checked inside them under random ids, saved as
  `registry.json` in the app's data folder; `runs.rs` starts, watches and stops
  programs; `games.rs` recognises a specific game in a folder; `host.rs` takes
  a game's window into Pipit's window and keeps it on a box of the page, and
  `game_audio.rs` sets the game's own volume (both Windows only). The page never
  sends a path: `launch` takes an id, and the shell re-checks the file before
  every start. Arguments go to the program one by one, never through a shell.
- **The page** (`web/`). `platform/desktop.ts` wraps the commands and answers
  "not available" outside the desktop app (`isDesktop()` looks for Tauri's
  marker on `window`). `ui/library.ts` builds the panel, `ui/program-list.ts`
  the cards, `ui/program-dialog.ts` the add and edit dialog, and
  `features/programs.ts` follows the started and exited events. Infinite
  Fusion 2 is the one program shown in Pipit's own game screen:
  `ui/hosted-game.ts` is that screen and `features/hosted.ts` holds its pure
  rules (the 4:3 box, the key mapping, the phase reducer).

**The hosted game screen.** For a hosted run the page and the shell split the
work like this. The page leaves a clear hole where the game box is, and
reports the box (CSS pixels and pixel ratio) with `host_place`. The shell,
which owns the game's process and window, makes the game's window a child of
Pipit's window on that box, so the game draws itself: no frame is copied and
the sound is the game's own. The web view is made transparent while a game is
hosted, and it is drawn over the game, so the hole is what lets the game show
through and Pipit's dialogs still draw above it. The page's keys, pad and touch
reach the game as `host_key` calls, and its volume as `host_volume`. Capturing
a hidden window into a canvas was weighed and kept as a fallback only; the
reasons are in the vault note *Pokémon Infinite Fusion 2 hosted in the game
screen: design*. The commands and limits are in
[desktop/README.md](../desktop/README.md#playing-infinite-fusion-2-inside-pipit).
Other builds compile the host commands as stubs that answer `not_available`,
and the browser build never reaches this screen.

**The entry model.** What the user sees (name, arguments, kind) is a saved
entry, `ProgramEntry` in `web/src/types.ts`: `id`, `name`, `kind`, `folderId`
and `executableId` (the shell's ids), `folderPath` (a label, never sent to the
shell), `fileName`, `args` (as typed, split at launch) and `addedAt`. Entries
live in the `programs` store of the same IndexedDB database as the ROM
library (`platform/storage.ts`: `listPrograms`, `putProgram`,
`deleteProgram`), so they belong to one origin and never leave the device. The
shell's `registry.json` is a separate allowlist; removing an entry only edits
it and never touches the program's files.

**What a kind is.** A text tag on the entry, `"generic"` or
`"infinite-fusion-2"` today (`PROGRAM_KINDS`). `programKind()` reads any value
the build does not know as `"generic"`, so nothing needs migrating. The kind
changes how the entry is added, how its folder is picked again and how the
edit dialog looks. Everything else (cards, storage, run state) is the same for
every kind.

### Adding a program kind

1. Add the name to `ProgramKind` and `PROGRAM_KINDS` in `web/src/types.ts`,
   with a default name beside `INFINITE_FUSION_NAME`.
2. Write the detection in the shell, beside `detect_infinite_fusion` in
   `desktop/src-tauri/src/games.rs`. It returns the program's folder and file
   name, or an error whose message is the sentence the user will read.
3. Add a command like `pick_infinite_fusion` in `bridge.rs`. It reuses
   `register_game`, so the game's folder and program go through the normal
   allowlist and every launch rule.
4. Register the command in `main.rs`, in the `COMMANDS` list in
   `desktop/src-tauri/build.rs` and in `capabilities/main.json`.
5. Add a wrapper and any new error codes in `web/src/platform/desktop.ts`, and
   their messages in `explain()` in `ui/program-dialog.ts`.
6. Add the add button and its handler in `ui/library.ts` (`otherPanel()`), and
   a branch for picking the folder again in `ui/program-list.ts`.

Add tests for the detection on fixture folders built at test time, as
`games.rs` does; no game file belongs in the repository. Pipit never bundles,
downloads or copies a program: it only reads enough to recognise it, then
starts what the user installed (see [legal.md](legal.md)).
