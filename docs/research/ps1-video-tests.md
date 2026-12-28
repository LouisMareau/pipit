# PlayStation picture, timer and transfer tests: what runs in CI and how it is judged

Dated 2026-12-27. Written by Marginalia for card F-352. Builds on [ps1-test-programs.md](ps1-test-programs.md) and on F-350 as built (commit `132fcd1`). This is a research note: nothing here was built or run. "Read" means it comes from source files or pages, fetched through a page-reading helper that restates them, so check exact names and numbers against the files when using them. "Proposed" is a decision for the items that follow.

## Question

Which free test programs and demos prove the stage "PlayStation pictures, timers and memory transfers", where they come from, how each reports a result with no BIOS, how results are recorded so they can only get better, and which homemade program the web check uses.

## Answer

- **nugget `dma`, `timers`, `gpu/raster`:** build from source at the commit already pinned, with the same script and compiler as F-350. Each case prints pass or fail, so the existing record works unchanged.
- **ps1-tests pictures:** ready-made programs and reference pictures exist in the release `build-158`. Eleven pictures, 1024 x 512. Record the number of differing pixels per picture, which needs one new kind of score (lower is better).
- **Two things block them that the card's item order does not show.** The nugget transfer and timer programs wait for vertical blank and video status, so a video clock is needed with the transfers and timers, not later. The ps1-tests programs receive interrupts through the BIOS, so the test stand-in in `crates/ps1` must learn that.
- **Homemade program:** a small script of our own that writes the program file byte by byte (no compiler), in a 60 Hz and a 50 Hz variant.
- **Demo for Louis:** PeterLemon/PSX `RenderPolygon16BPP.exe`. It draws using the graphics ports only: no BIOS, interrupts or transfers. No licence file was seen, so it is never bundled or fetched into the repository.
- **No decision by the user is needed.**

## Findings

### 1. What to pin

