# PlayStation BIOS, controllers and memory cards: design and acceptance criteria

Dated 2026-12-28. Written by Solder for card F-354. "Built" means it is in the code, "decided" is for the items that follow. **The BIOS's writer does not read this page.** What they need is in [building.md](../ps1-bios/building.md).

## Answer

- **The BIOS is built by Pipit's own Rust code.** It is written as calls of a small assembler and put together when a console is made. No other compiler, no image in git, no new CI step, and the pinned Rust 1.99.0 stays.
- **Built and tried:** with an empty placeholder the console starts at its reset address, the ROM gets the program through the seam and enters it. The tests pass on this PC and the crate builds for the web.
- **The seam** is a `break` with a number of Pipit's own, which counts only in the ROM.
- **The facts leave 49 of 274 points at least partly `unknown`.** The user decided that the writer does the plainest harmless thing there and marks it as a choice.
- **The writer can be kept apart only by instruction.** The limits are below, and the user has accepted them.

## What the user decided

Asked on 2026-12-28, all recorded in [decisions.md](../provenance/decisions.md).

| Question | Answer | Where it is written down |
|----------|--------|--------------------------|
| Try the own-BIOS-file setting with a file of theirs? | No, they own none. It is built and tested with a made-up file, and no human check is added for it | here |
| What happens where a fact says `unknown`? | the plainest harmless thing, marked as Pipit's own choice | [rules.md](../ps1-bios/rules.md#where-a-fact-says-unknown), the writer's prompt, the record form |
| Is a separation by instruction enough? | Yes, with a new teammate as writer, and the legal page says so openly | rules.md |
| Where do the checker's copies come from? | the checker's run downloads them, no other run does | [checking.md](../ps1-bios/checking.md) |

## What the earlier cards really built

| Subject | State at `c3afbc3` |
|---------|--------------------|
| Processor | `crates/mips`: all instructions, delays, exceptions, instruction cache. Starts at `BFC00000h` with exceptions going to the ROM, so it is ready for a BIOS. Hardware breakpoints are not built |
| Bus | RAM, scratchpad, a 512 KB ROM area, interrupts, DMA, timers, video clock, graphics. The controller port `1F801040h` to `1F80105Fh`, disc, video decoder and sound read 0 and ignore writes (`placeholders.rs`) |
| BIOS calls | `standin.rs`, test scaffolding that answers about a dozen calls and stops a program at any other. The web app uses it too |
| Save states | magic `PIPS`, version 2. `Bus::restore` and `compare.rs` name every field, so a new one cannot be forgotten. The ROM is not saved |
| Test programs | `scripts/build-ps1-tests.sh` builds nugget's in a CI job on `ubuntu-24.04`, outside the project; the Rust jobs on Ubuntu and Windows download them and fail when one is missing. `sio` and `bios` are not among them |
| Web | a PS1 tab for `PS-X EXE` files, the picture at both rates, save states. Keys, touch, saves and the BIOS setting are hidden (`data-not="ps1"`), and `crates/wasm` drops the BIOS bytes for system 3 |
| Facts | 274: 135 calls, 63 events, 76 pad and card. None confirmed on a console |
| Rules, checking | `rules.md`, `checking.md`, the record form and the writer's prompt exist. No record, no `ps1-checks.md` |

## How the BIOS is built

| Way | Verdict |
|-----|---------|
| **An assembler in Rust, run when a console is made** | **chosen**: the same everywhere, nothing to install, nothing binary to keep in step |
| Rust compiled for the console | needs a nightly compiler and a rebuilt core library, so the pinned stable version would go |
| C or assembly with Ubuntu's MIPS compiler | needs WSL on this PC, a build job before every other CI job and before the web page is published, or an image in git that can fall behind its source |

Built: `crates/ps1/src/bios/` (`mod.rs`, `asm.rs`, `host.rs`, `parts.rs`, `program.rs`) and `Ps1::with_bios`. `exe.rs` now reads a program and loads it in two steps, because the BIOS asks for it later than the file is checked. `Ps1::new` behaves as before.

**Rule:** all the BIOS remembers is in the console's memory. A slow part in Rust keeps nothing, never waits and takes at most 4,096 cycles. This is what makes save states, also in the middle of a request, come out right.

**Rule:** a state belongs to one BIOS. The state's name holds a hash of the ROM, so a state from the scaffolding, an older BIOS or the player's own file is refused with a message. The ROM's bytes are never put into a state, which could be sent to someone else.

## Decisions for the console side

