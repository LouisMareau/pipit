# PlayStation pictures, timers and memory transfers: design and acceptance criteria

Dated 2026-12-27. Written by Marginalia for card F-352, on F-350 as built (commit `132fcd1`). Engineers follow this one document; the test programs, pins and demos behind it are in [ps1-video-tests.md](ps1-video-tests.md). Nothing here is built. Hardware numbers come from psx-spx `stable` at `6d7d1bc` (read through a page-reading helper, part of the graphics page only as a summary): **check each number on the page before using it**, and where a console-checked test disagrees, the test wins.

## Question

How do transfers, timers, the video clock and the picture fit onto the F-350 core and the web app, and when is each step done?

## Answer

- One time line: the processor's cycle count. Devices say when their next event is; the processor runs up to it.
- The video clock is built **with transfers and timers**. Drawing cost, busy states and the shown picture come later.
- The graphics chip turns register writes into a list of plain drawing commands. A replaceable renderer draws them into video memory that the console itself owns.
- Drawing happens at once; only its **time** is modelled. So reads of video memory are always right and a save state holds no half-drawn shape.
- Transfer and timer blocks take their count as a parameter and know nothing about the other devices.
- The web app gets a `ps1` system with no link play, sound, saves, controls or sending.

## Where the card's items differ from this design

| Item | Its wording | The design |
|---|---|---|
| `st_f092eb85` transfers, timers | "where a device or video clock does not exist yet, leave the designed seam" | **Builds the video clock**: NTSC and PAL line, frame and dot counting, GP1 display mode and ranges, the blank signals, the vertical blank interrupt and the video status bits |
| `st_3e77f2fb` picture | drawing only | **Also makes the `crates/ps1` test stand-in deliver interrupts** through `B0h:19h` and `B0h:17h`. Its PNG is the whole video memory (`--vram-png`) |
| `st_3185b67c` picture timing | includes vertical blank interrupt and the video clocks the timers count | Those exist already. It keeps drawing and transfer cost, busy and ready states, and the shown picture |
| `st_f092eb85` nugget `dma` | "add to CI" | Cases that look at video memory stay failing until `st_3e77f2fb` |

## Decisions

### 1. Time

- Master clock: `cpu.clock`, 33,868,800 per second.
- Each timed device keeps the cycle of its next event (`u64::MAX` for none): video (next blank edge or line end), timers (next interrupt), transfers (next slice), graphics (command done). The bus keeps their minimum. There is no event queue or heap.
- `pipit_mips::Bus` gains `fn deadline(&self) -> u64` (default `u64::MAX`), and the interpreter stops at `until.min(bus.deadline())`. A register write that creates an earlier event is then seen at once.
- After the backend returns, all due events are handled **in time order, each with its own scheduled time**, not the current clock, so nothing drifts when a transfer has pushed the clock far ahead. Ties: video, timers, transfers, graphics.
- The console keeps running at `Grain::Instruction`. A translator later compares at `Grain::Block`, where both sides handle events at block boundaries.
- Device registers read the value for the `clock` passed to the bus call (timers are computed on demand, not ticked).

<!-- checked: 132fcd1 | crates/mips/src/lib.rs, crates/mips/src/interpreter.rs, crates/ps1/src/lib.rs, crates/ps1/src/memory.rs -->

### 2. Memory transfers (`crates/ps1/src/dma.rs`)

- `Dma<const N: usize>`, built with 7. It reaches RAM and devices through a small trait that the bus implements (per channel: ready, take a word, give a word, cycles per word). Nothing in the file names a PlayStation device.
- Serde cannot derive arrays of a generic length: use `pipit_common::snapshot::array`.
- Sync modes 0 (burst), 1 (blocks) and 2 (linked list), both directions, address step up and down, chopping, `MADR`/`BCR` updates, `DPCR` priorities and enables, `DICR` with flags, master flag and interrupt 3 on its rising edge.
- **A slice** is the part that runs without letting the processor in: the whole burst, one chop window, one block, or one list node. The processor is stopped for it: `cpu.clock` advances by its cost. (A console lets it run from cache meanwhile; not modelled, record the cases.)
- Before each slice the ready channel with the best priority is picked; channels of equal priority take turns, the one that has waited longest first (the higher channel number when none has run yet). Between slices the processor runs at least one instruction.
- Cost per word, in one table: video decoder, graphics and list clear 1 (plus 1 per 16 words for memory), sound 4, disc 24, parallel port 20.
- Channels whose device does not exist stay placeholders that finish and move nothing, but now raise their interrupt. The graphics channel moves real words from `st_f092eb85` on, into a graphics port that answers status and `GP1` and discards drawing until `st_3e77f2fb`.
- A linked list that never ends must not hang the emulator: one node per slice keeps the clock moving, so `run` still returns.