| Source | Commit | Licence | How it arrives |
|--------|--------|---------|----------------|
| [nugget](https://github.com/pcsx-redux/nugget) `tests/dma`, `tests/timers`, `tests/gpu/raster`, `tests/gpu/common` | `8c5f24f27c648ca947f102cf0ec603de82d72a15` (as now) | MIT | built from source |
| [ps1-tests](https://github.com/JaCzekanski/ps1-tests), release [`build-158`](https://github.com/JaCzekanski/ps1-tests/releases/tag/build-158), asset `tests.zip` | tag is at commit `5f73d61` (full hash not read); `master` is `f727802fead11f1daa7549285548392ef87749cb` | MIT, "Copyright (c) 2020 Jakub Czekański" | downloaded |
| [PeterLemon/PSX](https://github.com/PeterLemon/PSX) | `6d20c132aba02cf387ed2224993ce9ee9a48e620` (2026-01-20) | **none seen** (the file listing read was cut short) | by hand only |

`build-158` (April 2021) is the newest release. Its archive holds `.exe`, `.png`, `.log`, `.md` and a diff tool, and no licence file, so fetch `LICENSE` from the repository. The releases API gave 6,613,816 bytes and the download measured 6,243,002: the difference is unexplained, so **take the SHA-256 from a real download and check it in the script**. Programs added after April 2021 (`gpu/gpustat`) are not in it. Building ps1-tests from source needs the Docker image `jaczekanski/psn00bsdk:latest`, which is not pinned: not proposed.

### 2. nugget transfer programs

All thirteen Makefiles were read. Case counts are `CESTER_TEST` plus `CESTER_MAYBE_TEST`; the "maybe" cases run normally when `PCSX_TESTS` is not set, which is how F-350 builds. Each case prints pass or fail.

| Program (`tests/dma/…`) | Cases | Needs beyond processor, RAM, transfers, timers | Console statement | Proposed |
|---|---|---|---|---|
| `dma` | 26 | graphics ports and status; 15 cases wait for vertical blank and give up after counting 32 or 128 of them | none in source; README cites games and library | **run** |
| `list-end-window` | 4 | graphics; the RAM size register; 1 case waits for vertical blank | README: psx-spx, "checked on consoles" | **run** |
| `rewrite2` | 14 | graphics, sound memory and its transfer channel | header names SCPH-1000, 1001, 5501, 7001 | run, expect failures |
| `ram-edge` | 41 | graphics, sound, video decoder | header names SCPH-1000, 1001, 5501, 7001 | run, expect failures |
| `edges` | 36 | graphics, sound, video decoder, disc, one geometry command | README: psx-spx, "checked on consoles" | run, expect failures |
| `rates` | 6 | video decoder, sound | README: same | later (sound, video decoder) |
| `arbitration` | 11 | graphics, sound, video decoder, disc | README: same | later |
| `chopping`, `f8fc`, `modes`, `priority` | none | print values only, **no verdict** | `f8fc`, `priority` have a `RESULTS.md` (not read) | leave out |

`dma` also compiles `tests/cpu/cop0/exceptions.cpp` and includes `cester-cop0.c`, both already in F-350's file list. `modes` can lock up a console in a special build. No program needs a controller.

### 3. nugget timer programs

| Program (`tests/timers/…`) | Cases | Video dependence | Console statement |
|---|---|---|---|
| `timers` | 33 | dot clock, horizontal and vertical blank; sets NTSC and PAL modes; waits on graphics status bit 31 | many: "Hardware verified on SCPH-5501" (dots per line, 2026-04-08), reset period measured on SCPH-5501 and 7001, frame length on SCPH-1000, 1001, 5501 |
| `irq-modes` | 22 | vertical and horizontal blank gates, dot clock, display ranges | README: psx-spx, "checked on consoles" |

Without a video clock `timers` waits for ever on bit 31 and prints **nothing**: the test framework prints every case line only after the last case.

### 4. nugget `gpu/raster`

28 programs, one per folder, each with its own Makefile; `common/` is a header, not a test. Targets are named `gpu-raster-<folder>`, sources are mostly `gpu-raster-phaseN.c`. Folders: `abr-matrix`, `affine`, `cross-primitive-mask`, `cull-disambiguation`, `cull-thresholds`, `dither`, `dither-classes`, `dither-semi`, `edge-walker-precision`, `edge-walker-stress`, `edges-clipping`, `gouraud-color`, `line-endpoints-mask-bit`, `lines`, `narrow-area`, `quad-flat`, `row-walk-drift`, `semi-gate`, `slanted-gouraud`, `stride-sign-cross`, `stride-sweep`, `tex-depth-3`, `tex-rect`, `tex-window-exhaustive`, `texture-basic`, `texture-window-8-15`, `uv-boundary`, `uv-overflow`.

- **Judged by the program itself:** it draws, reads pixels back through the graphics data port (command C0h, not a transfer channel) and compares with constants. Each case prints pass or fail.
- **Waits:** graphics status bits only, several without a time limit. No vertical blank, timers or BIOS waits were seen in the sources read. They switch interrupts off and reset all transfer channels through their registers.
- **Console-checked:** `raster-expected*.h` values are described as captured from an SCPH-5501, each dated. The README says most tests compare with console values. Its origin column says "checked on consoles" only for `dither-classes` and `tex-depth-3`; `dither-semi` came from an emulator-renderer question, `narrow-area` asks a hardware question still open, `semi-gate` has no capture comment. Only a few source files were read, so the others' headers are unconfirmed.
- **Cases read:** `edges-clipping` 89, `abr-matrix` 62, `texture-basic` 36, `narrow-area` 7, `semi-gate` 5. The other 23 were not counted.
- The README suggests starting with `edges-clipping`, `texture-basic`, `semi-gate`, `abr-matrix`, `gouraud-color`, `lines`.

### 5. Building the nugget programs (CI and this PC)

Same compiler and places as F-350: Ubuntu's `g++-mipsel-linux-gnu` on the `ubuntu-24.04` runner, and inside WSL Ubuntu 24.04 on this PC. **Not tried for these programs**; upstream uses a newer compiler (`mipsel-none-elf`), and timing cases may measure differently with other code generation.

Extend `scripts/build-ps1-tests.sh`:

- add `/tests/dma/`, `/tests/timers/`, `/tests/gpu/raster/`, `/tests/gpu/common/` and the whole `/common/hardware/` to the sparse list (the headers seen directly are `dma.h`, `gpu.h`, `hwregs.h`, `irq.h`, `counters.h`; add any the compiler asks for). None of this is `openbios/`, and the script's check stays.
- loop over the folders and copy into subfolders (`nugget/dma/`, `nugget/timers/`, `nugget/raster/`), since names such as `lines` and `timers` would otherwise collide.

<!-- checked: 132fcd1 | scripts/build-ps1-tests.sh, scripts/check-no-bios-source.sh -->

### 6. ps1-tests pictures

The archive holds a program and a `vram.png` for these eleven (names confirmed in the downloaded archive): `gpu/clipping`, `clut-cache`, `lines`, `quad`, `rectangles`, `texture-flip`, `texture-overflow`, `transparency`, `triangle`, `uv-interpolation`, `vram-to-vram-overlap`.

- **Pictures:** `triangle` and `rectangles` were opened: 1024 x 512, the whole video memory, with white stored as (248, 248, 248). So each channel is the 5-bit value times 8.
- **Console-checked: not stated.** Neither the README nor the two pictures' commit messages say where the pictures came from. Where one disagrees with a nugget console value, believe nugget and record the reason.
- **Upstream comparison:** `tools/diffvram` counts any pixel that differs, with no tolerance.
- **End:** none. Each loops on vertical sync for ever (`clut-cache` and `texture-flip` print `Done` first). Capture after a fixed number of frames.
- **Start state:** the common code fills all of video memory before drawing in the tests that call it, and textures are uploaded by the tests. No BIOS font or boot picture is used.
- **Images inside:** `rectangles` and others upload the "Lena" photograph. Fetch only, never commit, never in a screenshot.
- `lines` calls the geometry library's set-up, so coprocessor 2 control registers may need to accept writes (not confirmed).
- `mask-bit`, `gp0-e1` and `texture-flip` also print text; the first two print pass and fail lines (`pass - <name>`). Worth recording as extra cases if cheap.
- Nothing here needs a controller or disc. Only `animated-triangle` (no picture) needs 3D.

**How they run with no BIOS.** Read from PSn00bSDK (MPL-2.0) at `b0659ad`, the version the Docker image names today; the April 2021 binaries may differ.

| Call | What the stand-in must do |
|---|---|
| `syscall` 1 / 2 | critical section (already there) |
| `A0h:3Fh` printf | already there |
| `B0h:19h` | remember a 12-word block: pc, sp, fp, s0–s7, gp |
| on an interrupt | save all registers, load that block, jump there |
| `B0h:17h` | restore what was saved and return from the exception |
| `B0h:5Bh`, `C0h:0Ah`, `A0h:72h` | accept and do nothing |

Without this, `crates/ps1/src/standin.rs` stops at the first of these calls. It also needs the vertical blank interrupt. Any further call is named by Pipit's own "called BIOS function" message.

<!-- checked: 132fcd1 | crates/ps1/src/standin.rs -->

### 7. Recording results so they only improve

`tests/expectations/ps1.txt` today holds `pass`, `fail` or a count out of 1,000, higher is better (`crates/common/src/expectations.rs`).

- **nugget:** one line per case, as now. Suite per program (`dma-dma`, `timers-timers`, `raster-affine`, …).
- **A program that gives no summary** (it hangs, or calls something missing) makes `crates/ps1/tests/nugget.rs` panic, so it cannot be recorded. Proposed: add one line per program, `<suite> finishes pass|fail <reason>`, and accept a failing one with no case lines.
- **Pictures:** count pixels that differ, comparing 15-bit values (reference channel divided by 8, bit 15 ignored, since the PNG cannot hold it) over all 524,288 pixels. Add a score `Differ(n)`, written for example `d1520`, where **lower is better** and `d0` is perfect; a non-zero one needs a reason. Out-of-1,000 would hide up to about 500 wrong pixels, and pass or fail would hide all progress.
- Let the run write its picture and a difference image under `build/`, never under `docs/`.

<!-- checked: 132fcd1 | crates/common/src/expectations.rs, crates/ps1/tests/nugget.rs, tests/expectations/ps1.txt -->

### 8. Fetching ps1-tests

Extend `scripts/fetch-ps1-tests.sh` (it already runs on both CI systems): download the zip with `curl`, check the SHA-256, unpack only the named `.exe` and `vram.png` files into `tests/roms/ps1/ps1-tests/`, add `LICENSE`. Two changes go with it:

- `scripts/check-no-bios-source.sh` allows only `*.ps-exe`, `*.json.bin` and `LICENSE*` there. Name the programs `*.ps-exe` when unpacking and allow `vram.png`.
- Keep the archive's diff tool out (it is a Linux program; Pipit compares itself).

PSn00bSDK's current README says its geometry library's assembly was taken from Sony's libraries. These test programs link that SDK. They are only fetched and run, never shipped, and this should be written in their `docs/sources.md` entry.

<!-- checked: 132fcd1 | scripts/fetch-ps1-tests.sh, scripts/check-no-bios-source.sh, .github/workflows/ci.yml -->

### 9. The homemade drawing program (decided)

`scripts/lib/ps1-demo.mjs`: a few dozen machine instructions encoded by our own JavaScript, returning the bytes of a `PS-X EXE` (entry `80010000h`). No compiler, so it is the same on Windows, CI and in the web check, and nothing binary is committed.

- Draws: a cleared background, a shaded triangle, a few flat rectangles, one textured sprite from a tiny pattern it uploads itself, and one square that moves a fixed step each frame.
- Waits for vertical blank by polling the interrupt status register and acknowledging it. No BIOS, no interrupt handler (the loader leaves the interrupt mask empty).
- Waits for the graphics status to be ready before commands, so it stays correct once drawing takes time.
- One argument picks 60 Hz (NTSC) or 50 Hz (PAL); the two variants also differ in the colour of one block, so a screenshot shows which ran. The check measures pace from how far the square moved.
- Our own shapes only: no text from a font, no logos.

The same file can feed a Rust test if the engineers want one without Node: write it to `build/` first.

### 10. Demos Louis can add

| Demo | Where | Licence | Needs |
|---|---|---|---|
| `GPU/16BPP/RenderPolygon/RenderPolygon16BPP.exe` (4,096 bytes) | PeterLemon/PSX | none seen | graphics ports only: 320 x 240 NTSC, no BIOS, vertical blank or transfers, loops for ever |
| `GPU/16BPP/RenderRectangle/RenderRectangle16BPP.exe` | same | none seen | same |
| `RenderLine`, `RenderPolygonDither` (same folder pattern) | same | none seen | sources not read |
| `gpu/triangle`, `gpu/lines` | ps1-tests `build-158` | MIT | the stand-in of finding 6 |

**Name `RenderPolygon16BPP.exe` in the docs.** It needs the least, so it is the first that can work. Its source writes drawing commands without waiting, so the engine must never drop a word when its command queue is full. The author writes "I only test with a real PSX". There is no 50 Hz demo in what was read; the homemade program covers 50 Hz.

Web note: a program that calls a BIOS function Pipit does not answer stops. The web item needs a visible message for that, naming the call, as `pipit exe` does.

## Uncertainties

- Nothing was built or run. Whether Ubuntu's compiler builds the new nugget programs: run the extended script once.
- Not read: the sources of `chopping`, `f8fc`, `modes`, `timers/irq-modes/irq-modes.h`, `gpu/common/gpu-dma-harness.h`, 23 raster sources, and `ps1-tests` `benchmark`.
- Whether `ram-edge`, `rewrite2` and `edges` reach their summary without sound and video decoder, or wait for ever: the `finishes` line records which.
- Whether the 2021 binaries make other BIOS calls: the first run names them.
- Where the ps1-tests pictures came from, and which graphics chip version they show. Proposed: model the later chip, as on the SCPH-5501 the nugget values come from (inference).
- Whether PeterLemon's `.exe` header passes Pipit's loader: try the file in `pipit exe`.
- Whether one capture per ps1-tests program is stable: compare the picture at frame N and N+1 once, and record any that changes.

## Recommendations

1. **Change the item order (director):** move the video clock (line, frame and dot counting for NTSC and PAL, display mode registers, the blank signals and status bits) from "picture timing" into "memory transfers and timers". Without it, `dma` and `timers` cannot finish. Drawing cost, busy states and picture output stay where they are.
2. Transfers item: extend the build script for `dma` and `timers`; add the `finishes` line; run `dma`, `list-end-window`, `irq-modes`, `timers` first, then `edges`, `ram-edge`, `rewrite2` with their reasons.
3. Picture item: add the 28 raster programs; add the `Differ` score; extend the fetch script and the BIOS check; add the stand-in calls of finding 6 (needs the blank interrupt from recommendation 1).
4. Web item: write `scripts/lib/ps1-demo.mjs` (finding 9) and use it in `scripts/smoke-web.mjs`. The web CI job then needs no MIPS compiler.
5. Web item: "Does this game work?" (F-361, finished, not yet in the project) changes `web/src` library, app and dialogs, `docs/legal.md` and README. Start the web work after it lands, or expect to merge those files.
6. Add to `docs/sources.md`, with the code that uses each: nugget `dma`, `timers`, `gpu/raster`; ps1-tests `build-158`; PeterLemon/PSX (named demo only; move it out of "Not used as sources" wording accordingly); PSn00bSDK (read for which BIOS calls its programs make).