| Subject | Decision |
|---------|----------|
| Port | `crates/ps1/src/sio.rs`, registers from `PSF-3001` to `PSF-3011`; its next event joins `Due`. The serial port beside it (`1F801050h`) stays a placeholder |
| Controllers | a digital pad (`5A41h`) in the first socket, nothing in the second. Analog, rumble, multitap, mouse and guns are not in stage 4 |
| Keys | `set_player_keys` takes the 16 bits of `PSF-3104` in that order, 1 for pressed; the core turns them round |
| Cards | `crates/ps1/src/card.rs`, 131,072 plain bytes. The core can hold one in either slot; the app uses the first. A new card is formatted as `PSF-4102`, `4105` to `4108` say |
| Saves | one card for each program, like the other consoles' saves, through the existing `save_data`, `load_save_data` and changed flag |
| Save states | version 3, once, with the port, both cards and the pad |
| Unknown requests | service `host::UNKNOWN` as [building.md](../ps1-bios/building.md#the-seam) defines it. The log counts each table and number once, with the first arguments, at most 256 lines, and names the game's number or `none`. Not part of a state |
| Player's own BIOS | exactly 524,288 bytes, else refused with a message. It goes into the ROM area, the seam and the scaffolding are both off. With no disc drive yet, the program is put in place when the processor first runs code at or above `00010000h` in RAM, where programs begin (`PSF-1017`). Tested with an image made in the test; it never enters a state, a log or a report |
| Scaffolding | stays the default for `Ps1::new` until the web item, which makes the BIOS the default, reruns every recorded suite on it and deletes `standin.rs`. The writer must not be the one to remove it |

## nugget `bios` and `sio`, run and not read

**Rule:** nobody on this card opens a source, README or `RESULTS.md` in `tests/bios` or `tests/sio`. For this page only file names were listed, from an older checkout outside the project. The engineer of the console-side item sets up **both** groups, so that the BIOS's writer never touches the build script.

1. Add the folders to the script's list. It already works outside the project, refuses to go on if `openbios` was checked out, and copies only finished programs. `scripts/check-no-bios-source.sh` then checks the project.
2. Build. If a shared file is missing, the compiler names it: add that path and build again. The file is not opened. A path under `openbios/` is never added; the program is left out instead.
3. Run each and take the printed summary. A program that prints none is recorded as `finishes fail`.
4. `bios` programs run on `Ps1::with_bios`, `sio` programs on the scaffolding until the BIOS can print, then on the BIOS.

Chosen by name alone, all to be tried:

| Group | Programs | Left out |
|-------|----------|----------|
| `sio` | `card-commands`, `card-commands-slot2`, `card-write`, `memcard`, `memcard-slot2`, `memcard-pad`, `memcard-pad-slot2`, `reset`, `txen-latch`, `pad-config`, `pad-config-port2`, `ds2-buttons` (the last three are expected to fail: no such pad) | `sio1-*` (the other port); `memcard-eject`, `multitap*`, `rumble`, `tapcard` (they come with a set-up script for an emulator) |
| `bios` | `kernel-*`, `libc-conformance`, `tty-circ`, `ack-wait`, `bootstate`, `setmem`, `loadexe`, `rom-speed`, `pad-timeout`, `card-conformance*`, `memcard-bios*`, `memcard-files*`, `format-no-card` | `cd-*` (disc card); `shell-*`, `shello-*` (they test a start screen); `card-write-error`, `pad-empty-port` (set-up script) |

The sources inventory records that some of the `bios` tests check another project's behaviour and not a console's. So a failure is not a fault by itself: **the facts win**, and no code is written to please a test.

**Built on 2026-12-28:** all twelve `sio` programs and eighteen `bios` ones. `ack-wait`, `card-conformance*`, `kernel-files` and `memcard-files*` are left out by step 2.

## Keeping the writer apart

Checked on 2026-12-28 for what a run on this card is handed or can reach:

| What | Found |
|------|-------|
| This card's text, notes and results | nothing about another BIOS's insides |
| Vault note titles, decisions, recent activity | the same. One decision and one note name another BIOS project and how its author describes its making, not how it is built |
| Collective memory, topic `pipit` | tips about building and running test programs; nothing about a BIOS |
| Pipit's code | clean. `standin.rs` answers calls and is kept from the writer |
| This PC | older nugget checkouts in `D:\Packages\scratch` and in WSL's home folder. Whether any holds BIOS source was not looked at. They are not attached to the card |

What cannot be enforced, beyond the list in [rules.md](../ps1-bios/rules.md#what-cannot-be-technically-enforced):

- **One room for the whole card.** Writer, checker and the engineers share the room, its chat and its folder. The checker's run comes after the writer's, but a rewrite after `too similar here` brings the writer back.
- **A question's answer is text on the card.** Nothing stops a describer from explaining. They are told to answer with the fact number only.
- **The describer needs to write the fact into this room's work folder,** or the writer will not see it before it lands.
- **Web, search and shell are on** in every run. Whether the writer used them can be read in the run's log afterwards, not prevented.

Who may write: not Marginalia, Quill or Iris (facts and their review), and not Solder, nor anyone who worked on F-350 or F-353 while `D:\Brainstorm\sources` was attached. A new teammate is the safe choice.

The processor manual is chosen: the two IDT documents in [sources.md](../sources.md). Copies with the listed SHA-256 are in the room's folder `processor-manual/`, because the writer has no web and they cannot be published with Pipit.

## Acceptance criteria

For every item: tests are written with the change; the card's sweep runs `cargo fmt`, `clippy -D warnings`, all tests of every console, the web build and `check-no-bios-source.sh`. New sources go into `docs/sources.md` in the same change.

### Console side (`st_98b2b96a`)

1. Unit tests with their fact numbers: a pad read with and without buttons; an empty socket gives no `/ACK` and no interrupt; a wrong address or command ends the exchange; a card sector read, written, with a wrong checksum and out of range; the changed-card flag.
2. A card written in one console is handed out, loaded into a new one and read back.
3. A state saved in the middle of a pad read, a sector read and a sector write goes on with the same `state_hash()`.
4. `host::UNKNOWN` logs, counts and names the game or `none`.
5. A made-up 512 KB image runs in place of Pipit's, then starts a program; a wrong size is refused; a state holds none of its bytes. No file of a real BIOS is opened.
6. `pipit exe` can run on the BIOS, on an own file, and with a card file.
7. Both nugget groups are built in CI and their results recorded, each failure with a reason. The harness can run any recorded suite on the BIOS.

### BIOS writer, part 1 (`st_9ca3a0a1`)

1. `program.rs` holds no placeholder. A program starts as `PSF-1007` to `PSF-1010` and `PSF-1018` say.
2. Every service of the areas named in the item is answered, or goes to the log. None is silently wrong.
3. Each routine names its fact numbers, has a test that names them too, and a record. Every point a fact marks `unknown` is a plain choice, marked `Own choice:` in the code and listed in the record.
4. States saved inside a service, inside a handler and with two threads go on identically.
5. nugget `bios` results are recorded. `allow(dead_code)` is gone from `asm.rs` and `host.rs`.

### BIOS writer, part 2 (`st_262a61a1`)

1. A program reads the pad through the BIOS, at every vertical blank.
2. A file is created on a card, written and closed; after a restart with the same card it is found and read back.
3. No card, an unformatted card and a full card give the errors in the facts.
4. Records and tests as in part 1. What still fails is listed by name.

### Checker (`st_ccb01286`)

1. The search for unexplained values is done first, **by someone who is not the checker**. No item holds it yet.
2. This run downloads the four projects' source itself, to the folder `checking.md` names, and deletes it before it ends. It needs network access.
3. Each record names the checked files by `git hash-object`, since nothing has landed yet.

### Web app (`st_6c82f031`)

1. The BIOS is the default, `standin.rs` is gone, and every recorded suite is no worse than today. **Partly met:** the web app uses the BIOS and never the scaffolding. `standin.rs` and `Ps1::new` stay for the test programs, because 44 of nugget's 68 stop on the BIOS: they put in a routine of their own for exceptions, and what the original hands it is unknown (`PSF-2104`, `PSF-2302`), a question that is with the user.
2. Headless, muted Chrome: the homemade program moves with keyboard, touch and gamepad, saves, and finds its save after a reload.
3. A BIOS file can be set and removed. It stays on the device, and is in no export, transfer or report.
4. The log can be read and copied by the player.
5. Button icons are Pipit's own drawings, with no logo.

### Documents (`st_dcc395fc`) and review (`st_6485c92a`)

As the card says. The legal page also says that the writer was kept apart by instructions and not by a technical barrier. No human check for an own BIOS file. Also stale now: "there is no PlayStation code" in `docs/ps1-bios/README.md` and `checking.md`; `checking.md`'s table lacks the "Unexplained-values search" row of the record form.

## Not verified

- CI itself: nothing was pushed. The change adds no CI step, and the web build of the whole app was not run, only the core crate for WebAssembly.
- The timing of requests answered by the BIOS. The facts give two speeds only.
- That a real BIOS file starts. Nobody opens one here, and the user has none, so it stays untried.

## Console side as built (2026-12-28)

`sio.rs`, `card.rs` and `requests.rs` in `crates/ps1/src/`, `Ps1::with_own_bios`, and save state version 3. `pipit exe` has `--pipit-bios`, `--bios` and `--card`. `crates/wasm` passes on the pad's buttons, the card, an own BIOS file and the log; the web app does not use them yet, and still sends its Game Boy Advance key bits.

- **An own BIOS file and save states.** The ROM is never written into a state. But a BIOS that copies parts of itself into RAM leaves them there, and a state holds all of RAM. So a state made on a player's own file can contain parts of it. The web item should not let such states be sent or exported without saying so.
- **Choices where no fact speaks** are marked `A choice` in the code: what an empty queue reads, what happens to a ninth byte, when a write is stored, what a card answers while it means nothing, and what a reset keeps.
- **A save of the wrong size** is refused by `load_save_data`, which returns `false`. The web item has to tell the player, or the next write replaces the stored save.
- **Test programs:** `nugget.rs` runs the twelve `sio` and eighteen `bios` programs, and `tests/expectations/ps1.txt` has a reason for each failure. The `sio` ones get a pad and a card in both slots. Every `bios` one stops early, because the BIOS is a placeholder.
- **Open for the describer:** no fact says when a byte takes over the "send enable" bit of the control register (PSF-3005). Five cases of `sio/txen-latch` fail on it, and no code was changed for them.
- **`sio/card-write` proves nothing yet:** it reads sector 0 and sends command `53h`, gets the answers of PSF-4001 and PSF-4005, and still does not count the card as one it may write to. Writing is covered only by our own tests.
