# PlayStation 3D unit and phone speed check: design and acceptance criteria

Dated 2026-12-28. Written by Marginalia for card F-353, on F-350 and F-352 as built (commit `c3afbc3`). Engineers follow this document. Nothing here is built or run.

**Words used below.** "Console-checked" is what a test's authors say they measured on real consoles. "Read" facts about outside sources came through a page-reading helper that restates them: **check every number and name against the file before using it**, and where a console-checked test disagrees with this note or with psx-spx, the test wins and the note is corrected. "Choice" is a decision of this design. "Inference" is not confirmed by any source read.

## Question

How does the 3D geometry unit (GTE) plug into the processor, which free tests prove it, which free 3D demo can Louis open, and how do we measure whether an ordinary phone is fast enough?

## Answer

- The 3D unit lives **inside `pipit-mips`**, its registers inside `Cpu`, switched on by `Config::gte`. The bus loses its three coprocessor hooks. Save states, the comparison of two runs and a later translator then get it for free.
- Register delays are modelled in cycles: reads behave like a load, writes land two cycles late, and each command has a small measured table of which inputs it sees late.
- Proof: nugget `gte` (167 cases, its header says checked on an SCPH-5501), plus `read-delay` and `store-results`, and ps1-tests `gte/test-all` (1,150 checks). Both run with what the test stand-in already does.
- Demo for Louis: `08_spinningCube` of spicyjpeg's **ps1-bare-metal** (MIT). It turns by itself, uses the 3D unit and calls no BIOS. No ready-made file exists, so a script builds it and the published site offers it as a download.
- Speed: a homemade heavy scene, measured by one button on a `bench.html` page. **Over 10 ms for the slow frames (95th percentile) means a translation card.** Before the push the phone opens the page from this PC over Wi-Fi.
- No decision by the user is needed.

## 1. What is built today