<!-- checked: 132fcd1 | crates/ps1/src/dma.rs, crates/ps1/src/placeholders.rs, crates/common/src/snapshot.rs -->

### 3. Timers (`crates/ps1/src/timers.rs`)

- `Timers<const N: usize>`, built with 3 and a table saying, per counter, what its alternate clock is (dot clock, line end, system / 8), which blank signal gates it and which interrupt it raises.
- A counter stores its value at a known cycle and works out later values. It is brought up to date before any register access, gate edge or clock change.
- Implement: all mode bits, the sync (gate) modes, reset at target or FFFFh, one-shot and repeat, pulse and toggle, the flags cleared on read, and the two-cycle holds after a write or reset.
- The dot and line sources come from the video clock below. Fractions are carried, never rounded per line.

### 4. Video clock (`crates/ps1/src/video.rs`, built in `st_f092eb85`)

- Video cycles per second: 53,693,175 in NTSC mode, 53,203,425 in PAL mode. **A choice:** a console keeps its region's crystal whatever the mode; Pipit takes the one that matches the mode, so each program gets about 59.83 or 49.76 frames per second. F-354 may set it from the BIOS region.
- Video cycles per line: 3412.5 (NTSC; psx-spx says 3413, nugget measured 3412.5 on consoles), 3406 (PAL). Lines per field: 263 or, interlaced, 262.5 (alternate 263 and 262); PAL 314 or 312.5.
- Dot clock dividers for widths 256, 320, 368, 512, 640: 10, 8, 7, 5, 4.
- `GP1(05h–08h)` hold the display start, horizontal and vertical ranges and mode; `GP1(00h)` resets them.
- Signals: horizontal blank outside the horizontal range, vertical blank outside the vertical range. The line count and the "line end" timer source go on during vertical blank. Interrupt 0 is raised where vertical blank starts.
- Status bits: 13 and 31 (field and odd line), 16–22 (mode), following the GPU Status Register section.
- Use integer arithmetic with a kept remainder (or `u128`); `clock * video_hz` overflows 64 bits within hours.
- Check: nugget `timers` quotes about 2,152.5 processor cycles per NTSC line measured on consoles.

### 5. Graphics and the command list

Three parts, in `crates/ps1/src/gpu/`:

1. **Front end**: `GP0`/`GP1`, the 16-word queue, the drawing environment, transfers to and from video memory, status. Saved in states.
2. **Command list**: `Command`, plain data with no pointers into the console: fill, triangle, line, rectangle, copy inside video memory, write pixels (at most a row per command), each carrying the drawing state it needs (area, texture page and window, colour table, blending, dithering, mask bits). Quads are two triangles, poly-lines are single lines, the drawing offset is already applied.
3. **Renderer**: `trait Renderer { fn draw(&mut self, vram: &mut Vram, command: &Command); fn sync(&mut self, vram: &mut Vram) {} fn reset(&mut self) {} }`, a type parameter of `Ps1` beside the backend.

- **Video memory (`Vram`, 1024 x 512 of 16 bits) belongs to the console**, not the renderer. The software renderer writes it directly. A later renderer with its own copy must bring `Vram` up to date in `sync`, which the core calls before every read: data port reads, the shown picture, PNG output and save states. `reset` tells it to reload after a state load.
- Commands run in the order received, so a read after a draw sees the draw.
- Model the newer graphics chip (the one in the SCPH-5501 that the nugget values come from; inference). The texture cache is not modelled; record cases that need it.
- Drawing rules come from psx-spx facts and the expected values of nugget `gpu/raster` and the ps1-tests pictures. No emulator source.

### 6. Drawing cost and busy states (`st_3185b67c`)

- A command is drawn when it is taken from the queue; the chip is then busy until `now + cost`, and the next command waits.
- Status bit 26 (ready for a command), 28 (ready for a block), 27 (pixels ready to read), 25 (transfer request, by `GP1(04h)` direction) follow the queue and busy state; the graphics channel is ready only when they allow.
- **A write to a full queue stalls the processor until there is room. No word is ever dropped:** the chosen demo writes without waiting.
- psx-spx states **no drawing times**. Use one table: a base per command plus a rate per covered pixel, higher when textured or blended. The numbers are Pipit's own, marked as estimates, and never tuned to make one test pass.

### 7. The shown picture (`st_3185b67c`)

- Built at the start of vertical blank from the display area, as `0xFFRRGGBB`; 15-bit and 24-bit modes; black when the display is off.
- Size follows the mode, not the ranges: width 256, 320, 368, 512 or 640; height 240 (NTSC) or 288 (PAL), doubled when interlaced 480. A narrower range leaves black borders. It is always shown at **4:3**.
- `run_frame` runs to the next start of vertical blank, or the end of the field if the range never reaches it, so it always returns. `frame_rate()` returns the current mode's rate.

