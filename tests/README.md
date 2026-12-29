# Tests

| Path | What it holds |
|------|---------------|
| `roms/` | Open-source test ROM suites, cloned by `scripts/fetch-test-roms.sh`, and the PlayStation test files in `roms/ps1/` (see below). Gitignored. |
| `expectations/` | The recorded results of the PlayStation tests (`ps1.txt`) and the code that compares a run with them (`ps1.rs`). |
| `../crates/gba/tests/` | Rust integration tests that run the ROMs headless through `pipit-gba`. |

Game ROMs are never part of the repository. To check a real game, run it with
`pipit-cli` and compare against a reference emulator by hand.

The DS core is checked with RockPolish's rockwrestler (`roms/nds/`): `node
scripts/rockwrestler.mjs` drives its menu headless and reports every sub-test.
Two homebrew titles serve as eyeball tests of the 2D engines: `pipit run
tests/roms/nds/GodMode9i.nds --frames 300 --screenshot build/nds/gm9i.png` shows
its console on both screens, and the same with `WordleDS.nds` its how-to-play
screens (a BlocksDS build, so it also exercises the cothread scheduler). The 3D
engine is eyeballed with the 44 Nitro Engine examples (`roms/nds/nitro-engine/`):
`node scripts/nitro-engine.mjs` runs them all and screenshots each into `build/nds/ne/`.
Two consoles within wireless range are checked by `crates/nds/tests/wireless.rs` (a
data frame, then a host command with its reply and acknowledgement), and `pipit link
a.nds b.nds --frames 120 --check-rollback 30` runs a pair in lockstep and proves their
states restore exactly. The GBA slot is covered by `crates/nds/tests/slot2.rs`: a
cartridge's header and Flash chip, which CPU owns the slot, the Rumble Pak, an
empty slot, and a save state keeping the cartridge. The save chips' protocols,
the games table and the firmware's user settings have unit tests in
`backup.rs`, `savedb.rs` and `firmware.rs`.

Run everything with:

```bash
cargo test --workspace
```

## Problem report programs

Tiny programs made by this project try out the [problem report](../docs/reading-a-report.md). One command writes them into `build/report-roms/` (ignored by git, no toolchain needed):

```bash
node scripts/make-report-roms.mjs
```

| File | What it does | Its report lists |
|------|--------------|------------------|
| `ask.gba` | An unknown BIOS call and a write to green swap | `bios-call 0x2A x1`, `register 0x02 x1` |
| `ask.gbc` | An opcode that does not exist and a write to the infrared port | `illegal-instruction x1`, `register 0x56 x1` |
| `ask.nds` | An unknown BIOS call on the ARM9 | `bios-call 0x1D (ARM9) x1` |
| `normal.*` | Waits for the next frame, over and over | nothing |
| `crash.*` | The same as `ask`, then Pipit crashes on purpose after 120 frames | the same, and the crash |

To try it by hand, add one of these files to the library, play it, and answer **No** or **Crashed** to "Does this game work?". The crash happens only in the web app, for a game whose header title is exactly `PIPIT CRASH`. Nothing is sent until you press **Open on GitHub**, and a test entry should not be submitted there.

The Rust tests (`tests/unanswered.rs` in `crates/gba`, `crates/gbc` and `crates/nds`) build their own programs. Two browser checks use the files above, so run the command first: `scripts/game-report-web.mjs` (the report and the window; CI runs it) and `scripts/game-stopped-web.mjs` (crashes and freezes; CI does not run it). Both need a built web app.

## PlayStation

Free test programs check the processor, its 3D unit, memory transfers, timers, drawing, the controller port, memory cards and the BIOS. The core plays no sound, reads no discs and runs no games. To add a program in the web app, see [getting-started.md](../docs/getting-started.md#playstation-add-a-program-and-watch-it-draw).

### Get the test files

Run these from the repository root. Nothing they fetch is committed.

**The nugget programs** (processor, 3D unit, transfer, timer, drawing, controller port and BIOS tests) have to be built, on Linux or in WSL, with `git`, `make` and Ubuntu's `g++-mipsel-linux-gnu`. From a Windows terminal with WSL Ubuntu:

```bash
wsl sudo apt-get install g++-mipsel-linux-gnu make git   # once
wsl sh scripts/build-ps1-tests.sh
```

On Linux, or inside WSL, leave out the `wsl`. The programs land in `tests/roms/ps1/nugget/`: the processor ones there, the others in `gte/`, `dma/`, `timers/`, `raster/`, `sio/` and `bios/` under it. **The programs of the last two are run and their sources never read** ([why](../docs/ps1-bios/rules.md)). CI also keeps the ones it built: the `ps1-tests` download on a run's page, to be unpacked into `tests/roms/ps1/`. In a git worktree made by Windows, the script builds the programs under WSL but its last check stops with a git error.

nugget's repository also holds the source of a BIOS, which must never reach this folder. The script therefore checks out only the files it needs, outside the project, and copies in only the finished programs. Never clone nugget inside the project. `sh scripts/check-no-bios-source.sh` checks the folder, and both scripts run it at the end.

**The free 3D demo** (the [spinning cube](../docs/getting-started.md#the-free-3d-demo-a-spinning-cube)) is built by a script of its own, with the same compiler, plus `python3`. It lands in `tests/roms/ps1/demo/` with its licences, and CI's `ps1-tests` download holds it too.

```bash
wsl sh scripts/build-ps1-demo.sh
```

**The processor test data, the picture programs and two 3D programs** are fetched ready-made: SingleStepTests r3000, eleven drawing programs of ps1-tests, each with a `vram.png` showing what video memory should hold afterwards, and ps1-tests `gte/test-all` and `animated-triangle`. The script needs `curl`, `tar`, `unzip` and `sha256sum`.

```bash
sh scripts/fetch-ps1-tests.sh
```

They land in `tests/roms/ps1/r3000/` and `tests/roms/ps1/ps1-tests/`. A folder that is already there is not fetched again, except a `ps1-tests/` from before the 3D programs, which is made again. The ps1-tests programs are only run, never committed or shipped ([why](../docs/sources.md#ps1-tests-drawing-programs)), and their pictures are not used as screenshots.

### Run one program

```bash
cargo run --release -p pipit-cli -- exe tests/roms/ps1/nugget/cpu.ps-exe
```

It prints the program's own text, then one line with the result: exit code 0 for a pass, 1 for a fail. Other programs are in the folders named above, such as `nugget/dma/edges.ps-exe` or `nugget/raster/lines.ps-exe`. As recorded today (cases passed, without the `finishes` lines):

| Programs | Passed | What fails |
|----------|--------|------------|
| `cpu`, `load-delay` | 23 of 23, 8 of 8 | |
| `icache` | 20 of 24 | needs the video decoder, the disc drive, sound, and a cartridge ROM with its timer |
| `dma/dma`, `dma/list-end-window` | 26 of 26, 4 of 4 | |
| `dma/edges` | 29 of 36 | the disc drive, the processor running from its cache during a transfer, and stray memory writes when a transfer is stopped (some of these also need the video decoder or sound) |
| `dma/ram-edge` | 15 of 41 | sound, video decoder |
| `dma/rewrite2` | 6 of 14 | sound, and `c_cancel`, whose cause is not known |
| `gte/gte` | 167 of 167 | |
| `gte/read-delay`, `gte/store-delay-branch`, `gte/store-results` | 4 of 4, 3 of 3, 9 of 9 | |
| `gte/write-to-use` (prints a grid of letters; recorded as the number of differences) | 88 of 1,084 results differ | mostly one delay per register where a console reads its parts at different times |
| `timers/timers`, `timers/irq-modes` | 33 of 33, 22 of 22 | |
| `raster/*` (28 programs) | all cases | |
| `sio/card-commands`, also in slot 2 | 7 of 7 each | |
| `sio/pad-config`, also in port 2 | 8 of 10 each | a pad with a configuration mode |
| `sio/txen-latch` | 2 of 7 | when a byte takes over the "send" switch, which no fact says |
| `sio/card-write` | 0 of 7 | it turns Pipit's card down as one it may not write to, so it tries nothing |
| `sio/memcard*` (4 programs), `sio/reset`, `sio/ds2-buttons` | no summary | sound, the second serial port, and a pad with pressure-sensitive buttons |
| `bios/*` (18 programs) | no summary | what a program's own routine for exceptions receives, which the facts leave unknown (`PSF-2104`, `PSF-2302`); `bootstate` only prints values |

Every failing case has its reason in `expectations/ps1.txt`.

A picture program prints no summary and never ends, so give it a number of frames and ask for the picture:

```bash
cargo run --release -p pipit-cli -- exe tests/roms/ps1/ps1-tests/triangle/triangle.ps-exe --frames 120 --vram-png build/triangle.png
```

`Result: no test result: …` (exit code 2) is expected then: it means the program printed no usable summary, and the line says how it stopped.

The 1,150 cases of `gte/test-all` (the registers and each of the 22 commands, 50 each) run through their own test, which prints the program's text. All pass as recorded:

```bash
cargo test --release -p pipit-ps1 --test geometry -- --nocapture
```

Options: `--frames N` (stop after N frames), `--vram-png PATH` (all of video memory, 1024 x 512, at the end), `--screenshot PATH` (the picture on the screen at the end), `--max-instructions N` (default 300,000,000), `--raw` (keep the colour codes in the text), `--regs` (registers at the end), `--trace N` with `--trace-skip M` (print instructions as they run), `--card PATH` (the memory card in the first slot: made if there is none, and written back when the program changed it), `--pipit-bios` (start on Pipit's own BIOS instead of the test scaffolding), `--bios PATH` (start on a BIOS file of your own). Requests that Pipit's BIOS does not know are listed at the end.

### Run the tests

```bash
cargo test --release -p pipit-mips -p pipit-ps1
```

A test whose files are missing is skipped. With `PIPIT_REQUIRE_PS1_TESTS=1`, as in CI, it fails instead. The `bios` programs always run on Pipit's own BIOS. With `PIPIT_PS1_BIOS=1` the other nugget programs do too, and are compared with the same results. Many stop there today (44 of the 68 tests, when last tried), for the same reason as the `bios` programs: they install an error routine of their own.

The BIOS needs no build step: the tests assemble it. `cargo test -p pipit-ps1 --lib bios` runs its own tests, each tied to fact numbers, among them a file saved to a card and read back after a restart. The controller port, the card, the request log and a player's own BIOS file (made-up images only) are tested by the unit tests and `console.rs`.

| Test | What it checks |
|------|----------------|
| `crates/mips/tests/r3000.rs` | SingleStepTests r3000: 1,000 cases for each of 55 instructions |
| `crates/mips/tests/processor.rs` | Delays, exceptions, interrupts, the cache and coprocessors, in cases written from the documents |
| `crates/mips/tests/gte.rs` | The 3D unit's commands and special registers, with expected values worked out by hand |
| `crates/ps1/tests/nugget.rs` | Every case the nugget programs report, and that each program finishes |
| `crates/ps1/tests/geometry.rs` | ps1-tests `gte/test-all`, by the number of failing cases |
| `crates/ps1/tests/models.rs` | That the spinning cube and `animated-triangle` run for 120 frames and keep moving, and that leaving the drawing out changes nothing else |
| `crates/ps1/tests/pictures.rs` | The eleven ps1-tests pictures, by the number of pixels that differ. What came out is left in `build/ps1/pictures/` |
| `crates/ps1/tests/console.rs` | The console around the processor, including that a restored save state continues identically |
| `crates/ps1/tests/compare.rs` | That two runs can be compared step by step and the first difference is named |
| unit tests in `crates/ps1/src/` | Parts of the core on their own |

The web app's side is checked by `scripts/smoke-web.mjs` (see [CONTRIBUTING.md](../CONTRIBUTING.md#before-you-push)) with programs of Pipit's own, written on the spot: a drawing one at 60 and 50 frames a second (`scripts/lib/ps1-demo.mjs`), a turning 3D model (`ps1-cube.mjs`), whose picture has to change and to match a recorded one at a fixed frame, and one for the controller and the memory card (`ps1-save-demo.mjs`). The second part (`ps1-control-check.mjs`) covers keyboard, touch and a simulated gamepad, a save that is found after a reload, save states, card export and import, the request log, and setting and removing a made-up BIOS file. It needs none of the files above. Use Chrome or Edge: Brave changes canvas pixels slightly, which fails the picture checks. Its screenshots land in `smoke-ps1/` beside the smoke test's screenshot.

### The recorded results

`tests/expectations/ps1.txt` holds what every r3000 instruction, every program case and every picture does today. A result is `pass`, `fail`, a count out of 1,000, or for a picture `d` and the number of pixels that differ (`d0` is a match, lower is better). Each nugget program also has a `finishes` line, so that one that hangs or stops early can be recorded. A run fails when a result gets worse, when it gets better and the file does not say so, and when a recorded test does not run or a new one is not recorded. To write down better and new results (PowerShell):

```powershell
$env:PIPIT_RECORD = 1
cargo test --release -p pipit-mips -p pipit-ps1
Remove-Item Env:PIPIT_RECORD
```

In a Linux shell: `PIPIT_RECORD=1 cargo test --release -p pipit-mips -p pipit-ps1`.

Recording refuses anything worse: only an edit by hand lowers a result. Every result that is not perfect needs a reason at the end of its line, so a new failure makes the run fail until you write one.

### Measure the speed

The measurement runs a fixed heavy 3D scene of Pipit's own (`scripts/lib/ps1-scene.mjs`; in each frame 312,270 instructions, 4,452 3D commands, 747 triangles and 153,767 pixels). Each frame's time holds the processor, the 3D unit, the software picture and copying the picture out. It leaves out showing the picture on the screen, and sound, which PlayStation does not have in Pipit yet.

**On a PC, natively** (600 frames after 120 to warm up):

```bash
node scripts/ps1-scene.mjs build/ps1-scene.ps-exe
cargo run --release -p pipit-cli -- bench build/ps1-scene.ps-exe
```

**On a PC, in the browser** (headless Chrome, three runs, checks that their means agree within 10 %):

```bash
cd web && npm run build && cd ..
node scripts/bench-web.mjs 3
```

On a processor with fast and slow cores, runs can differ by about 20 % unless they are kept on the fast ones.

**On a phone**, before anything is published:

1. On the PC: `cd web && npm run build && cd ..`, then `node scripts/phone-bench.mjs`. It makes `build/phone-speed-check/`.
2. Double-click `start.cmd` in that folder and keep its window open. If Windows asks about the network, allow it. (Elsewhere: run `node server.mjs web` in the folder.)
3. Put the phone on the same Wi-Fi, turn battery saver off and let the phone cool if it is warm.
4. In the phone's browser, open the address the window shows, which starts with `http://` and ends in `/bench.html`.
5. Press **Start** and keep the page in front with the screen on until it is done.
6. Press **Copy the result**. Do three runs, and note the phone's model and the browser, which the result may not name.

Once published, the same page is at `bench.html` after the app's address.

Each result's first line is its figure: the slower of "flat out" and "paced" (one frame every 1/59.83 s, as in real play), taking the time 95 of 100 frames stay within. Take the middle figure of the three runs. The limit is 10 ms.

**The one phone measured so far** (2026-12-28): a Samsung Galaxy S24 Ultra in Brave, scene "Pipit heavy scene, version 1". The figure was **15.50 ms, over the 10 ms limit** (flat out the slow frame was 6.30 to 6.40 ms; only paced was over). So translating PlayStation code to WebAssembly is planned before discs. This is one phone and one scene, and a top model: it says nothing certain about other phones. The full record is in [docs/research/ps1-phone-speed.md](../docs/research/ps1-phone-speed.md).

### What these tests do not prove

- **SingleStepTests r3000 comes from another emulator** (ares), not from a console. Passing it means Pipit agrees with that emulator. It has no coprocessor, interrupt, bus error or cache cases.
- **Nothing was run on a console by this project.** The nugget programs expect what their authors measured on consoles, and only for the cases they contain.
- **Timing is not proven.** Some memory costs in `crates/ps1/src/memory.rs` are placeholders, and the drawing times in `gpu/cost.rs` are estimates: no source states them.
- **The 3D unit is not proven in every corner.** `gte/test-all` does not say whether its expected values come from a console. A write to an input while a command runs is not modelled. That an interrupt in a branch's delay slot also lets the command run is an assumption, and no test read so far settles one overflow flag in the far-colour form of `MVMVA`.
- **Some hardware is missing.** Sound, the video decoder, the disc drive and any controller but the digital pad are not built; where a program touches them it gets a fixed stand-in. The few BIOS calls most of the programs make are answered by test scaffolding (`crates/ps1/src/standin.rs`), not by a BIOS; only the controller port and BIOS programs run on Pipit's own.
- **The pictures are not all console-checked.** ps1-tests does not say where its pictures came from. Three differ: `clut-cache`, `lines` and `transparency`, with the reasons in the results file.
- **Some drawing rules are assumed or not modelled:** overlapping copies wider than 16 pixels, mirrored rectangles with an odd texture start, and drawing to the displayed field in interlaced mode.
- **The comparison of two runs has no second backend yet.** It is tested with the interpreter against itself and against a deliberately faulty copy.