| Subject | As built | What this card changes |
|---|---|---|
| Coprocessor 2 slot | `Config.cop2: bool`; `Bus::cop2_read/write/command` hooks; `crates/ps1/src/placeholders.rs::Cop2` keeps 2 x 32 words, commands do nothing | replaced by the unit, section 2 |
| Processor moves | `MFC2`, `CFC2` already behave as loads; `MTC2`, `CTC2`, `LWC2`, `SWC2`, commands and the SR bit 30 check exist (`interpreter.rs`, `cop2`) | they call the unit instead of the bus |
| Interrupt before a command | only a comment at `interpreter.rs`, `step` | built, section 2.5 |
| Time | one cycle per instruction, RAM load 6 more; `muldiv_ready` is the pattern for "wait until ready"; `Bus::deadline` ends a run | the unit adds its own ready time |
| Save states | `PIPS` version 2, `Machine { cpu, bus }`, `compare.rs` names each field | version 3 |
| Transfers and picture | ordering table (channel 6), linked lists (channel 2), software renderer behind `Renderer`, drawing times in `gpu/cost.rs` (Pipit's estimates) | nothing expected |
| Tests | `scripts/build-ps1-tests.sh` (nugget at `8c5f24f`, Ubuntu `g++-mipsel-linux-gnu`), `scripts/fetch-ps1-tests.sh` (ps1-tests `build-158`), record `tests/expectations/ps1.txt`, CI job `ps1-tests` hands files to the Rust jobs as an artifact | new programs, same machinery |
| Test stand-in | prints text, takes interrupts through `B0h:19h`/`17h`, ends on `break` | must skip a command on interrupt return, section 2.5 |
| Web | `System "ps1"`, `crates/wasm` code 3, PS1 tab, homemade program `scripts/lib/ps1-demo.mjs`, check `scripts/lib/ps1-web-check.mjs` | turning model, bench page |
| `pipit bench` | takes a cartridge ROM only; real-time factor assumes 59.73 Hz | takes a program file |

<!-- checked: c3afbc3 | crates/mips/src/lib.rs, crates/mips/src/interpreter.rs, crates/ps1/src/lib.rs, crates/ps1/src/memory.rs, crates/ps1/src/placeholders.rs, crates/ps1/src/standin.rs, crates/cli/src/main.rs, scripts/build-ps1-tests.sh, scripts/fetch-ps1-tests.sh, .github/workflows/ci.yml -->

## 2. The 3D unit

### 2.1 How it plugs in (choice)

- `crates/mips/src/gte.rs` (split into `gte/{mod,commands,divide}.rs` if it grows): `pub struct Gte`, `#[repr(C)]`, plain arrays, serde. `Cpu` gains `pub gte: Gte`.
- `Config.cop2` is renamed `gte`. False means every coprocessor 2 instruction raises "coprocessor unusable", as now. Nothing in the unit names the PlayStation.
- `Bus::cop2_read`, `cop2_write`, `cop2_command` are removed, with `placeholders::Cop2`. The unit needs no memory: `LWC2`/`SWC2` use the processor's own load and store path.
- The unit's public surface: `read(reg, control, now)`, `write(reg, control, value, lands_at)`, `command(word, now) -> cycles`, `ready_at()`. `crates/mips/tests/processor.rs` is rewritten against real registers where it watched the hooks.

**Seam between the two engineering items:** the arithmetic item builds `Gte` with `read`, `write` (immediate) and `command` (returns the cycle count from the table, but nothing waits). The connect item adds `now`/`lands_at`, pending writes, `ready_at` and the instruction wiring.

### 2.2 Registers

The command word: bit 19 `sf` (shift by 12), bits 17-18 matrix, 15-16 vector, 13-14 translation (these three for `MVMVA`), bit 10 `lm` (lower limit of IR1-3 is 0 instead of -8000h), bits 0-5 the command. Bits 20-24 are ignored.

| Data registers | Read | Write |
|---|---|---|
| 0, 2, 4 (VXY), 6 (RGBC), 12-14 (SXY), 20-23, 24-27 (MAC), 30 (LZCS) | all 32 bits | all 32 bits |
| 1, 3, 5 (VZ), 8-11 (IR0-3) | low 16, sign-extended | low 16 |
| 7 (OTZ), 16-19 (SZ) | low 16, zero-extended | low 16 |
| 15 (SXYP) | same as 14 | pushes: 13 to 12, 14 to 13, value to 14 |
| 28 (IRGB) | IR1-3 packed as 5:5:5 (as 29) | sets IR1-3 to each 5-bit field shifted left 7 |
| 29 (ORGB) | each IR >> 7, limited to 0..1Fh, packed | ignored (inference), no flags |
| 31 (LZCR) | count of leading bits equal to the top bit of LZCS, 1..32 | ignored (inference) |

| Control registers | Read | Write |
|---|---|---|
| 4, 12, 20 (last matrix element), 26 (H), 27 (DQA), 29, 30 (ZSF3, ZSF4) | low 16, **sign-extended, H too** although the command uses H unsigned | low 16 |
| 31 (FLAG) | bits 12-30, plus bit 31 = any of bits 23-30 or 13-18 (mask `7F87E000h`); bits 0-11 read 0 | bits 12-30 |
| all others (two 16-bit elements, or 32 bits) | all 32 | all 32 |

Matrices RT (0-4), LLM (8-12), LCM (16-20) are nine signed 4.12 numbers, two to a register, low half first. TR 5-7, BK 13-15, FC 21-23, OFX 24, OFY 25, H 26, DQA 27, DQB 28. nugget `gte-regio.c` asserts most of this table.

### 2.3 Commands, flags and arithmetic

| No. | Command | Cycles | No. | Command | Cycles |
|---|---|---|---|---|---|
| 01h | RTPS | 15 | 20h | NCT | 30 |
| 06h | NCLIP | 8 | 28h | SQR | 5 |
| 0Ch | OP | 6 | 29h | DCPL | 8 |
| 10h | DPCS | 8 | 2Ah | DPCT | 17 |
| 11h | INTPL | 8 | 2Dh | AVSZ3 | 5 |
| 12h | MVMVA | 8 | 2Eh | AVSZ4 | 6 |
| 13h | NCDS | 19 | 30h | RTPT | 23 |
| 14h | CDP | 13 | 3Dh | GPF | 5 |
| 16h | NCDT | 44 | 3Eh | GPL | 5 |
| 1Bh | NCCS | 17 | 3Fh | NCCT | 39 |
| 1Ch | CC | 11 | | | |
| 1Eh | NCS | 14 | | | |

The times are psx-spx's, and nugget `timing/RESULTS.md` (SCPH-1001 and 5501) measured the same 22.

**Flags.** Every command clears FLAG first. Bits: 30/29/28 MAC1/2/3 too large, 27/26/25 too small (44 bits signed); 24/23/22 IR1/2/3 limited; 21/20/19 red/green/blue limited; 18 SZ3 or OTZ limited; 17 divide overflow; 16/15 MAC0 too large/too small (32 bits signed); 14/13 SX/SY limited; 12 IR0 limited.

**Limits.** IR1-3: -8000h..7FFFh, or 0..7FFFh with `lm`. IR0: 0..1000h. SZ3, OTZ: 0..FFFFh. SX, SY: -400h..3FFh. Colours: 0..FFh.

**MAC1-3.** Compute in `i64`. **Check the 44-bit range after every addition**, in the order translation, first, second, third product, so two overflows that cancel still set both flags (nugget `gte-precision.c` header). Keep the sum sign-extended from 44 bits between additions (inference: no source read states the wrap). Then shift right by `sf*12`, arithmetic, and store the low 32 bits. All divisions by 16, 1000h, 10000h are arithmetic shifts (inference for negative values).

**Perspective transform** (`RTPS`; `RTPT` does it for V0, V1, V2):

1. `MACn = (TRn*1000h + Mn1*VX + Mn2*VY + Mn3*VZ) >> sf*12`; IR1-3 from MAC1-3 with `lm`. **Quirk:** flag 22 is judged on the full third sum `>> 12` against -8000h..7FFFh whatever `sf` and `lm` are, while IR3 itself is limited as usual.
2. Push SZ: `SZ3 = full third sum >> 12`, limited, flag 18.
3. Quotient `n` of H / SZ3 (below). `MAC0 = n*IR1 + OFX`, push `SX = MAC0 >> 16`; the same for SY with IR2 and OFY.
4. `MAC0 = n*DQA + DQB`, `IR0 = MAC0 >> 12` limited. Check MAC0 overflow at each MAC0 step.

**Divide** (the hardware's approximation; an exact division gives wrong pixels). If `H >= SZ3*2`: `n = 1FFFFh`, flag 17. Else `z` = leading zeros of the 16-bit SZ3, `n = H << z`, `d = SZ3 << z`, `u = table[(d - 7FC0h) >> 7] + 101h`, `d = (2000080h - d*u) >> 8`, `d = (80h + d*u) >> 8`, `n = min(1FFFFh, (n*d + 8000h) >> 16)`. **The 257-entry table is generated in code:** `table[i] = max(0, (40000h / (i + 100h) + 1) / 2 - 101h)`, with that formula in the comment; a test pins the first (FFh) and last (00h) entries.

**The other commands.** `C` is the colour in RGBC, `>>s` is `>> sf*12`, "push colour" puts `MACn >> 4` limited (flags 21-19) with RGBC's code byte on the three-entry colour queue and then sets IR1-3 from MAC1-3 with `lm`. "Depth(X)" is: `IR = ((FC << 12) - X) >>s`, limited to -8000h..7FFFh **ignoring `lm`**, then `MAC = (IR*IR0 + X) >>s`.

| Command | Steps |
|---|---|
| NCLIP | `MAC0 = SX0*(SY1-SY2) + SX1*(SY2-SY0) + SX2*(SY0-SY1)` |
| AVSZ3 / AVSZ4 | `MAC0 = ZSF3*(SZ1+SZ2+SZ3)` / `ZSF4*(SZ0+..+SZ3)`; `OTZ = MAC0 >> 12` limited |
| SQR | `MACn = (IRn*IRn) >>s`; IR from MAC |
| OP | with D = RT11, RT22, RT33: `MAC1 = (IR3*D2 - IR2*D3) >>s`, `MAC2 = (IR1*D3 - IR3*D1) >>s`, `MAC3 = (IR2*D1 - IR1*D2) >>s`; IR from MAC |
| MVMVA | as step 1 above with the chosen matrix, vector (V0-2 or IR) and translation (TR, BK, FC, none); IR from MAC |
| MVMVA with FC | broken on hardware: only the second and third products remain in MAC; the discarded first part (FC and first product) still sets its flags (nugget `gte-farcolor.c` decides the details) |
| MVMVA matrix 3 | rows: `(-R*10h, R*10h, IR0)`, `(RT13, RT13, RT13)`, `(RT22, RT22, RT22)` |
| "light" | `IR = (LLM * V) >>s`, then `IR = (BK*1000h + LCM * IR) >>s`, both with `lm` |
| NCS / NCT | light, push colour (V0 / V0, V1, V2) |
| NCCS / NCCT | light, `MAC = ((C*IR) << 4) >>s`, push colour |
| NCDS / NCDT | light, depth((C*IR) << 4), push colour |
| CC | second light step only, `MAC = ((C*IR) << 4) >>s`, push colour |
| CDP | second light step only, depth((C*IR) << 4), push colour |
| DCPL | depth((C*IR) << 4), push colour |
| DPCS / DPCT | depth(colour << 16), push colour; DPCT three times, each reading the oldest queue entry (RGB0) instead of RGBC |
| INTPL | depth(IR << 12), push colour |
| GPF | `MAC = (IR*IR0) >>s`, push colour |
| GPL | `MAC = ((MAC << sf*12) + IR*IR0) >>s`, push colour; the 44-bit flags apply to the sum |

The psx-spx page lists the colour commands as tagged steps, not one list each: the rows NCS and CC are inferred from the tags. nugget `gte-lighting.c` and `test-all` settle them. The 42 unnamed command numbers do something on a console and nothing is documented: **choice:** they only clear FLAG and take 1 cycle.

### 2.4 Register delays and command time

All in cycles of `cpu.clock`; in cached code one instruction is one cycle.

| Rule | Model | Source |
|---|---|---|
| `MFC2`, `CFC2` | the value reaches the register one instruction later (already so) | psx-spx; nugget `read-delay` |
| `MTC2`, `CTC2`, `LWC2` | the write **lands** 2 cycles after the writing instruction ends: with one instruction in between, `MFC2`, `CFC2`, `SWC2` still see the old value; with two they see the new one. A branch and its delay slot count | nugget `store-delay`, `store-delay-branch` (four consoles) |
| IRGB write | IR3 lands after 2 instructions, IR1 and IR2 after 3 | psx-spx; nugget `read-delay` |
| A command reading an input just written | per command and register: the command sees the write if at least **N** instructions lie between, N = 0, 1 or 2 | nugget `write-to-use/RESULTS.md` (MIT, measured on six consoles) |
| Command running | `busy until = issue + cycles`; `MFC2`, `CFC2`, `SWC2` and the next command wait for it. `MTC2`, `CTC2`, `LWC2` do not | nugget `timing/RESULTS.md` |

- **Corrected when built (`st_78778006`):** the instruction right behind a write never sees it, even when fetching that instruction takes long (`write-to-use`, column U; `read-delay`, uncached). From the second one on, the cycles count. So the unit needs the number of the instruction as well as the clock.
- A uniform "commands see writes two late" would be wrong: most inputs have N = 0, and code that writes and runs at once must then get the new value. **Transcribe the N table from `RESULTS.md` itself**, not from any summary; say so in the code. Every input it does not list has N = 0. Its own warning: an input multiplied by zero early reads as smaller than it is; use 2 for `RTPS` and `RTPT` VXY0.
- The exact off-by-one of "busy until" is not stated anywhere read. nugget `store-results` wait cases measure it with a timer: **choose the value that passes them** and say so in the comment. **Found when built:** the time counts from the end of the command, and an instruction that comes when a single cycle is left does not wait at all. All nine cases pass.
- Commands compute everything when issued. A write to an input *while* the command runs therefore does not change the result, though on a console some do (nugget `latency`). Known gap, not built.
- Pending writes are a small fixed array of (register, value, landing cycle) in `Gte`, applied lazily before any access. A command that does not see one leaves it pending. As built it has 11 places, because a write to IRGB counts as three (`gte/delays.rs` explains the number).
- As built, one delay per command and register gives 88 differences in `write-to-use`'s 1,084 letters: 71 where a console reads the parts of one register at different times, 15 where the program's scene hides a delay that its `RESULTS.md` says is there, 2 where the place in the instruction cache decides.

### 2.5 Interrupt on a command

When an interrupt is due and the instruction at `pc` is a coprocessor 2 command (`opcode & FE000000h == 4A000000h`) with the unit switched on, **the command runs, then the interrupt is raised with EPC at the command** (psx-spx). Handlers therefore skip it: a real BIOS adds 4 to EPC. **The test stand-in must do the same** (`standin.rs`: for an interrupt with `BD` clear and a command at EPC, resume at EPC + 4), or every such command runs twice. In a delay slot: the command also runs (inference). Record the same fact for the BIOS card (F-354).

### 2.6 Save states

`Gte` holds: data and control registers, pending writes, busy-until, and a command counter (`gte_commands`, statistics beside `instructions`, used by the speed measurement). It is part of `Cpu`, so it is saved; `STATE_FORMAT` becomes version 3 (version 2 has reached `main`), older states are refused with the existing message. `compare.rs` names every new field.

## 3. Tests

### 3.1 nugget (commit `8c5f24f27c648ca947f102cf0ec603de82d72a15`, MIT)

| Program (`tests/gte/…`) | Cases | Console statement | In CI |
|---|---|---|---|
| `gte` | 167 (`CESTER_TEST`, 15 source files) | `gte.c` header: expectations verified on an SCPH-5501 | **required** |
| `read-delay` | 4 | README: psx-spx statements checked on consoles | **yes** |
| `store-results` | 9 (uses counter 2) | from a hardware question, console not named | **yes** |
| `store-delay-branch` | 3 | follow-up to `store-delay`, console not named for this one | yes, if it builds unchanged |
| `write-to-use` | 271 cells, prints letters and `GWU-PASS/FAIL mismatches=N`, not cester | RESULTS: six consoles | recommended: record the mismatch count as `d<N>`; needs `-I../latency` |
| `timing`, `store-delay`, `latency*`, `math-bench` | print values, no verdict | | no |
| `unused-commands`, `gpl-overflow` | | | no (`gpl-overflow` is only a test name; MIT like the rest) |

- Add `/tests/gte/` to the sparse list in `scripts/build-ps1-tests.sh`, outputs under `nugget/gte/`. `common/hardware/` is already there; `openbios/` stays out and the check stays.
- How they report: text through `B0h:3Dh` (and formatted print), `Synthesis:` summary at the end, then `break`. The existing `check()` in `crates/ps1/tests/nugget.rs` handles this unchanged, with `finishes` lines. All case lines print after the last case, so one hang loses the program's results.
- They need no BIOS beyond the stand-in (inference from the sources read; `syscalls.h` and `cop2.h` were not read; the first run names any other call).

### 3.2 ps1-tests `gte/test-all` (release `build-158`, MIT, archive already pinned by SHA-256)

- The downloaded archive lists `gte/test-all/test-all.exe` and `gte/test-all/psx.log` (seen in its file list), and `gpu/animated-triangle/animated-triangle.exe`.
- The source on `master` prints `Assertion failed (test N):` with the differing registers, at the end `Passed tests: …`, `Failed tests: …`, `Done.`, then waits for vertical blank for ever. The repository's `psx.log` reads 1150 passed, 0 failed. That the expected values were captured on a console is **not stated** (the generator `gte-fuzz` "can be used to verify against real console").
- Calls: `printf`, critical sections, `ResetGraph`/`VSync`, which the picture programs already make (inference that it needs nothing more). It is linked with PSn00bSDK: **only fetched and run, never shipped**.
- CI: unpack it in `fetch-ps1-tests.sh` (change the `[ ! -d … ]` guard so an existing folder without it is redone), run until the text holds `Done.` or an instruction limit, and record `gte-test-all finishes pass` and `gte-test-all failed_tests d<count>` (lower is better; no new score type). The test also requires passed + failed = 1150.

### 3.3 Sources to add to `docs/sources.md`, each with the code that uses it

psx-spx `stable` at `6d7d1bc`: `geometrytransformationenginegte.md`, and the coprocessor 2 parts of `cpuspecifications.md`. nugget `tests/gte` (tests run; `write-to-use` and `store-delay` results as the source of the delay rules). ps1-tests `gte/test-all`. ps1-bare-metal (section 4). No emulator source is opened; no psx-spx text is copied.

## 4. Programs on screen

### 4.1 The free demo for Louis

| Candidate | Turns by itself | 3D unit | BIOS calls | Licence | Verdict |
|---|---|---|---|---|---|
| [spicyjpeg/ps1-bare-metal](https://github.com/spicyjpeg/ps1-bare-metal) `src/08_spinningCube` at `8acb8d09e98b216e9a2e8d78d390f5c2da16b9a9` | yes | yes (`RTPT`, `NCLIP`, `RTPS`, `AVSZ4`, `MVMVA`) | none found | MIT, "Copyright (c) 2023 spicyjpeg" (its vendored printf MIT, arith64 public domain) | **chosen**; no ready-made file |
| ps1-tests `gpu/animated-triangle` | yes (one triangle) | yes (`RTPS`) | the SDK's | MIT, linked with PSn00bSDK | second check in CI; not a "model" |
| PeterLemon `Cube` | no, needs a controller | no | yes | none | no |
| PSn00bSDK `examples/graphics/gte` | yes | yes | the SDK's | none named on the file; no ready file found | no |

- It polls the vertical blank bit, masks that interrupt, uses the ordering table (channel 6), linked lists (channel 2), two frame buffers and `I_STAT`: all built.
- **Build** (`scripts/build-ps1-demo.sh`, Linux or WSL, same compiler package as nugget): check out the pinned commit outside the project; compile `src/08_spinningCube/main.c`, `src/common/{gpu,trig}.c` and the `c` library (`src/libc/{clz.s,crt0.c,cxxsupport.cpp,malloc.c,setjmp.s,stdio.c,string.c,string.s}`, `src/ps1/kernel.s`, `src/vendor/{arith64.c,printf.c}`) with the flags of `cmake/setup.cmake`, linker script `cmake/executable.ld`, then `python3 tools/convertExecutable.py` (standard library only). Do not use their CMake: it asks for 3.30, Ubuntu 24.04 has an older one. Output `tests/roms/ps1/demo/spinning-cube.ps-exe` and `LICENSE-ps1-bare-metal`.
- **Not tried:** their README says distribution toolchains "generally work" but are not recommended. If Ubuntu's fails, try `-msoft-float` first (their advice); if it still fails, say so on the card before changing demo.
- **How Louis gets it (choice):** the licence allows redistribution, so the deploy workflow builds it and publishes `demos/spinning-cube.psexe` with the licence beside it, as a download on the site, not part of the app and not precached. Add `/demos/` to Workbox's `navigateFallbackDenylist`, or an installed app answers that address with itself. Before the push it sits in the bench folder of section 5.

### 4.2 The homemade turning model

`scripts/lib/ps1-cube.mjs`: our own program, hand-assembled like `ps1-demo.mjs` (move its `Assembler` into a shared file and add the coprocessor instructions), no compiler, same bytes everywhere.

- A solid of our own making (a cut gem of about 20 lit, coloured faces, say; **not** a copy of the demo), turning a fixed step per frame by a sine table the script computes.
- Uses `CTC2` matrices, `LWC2`, `RTPT`, `NCLIP`, `AVSZ3`, `NCCS`, `SWC2`/`MFC2`, the ordering table and a linked list. Vertical blank by polling, no BIOS, no interrupts.
- `stopAfter: n` as in `ps1-demo.mjs`, so the web check gets an exact frame: the picture at two moments differs, and the picture after n frames matches a recorded hash. 60 Hz only.
- It is the only program in screenshots.

## 5. Speed measurement

### 5.1 The heavy scene

`scripts/lib/ps1-scene.mjs`, from the same assembler, deterministic, no controller, no BIOS. **Floors per video frame** (averaged over the measured frames; 60 Hz NTSC; a picture may take two video frames):

| Measure | At least |
|---|---|
| processor instructions | 300,000 (of at most about 566,000 cycles) |
| 3D unit commands | 2,000 |
| triangles drawn | 700 |
| pixels covered | 150,000, textured, shaded, part of them blended |

Many turning lit objects through `RTPT`, `NCLIP`, `AVSZ3`, `NCDT`/`NCCT`; the rest of the frame is filled with ordinary cached arithmetic and loads, **not** a polling loop. The floors are a choice meant to stand for a busy 3D game, not measured from one. Counts come from `cpu.instructions`, `gte_commands` and a counting `Renderer`; if the scene cannot reach a floor within the console's own time budget, report the figures reached and why, do not silently lower them.

### 5.2 What is timed

For each video frame, in a web worker, with the release WebAssembly: `performance.now()` around **one `run_frame()` plus copying the picture out of WebAssembly memory**. That is processor, 3D unit, transfers, software drawing and picture conversion. Not included: showing the picture on the canvas, message passing, sound (there is none). Say this on the page.

- Warm-up 120 frames, then **600 frames**, two ways in one button press: **flat out** (no pacing) and **paced** at 59.83 per second. Paced is there because a phone may lower its clock when it idles between frames.
- Per way: median, 95th percentile ("slow frame"), worst, and mean (total time / 600; exact even where the browser's clock is coarse, which on some phones is 1 ms).
- **Split:** a third pass, flat out, with a `Renderer` that draws nothing: processor and 3D unit = that mean; software picture = the difference. Timing is unchanged, since drawing cost is modelled before the renderer. So nothing is timed inside a frame.
- The page also shows: scene name and version, the Pipit build version, `navigator.userAgent`, `userAgentData` model where present, `hardwareConcurrency`, date, and the counts of 5.1.
- **The page must work over plain `http` on a phone:** no service worker, `crypto.subtle`, audio worklet or clipboard API may be required. Show the result in a selectable text box; "Copy" tries the clipboard and falls back to selecting the text.

### 5.3 PC

`pipit bench <file.ps-exe>` runs warm-up and frames natively and prints the same counts and figures, using the program's own frame rate (the 59.73 stays for cartridges). The scene file is written by `node scripts/ps1-scene.mjs <out>`. **Repeatable** means: three runs in a row on this PC, means within 10% of each other, in native and in the browser. PC figures are a reference, never the phone answer.

**Reference, 2026-12-28**, Intel Core Ultra 7 270K Plus, Windows 11, scene version 1 (a frame: 312,270 instructions, 4,452 3D commands, 747 triangles, 153,767 pixels), three runs:

| | Means | Slow frames (95th percentile) |
|---|---|---|
| native | 2.62, 2.61, 2.61 ms | 2.68, 2.68, 2.68 ms |
| headless Chrome 160, flat out | 3.35, 3.40, 3.48 ms | 3.50, 3.50, 3.60 ms |
| headless Chrome 160, paced | 3.44, 3.56, 3.49 ms | 3.60, 3.70, 3.60 ms |

This processor has two kinds of core, and Windows moves the program between them: about 2.6 ms a frame on one, 3.9 ms on the other, so free runs differed by up to 20%. These runs were kept on the fast cores (affinity mask `C01C03`).

### 5.4 The phone, before anything is pushed

- `bench.html` is a second page of the web build (so it is on the site after the push too).
- `node scripts/phone-bench.mjs` copies the built page, the demo and a tiny dependency-free Node file server into `build/phone-speed-check/` with a `start.cmd` that prints the address. Louis double-clicks it, clicks **Allow** if Windows asks about the network, and types the address on a phone on the same Wi-Fi. The folder stays until the record is made.
- Only the speed page works this way. The app opens too, but cannot add a program over plain `http` (`crypto.subtle` is missing there), so the demo cannot be tried on the phone before the push.
- If the phone cannot reach the PC (some routers isolate devices), the fallback is the published page after the push; the record then waits for it.
- Three runs, phone not in battery saver, not charging-hot, screen on, the page in front.

### 5.5 The 10 ms rule

A "frame" is one video frame (16.7 ms of console time). For each run take the **larger of the two 95th percentiles** (flat out, paced); of the three runs take the **middle one**. Over 10.0 ms: create the translation card (WebAssembly, compared with the interpreter through `crates/ps1/src/compare.rs`), link it to G-47, add it to what F-355 waits for. 10.0 ms or less: create nothing. Record median, slow frame, mean, the split, phone, browser, scene, date, as reported. It is one phone and one scene, not all phones.

## 6. Acceptance criteria

All code items: `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace --release`, wasm builds of `pipit-ps1` and `pipit-wasm`, recorded results no worse, GBC, GBA and DS tests unchanged, `scripts/check-no-bios-source.sh`, sources in `docs/sources.md`. (The card's "one build" rule decides who runs them when.)

**`st_fae32b76` arithmetic**
1. `Gte` in `pipit-mips`; no bus, PlayStation or GPU name in it; `Config.gte` false still raises "coprocessor unusable".
2. Unit tests for each of the 22 commands and each special register of 2.2, expected values computed by hand or taken from nugget, origin in a comment. Include: two 44-bit overflows that cancel, divide at `H = 2*SZ3` and `2*SZ3 - 1`, the `sf=0` IR3 flag, far-colour `MVMVA`, matrix 3, `lm`.
3. The divide table is generated in code; no other unexplained constant.

**`st_78778006` connect and prove**
1. Wiring, delays and waits of 2.4, interrupt rule and stand-in skip of 2.5, each with a test written as a few opcodes (writes read after 0, 1, 2 instructions, across a branch; a command with an N = 0, 1 and 2 input; a wait; an interrupt in front of a command runs it once).
2. A state saved with a write pending and a command running continues with the same `state_hash()` as the run that never stopped; version 2 states are refused.
3. CI runs `gte`, `read-delay`, `store-results` and `test-all` with recorded lines; aim: all pass, `d0`; every failure has a reason. `load-delay` still 8 of 8. The missing-file-fails rule covers them.
4. No bus coprocessor hooks or `Cop2` placeholder left.

**`st_801287be` models on screen**
1. `ps1-cube.mjs` and `build-ps1-demo.sh` as in section 4; both programs draw through `pipit exe --screenshot` and in the web app, on a desktop and a phone-sized window.
2. The web check adds the cube: picture changes, and the picture after a fixed frame count matches the recorded hash; headless Chrome muted.
3. CI runs the demo and `animated-triangle` natively for 120 frames: no stop, picture changes.
4. Deploy publishes `demos/spinning-cube.psexe` with its licence, outside the precache and the navigation fallback. Screenshots show only the homemade model.

**`st_91368f23` speed measurement**
1. Sections 5.1-5.4; a test or check asserts the floors of 5.1.
2. `bench.html` runs in headless Chrome over an `http` address that is not `localhost`, so the insecure-context limits are really tried.
3. Three PC runs agree within 10%; figures in the item's result with the phone steps in plain words.

**`st_d7fa4ce1` phone check:** as in 5.4 and 5.5.

**`st_5b6bd577` docs:** say what section 5.2 leaves out; give the demo's address on the site and its licence.

**`st_9cb1c35a` review:** against sections 2-5; check the N table against `RESULTS.md` itself.

## Uncertainties

- Nothing was built or run. Whether Ubuntu's compiler builds ps1-bare-metal and nugget `gte`: run the scripts once.
- 44-bit wrap between additions, rounding of negative shifts, NCS and CC step lists, the far-colour flags, ORGB/LZCR writes: inferences; `gte` and `test-all` settle most.
- Command busy off-by-one: `store-results`.
- Whether the `write-to-use` table (build `48faf1f9`) matches the pinned commit's program.
- `test-all` `build-158` may differ from the `master` source and log read here.
- Whether Louis's router lets the phone reach the PC.
- Flat-out and paced timing may both differ from real play on the canvas; the measurement leaves presentation out.
- `D:\Brainstorm\sources` was read: `pipit-ps1-foundation.md` sections 4 and 6 (model register delays; Digimon World and Tekken 2 break without them; stage 3 is proven by nugget `gte` and `test-all`) and `pipit-ps2-browser.md` (10 ms on a mid-range phone, otherwise build the translator now). Both are another agent's research, nothing in them decided by Louis; the card itself sets the 10 ms rule.

## Recommendations

1. Engineers: take the four code items in card order with section 6 as the checklist.
2. Arithmetic engineer: open nugget `gte-regio.c`, `gte-precision.c`, `gte-farcolor.c` before writing; they are MIT and settle what psx-spx leaves open.
3. Director: after the push, add the two human checks of the card's WAITS note.
4. BIOS card (F-354): add the fact "an interrupt in front of a coprocessor 2 command: skip the command on return".