### 8. Test stand-in (`st_3e77f2fb`)

The ps1-tests programs take interrupts through the BIOS. `standin.rs` gains: `B0h:19h` remembers the address of a 12-word block (pc, sp, fp, s0–s7, gp); on an interrupt that reaches the vector hook with a block set, save all registers, HI, LO and EPC, load the block and jump; `B0h:17h` restores them and returns from the exception; `B0h:5Bh`, `C0h:0Ah` and `A0h:72h` do nothing. The block address and saved registers are part of the state. Without a block an interrupt still stops the program, and a program with its own handler at 80h is unaffected. It stays test scaffolding that the BIOS writer does not read.

<!-- checked: 132fcd1 | crates/ps1/src/standin.rs -->

### 9. Save states

- Magic `PIPS`, **version 2** from `st_f092eb85`. Later items change the layout on the same branch and keep 2; bump again only if a version 2 build has reached `main`. Version 1 states are refused with the existing message (no web build ever made one).
- Saved: all of today's `Machine`, transfer channels with progress, timers, video position, every next-event cycle, video memory, graphics registers, queue, half-received command, transfer cursors, busy-until, stand-in hook.
- Not saved: backend, renderer, shown picture (rebuilt after load), printed text.
- `compare.rs` names every new field, so two runs can be told apart.

### 10. Recorded results

- **No summary:** every nugget program gets a line `<suite> finishes pass|fail`. A program that hangs, stops early or prints a summary that contradicts its cases is measured as `finishes fail` alone, with a reason on the line, and the test prints why. It no longer panics. When it starts finishing, `PIPIT_RECORD=1` raises the line and adds its cases; a program that stops finishing fails the check as worse.
- **Pictures:** new score `Differ(n)`, written `d1520`: pixels differing from `vram.png` over all 524,288, comparing 5-bit channels. Lower is better, `d0` perfect, anything else needs a reason. Capture at the 120th vertical blank (per-program override allowed); check once that the next frame gives the same count.

<!-- checked: 132fcd1 | crates/common/src/expectations.rs, crates/ps1/tests/nugget.rs, tests/expectations/ps1.txt -->

### 11. `docs/sources.md`

Each item adds its sources in the same change. The entry for test programs linked with PSn00bSDK (ps1-tests `build-158`) says: **they are only fetched and run, never committed, bundled or shipped**, and that the SDK's own README says its geometry library's code was taken from Sony's libraries. PSn00bSDK (MPL-2.0) gets an entry for which BIOS calls its programs make. PeterLemon/PSX: no licence seen, run by hand, never bundled.

### 12. Web app (`st_506cf79a`)

**Before editing, re-check F-361 ("Does this game work?").** It is finished but not in the project, and changes `web/src` library, app and dialogs, `docs/legal.md` and README, the same files. Update the work folder, look for its changes, and if it is still missing ask the director whether to wait; never copy its edits across by hand. Then decide with what is there: PlayStation programs get **no** "Does this game work?" entry or list line in this stage.

| Subject | Decision |
|---|---|
| System id | `"ps1"` in `System`, label `PS1`; `crates/wasm` system code 3, `Core::Ps1` |
| Files | picker accepts `.exe`, `.ps-exe`, `.psexe`, `.psx`; a file is taken only if it starts with `PS-X EXE` and is at most 2 MB + 2,048 bytes, else an error that says why |
| Construction | the wasm constructor returns a `Result`, so a bad file is a message, not a panic |
| Library entry | name from the file; `title`, `gameCode`, header name and number empty; `headerIdentity` handles `ps1` |
| Panel text | button "Add a program (`.exe`)"; below: "Your own games and programs. Pipit is not connected to, affiliated with or endorsed by Sony." and "Programs can draw. There are no discs, sound or controller yet." No logos |
| Picture | every frame message carries width, height and rate; `Screen` shows PS1 at 4:3 whatever the pixel size (integer scaling multiplies the height, width follows) |
| Pace | `FramePacer` takes the frame rate from the worker instead of the Game Boy Advance constant; 50 Hz on a 60 Hz display uses its existing clock-paced path |
| Hidden for PS1 | Play together, side screens, touch controls, keyboard and controller game keys, volume, screen colours, save files, save import and export, BIOS or firmware settings, hold-to-send (an older Pipit does not know `ps1`) |
| Kept | pause, fast-forward (keys and buttons), save state slots, screenshot, full screen |
| Stopped program | if the core stops (unknown BIOS call, exception, exit), show one plain line: it needs something Pipit does not do yet, or it has ended; keep the last picture |
| Homemade program | `scripts/lib/ps1-demo.mjs` as in the tests note, 60 and 50 Hz, added to `scripts/smoke-web.mjs` and CI |

Find every `"gba" | "gbc" | "nds"` assumption: `types.ts` (`System`, `SYSTEM_NAMES`, 240 x 160 defaults), `storage.ts` (`addRom` picks the system by extension), `library.ts` (`SYSTEMS`), `app.ts` (extension map, `?? "gba"` fallbacks, link and settings panels), `transfer.ts`, `worker.ts` (`SYSTEM_CODES`), `features/gamelist/`, `ui/side-screens.ts`, `crates/wasm` (every `match` on `Core`).

<!-- checked: 132fcd1 | crates/wasm/src/lib.rs, web/src/types.ts, web/src/platform/worker.ts, web/src/platform/pacer.ts, web/src/platform/storage.ts, web/src/ui/library.ts, web/src/ui/screen.ts, docs/legal.md -->

## Left open for later cards, not built now

- **F-353 (3D, phone speed):** coprocessor 2 stays behind the bus (commands will need a cost and the interrupt-versus-command rule); `Command` can gain finer vertex positions; `Renderer` allows a worker or WebGPU renderer; `Grain::Block`, `deadline` and flat state allow a translator.
- **F-354 (BIOS, controllers, memory cards):** the stand-in is removed whole; controller input reuses `set_keys` and brings back touch and key mapping; memory cards use the save-file library; the BIOS region picks the video clock.
- **PlayStation 2:** `Dma<N>`, `Timers<N>` with its source table, and `pipit_mips::Config` with its clock rate. Moving the two files into a shared crate waits until a second user exists.

## Acceptance criteria

All items: `cargo fmt`, `clippy -D warnings`, `cargo test --workspace`, the wasm build of `pipit-ps1`, the existing recorded results no worse, `scripts/check-no-bios-source.sh`, sources in `docs/sources.md`.

### `st_f092eb85` transfers, timers, video clock

1. Unit tests: each sync mode in both directions; a chopped burst lets instructions run between windows; priority order; `DICR` flags and one interrupt 3 per rising edge; `Dma` and `Timers` instantiated with another count.
2. Unit tests: each counter's sources, gates, target and FFFFh resets, pulse and toggle; NTSC and PAL frame lengths and dots per line for all five widths; vertical blank once per field.
3. A program that waits on status bit 31 or interrupt 0 gets there.
4. A state saved mid-list, mid-chop and with a timer about to fire continues with the same `state_hash()` and interrupts as the run that never stopped.
5. CI runs nugget `dma`, `list-end-window`, `rewrite2`, `ram-edge`, `edges`, `timers`, `irq-modes` with their `finishes` lines; every failure has a reason. `icache` `dma_keeps_stale_cache` still passes.

### `st_3e77f2fb` picture

1. All `GP0` drawing, fill, copy and transfer commands reach the renderer only as `Command`; a test runs the front end with a recording renderer and checks the list.
2. Data port reads return what was drawn; block and linked-list transfers work both ways.
3. CI runs the 28 raster programs and the 11 pictures with recorded results; `pipit exe --vram-png` writes video memory.
4. Stand-in: a test program that installs a block receives an interrupt and returns where it was. The 11 picture programs get past set-up, or the record names the call that stops them.
5. A state saved in the middle of an upload continues identically.

### `st_3185b67c` cost and shown picture

1. Unit tests: busy and ready bits before, during and after a command; a full queue stalls and loses nothing; the graphics channel waits for readiness.
2. Both rates: frame size, frame rate, vertical blank count over one emulated second (59 or 60, 49 or 50).
3. State saved mid-drawing and mid-transfer continues identically.
4. `dma`, `timers`, raster and pictures rerun, record raised, remaining failures explained. `pipit exe --screenshot` writes the shown picture.

### `st_506cf79a` web

1. In headless, muted Chrome: add the homemade program, see it draw at both rates, save and load a state; its square moves at 60 and 50 per second within 2%.
2. A Windows `.exe` is refused with a message; a program that stops shows the line.
3. None of the hidden controls appear for PS1; all still appear for GBA, GBC and DS, and the existing web checks pass.
4. Screenshots show only the homemade program.

## Uncertainties

- Every psx-spx number above needs the page check; the status bits and line lengths came from the summarised part.
- Where exactly the vertical blank interrupt falls in a line is not stated; the timer tests will show.
- Drawing cost is an estimate by design. Test cases that measure drawing time may stay failing.
- Whether nugget `dma` cases read video memory was not checked; the first run shows it.
- F-361's exact changed files were not read for this note.
