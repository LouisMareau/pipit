# Sources

These are the outside sources Pipit learns from, and what it takes from each. Some are not plain public documentation, and they are marked.

**The rule: a source is added to this page in the same change as the code that uses it, and the reviewer checks that it was.**

## How to read this page

- `unknown` means it was looked for and could not be established. It is never guessed.
- "Read" is the date the source's page was read for this list.
- "First named in the repository" is the date and commit where the name first appears in the project's history. It does not prove when the source was first read. "Not looked up" means the history was not searched.
- The pages were read through research agents. The notes behind each entry, with what could not be confirmed, are in [research/sources-inventory.md](research/sources-inventory.md).
- The page covers the emulator cores, their tests and their scripts. It does not list the libraries the apps are built with, or the pages cited by research on the desktop app.
- Nothing here is a legal conclusion. See also [legal.md](legal.md).

## Documentation used by the current cores

### GBATEK

- **Link:** <https://problemkaputt.de/gbatek.htm>
- **Maker:** Martin Korth (nocash), as its [About this document](https://problemkaputt.de/gbatek-about-this-document.htm) page says
- **Licence:** `unknown` (none stated on that page or in the part read, about 40,000 of 907,000 characters)
- **Read:** 2026-12-26
- **First named in the repository:** 2026-10-07 (`2d0b4d5`)
- **Learned:** GBA and DS register layouts, timings, memory maps, cartridge, save and clock formats, and what the BIOS functions do
- **Public:** openly served on the site that names Korth as its author. Where its facts come from is not stated in the part read.

### ARM7TDMI manual

- **Link:** <https://support.arm.com/documentation/ddi0029/latest/>
- **Maker:** ARM
- **Licence:** `unknown`
- **Read:** 2026-12-26
- **First named in the repository:** 2026-10-07 (`2d0b4d5`), as "data sheet"
- **Learned:** instruction encodings and behaviour, including the return from an interrupt
- **Public:** served by ARM's own documentation site
- **Open point:** the page is titled "Technical Reference Manual", revision 3; the code cites a "data sheet". Whether they are the same is `unknown`, as is the date.

### ARM946E-S Technical Reference Manual r1p1

- **Link:** <https://support.arm.com/documentation/ddi0201/latest/>
- **Maker:** ARM
- **Licence:** `unknown`
- **Read:** 2026-12-26
- **First named in the repository:** 2026-10-12 (`0c4fbed`)
- **Learned:** the DS's main processor. The code names the processor, not the manual or a chapter.
- **Public:** served by ARM's own documentation site

### ARM procedure call standard

- **Link:** `unknown`
- **Maker:** ARM, going by the name
- **Licence:** `unknown`
- **Read:** not read
- **First named in the repository:** 2026-12-26 (`309d450`)
- **Learned:** which registers an interrupt handler may change (`crates/gba/src/bios/mod.rs`)
- **Public:** not established. The document has not been identified.

### Pan Docs

- **Link:** <https://gbdev.io/pandocs/>
- **Maker:** the gbdev community
- **Licence:** CC0, as the page states
- **Read:** 2026-12-26 (version `728441a`)
- **First named in the repository:** 2026-10-10 (`fb1f26b`)
- **Learned:** Game Boy and Game Boy Color processor, sound, video, cartridge chips, timers, serial port and buttons
- **Public:** a community project with an open repository

## Used by the PlayStation core

`crates/mips` (the processor) and `crates/ps1` (the console around it) are written from these. Where they disagree, results measured on consoles come first, then psx-spx, then IDT; the cases are listed in [research/ps1-core-design.md](research/ps1-core-design.md). All were read on 2026-12-27. The change that added these two crates is the first to use them.

### IDT MIPS Microprocessor Family Software Developer's Guide

- **Link:** <https://www.renesas.com/en/document/mas/idt-mips-software-developers-guide-vol-1>
- **Maker:** IDT, now part of Renesas, on whose own site it was confirmed. Dated September 2000. SHA-256 of the file read: `9fb655b40b4c340a341a406217c7a4afd0a84039b0ed743e5e4ddfcdc7ee5bee`
- **Licence:** copyright IDT, none granted: facts only
- **Learned:** the system registers, exceptions, cache isolation and the state after a reset. It describes IDT's own processors, not Sony's.
- **Public:** openly served by the maker

### IDT instruction reference

- **Link:** <https://www.renesas.com/en/document/mas/idt-assembler-software-reference-guide-vol-2>
- **Maker:** IDT, now part of Renesas. Version 3.0, December 1998. SHA-256 of the file read: `124b082bf981ba77a176db9fb1c88182b869e9ddedd7863028494520b7482892`
- **Licence:** copyright IDT, none granted: facts only
- **Learned:** what each instruction does, and the MIPS I encodings (table 3.2)
- **Public:** openly served by the maker

### psx-spx, `stable` branch

- **Link:** <https://github.com/psx-spx/psx-spx.github.io/blob/stable/docs/README.md> (site: <https://psx-spx.consoledev.net>), read at commit `6d7d1bc106a7e0b616b0330fe58401ab1ba57f0f` of 2026-10-08
- **Maker:** the psx-spx group; its text is an edition of Martin "nocash" Korth's PlayStation specifications
- **Licence:** none. Its README says the rights to republish the original were never properly obtained. No licence file was seen, though the file list read was cut short.
- **Learned:** delays, exception codes and vectors, system registers, multiply and divide times, and the instruction cache with its control register, from the pages on the CPU, the memory map and memory control. For the console around it: which registers exist and how wide a store to them is, the interrupt controller, and the header of a program file, from the pages on the I/O map, interrupts, unpredictable things and CD-ROM file formats. For transfers, counters and the screen clock: the DMA registers, transfer modes and cycles per word (`dmachannels.md`), the counters' modes, clocks and gates (`timers.md`), and the video clocks, lines per field, dot widths, display settings, status bits and the length of each command (`graphicsprocessingunitgpu.md`). For drawing, from the same page: what each command draws, texture pages, windows and colour tables, blending, the dither table, the mask bit, and copies to, from and inside video memory. For the timing and the shown picture, from the same page: the queue of 16 words, when each ready bit is on, the size and place of the picture in each mode, 24-bit pixels and the field rates. It states no drawing times: those in `crates/ps1/src/gpu/cost.rs` are Pipit's own estimates. From `kernelbios.md`: the two calls with which a program takes interrupts (`B0h:19h`, `B0h:17h`). Facts, restated in Pipit's own words. **Never its text.** Anything important is to be confirmed on a console.
- **For the controller port, the digital pad and memory cards** (`crates/ps1/src/sio.rs` and `card.rs`): only what the numbered facts named in the next point say. The pages were not opened again.
- **Also used for:** the [BIOS facts on start-up and ordinary calls](ps1-bios/facts-calls.md), from `kernelbios.md` and `cdromfileformats.md`, and the [BIOS facts on interrupts, events, threads and timers](ps1-bios/facts-events.md), from `kernelbios.md`, `interrupts.md` and `timers.md`, and the [BIOS facts on the controller port and memory cards](ps1-bios/facts-pad-card.md), from `controllersandmemorycards.md`, `serialinterfacessio.md` and `kernelbios.md`, read on 2026-12-27 through a page-fetching tool.
- **Also used for:** the geometry coprocessor in `crates/mips/src/gte.rs`, from `geometrytransformationenginegte.md`: its registers and their odd forms, the steps, limits, flags and cycles of each command, and the formula of the division table. Read on 2026-12-28 for the [design](research/ps1-3d-design.md); the code is written from that design, not from the page. From `cpuspecifications.md`: that a command still runs when an interrupt comes in front of it.
- **For the web app and Pipit's own programs** (`web/src/features/`, `scripts/lib/ps1-*.mjs`), read again on 2026-12-29 at the same commit: the size of the BIOS memory (`memorymap.md`), the graphics registers, commands and pixel formats (`graphicsprocessingunitgpu.md`), where the four round buttons sit, and that `.mcr` and `.mcd` files are plain card images (`controllersandmemorycards.md`)
- **Will also be used for:** the rest of the console, under the same rule
- **Public:** openly published. Its README also says that much of it was taken or reworded from material Sony kept confidential, and warns that work built on it cannot claim to be free of that origin.

### nugget, processor tests

- **Link:** <https://github.com/pcsx-redux/nugget/tree/8c5f24f27c648ca947f102cf0ec603de82d72a15/tests/cpu>
- **Maker:** PCSX-Redux authors
- **Licence:** MIT
- **Learned, measured on four or five console models:** which status bits exist and which coprocessor uses are refused (`cop0-sr`), what isolated stores do to a cache tag (`bcc-store`) and to a code word (`isc-bus`), and the address a data bus error reports, which addresses answer, how RAM repeats, and what the control registers hold after start-up (`bus-boundary`). Measured on two: writing HI or LO stops a running multiplication (`mult-timing`)
- **Learned from what the tests expect:** nested delay slots (`cpu`), coprocessor branches (`cop-branch`), cache fills and shared lines (`icache`), the gaps between devices (`io-map`), and how a test prints, reports and ends, with the few BIOS calls it makes (`crates/ps1/src/standin.rs` and `report.rs`)
- **Used for:** `pipit exe` runs its programs `cpu`, `load-delay` and `icache`. `scripts/build-ps1-tests.sh` builds them outside the project, with the test framework [libcester](https://github.com/pcsx-redux/libcester) (MIT) that nugget pins at `1875a92cb29822999642dfb7bfd881eb1247999a`. `crates/ps1/tests/nugget.rs` checks every case. None of it is in the repository.
- **Not taken:** any code. The repository's `openbios/` folder was not opened.
- **Public:** an open repository

### nugget, geometry tests

- **Link:** <https://github.com/pcsx-redux/nugget/tree/8c5f24f27c648ca947f102cf0ec603de82d72a15/tests/gte>
- **Maker:** PCSX-Redux authors
- **Licence:** MIT
- **Read:** 2026-12-28, for the [design](research/ps1-3d-design.md)
- **Learned:** that every addition is checked against 44 bits (`gte-precision.c`), what the far colour does in `MVMVA` (`gte-farcolor.c`), how registers read back (`gte-regio.c`), and, measured on two consoles, the cycles of each command and what waits for it (`timing`). For `crates/mips/src/gte/delays.rs`: when a write can be read back (`store-delay`, four consoles), which inputs a command needs earlier (the table in `write-to-use/RESULTS.md`, six consoles, whose numbers are restated in code), the delay of the colour register (`read-delay`), and that nothing waits for a last single cycle (`store-results`). The header of `gte.c` says its expectations were checked on a model SCPH-5501.
- **Used for:** `scripts/build-ps1-tests.sh` builds `gte`, `read-delay`, `store-delay-branch`, `store-results` and `write-to-use`, and `crates/ps1/tests/nugget.rs` checks every case against `tests/expectations/ps1.txt`. The other programs were only read. None of it is in the repository.
- **Not taken:** any code
- **Public:** an open repository

### nugget, transfer and timer tests

- **Link:** <https://github.com/pcsx-redux/nugget/tree/8c5f24f27c648ca947f102cf0ec603de82d72a15/tests/dma> and [`tests/timers`](https://github.com/pcsx-redux/nugget/tree/8c5f24f27c648ca947f102cf0ec603de82d72a15/tests/timers)
- **Maker:** PCSX-Redux authors
- **Licence:** MIT
- **Read:** 2026-12-27
- **Learned, measured on consoles:** when the DMA interrupt flags are set, what forcing, pausing and stopping a transfer does, and lengths of 0 (`edges`); what happens at the end of memory (`ram-edge`); the end of a list with a larger memory window (`list-end-window`); which channel goes first among equals (`arbitration`); the time of a long burst (`priority`); when a counter interrupts, what writes to it do and how blanking gates it (`irq-modes`); the reset at the target and the length of a screen line, 3412.5 video cycles in NTSC mode where psx-spx says 3413 (`timers`)
- **Used for:** `scripts/build-ps1-tests.sh` builds `dma`, `list-end-window`, `rewrite2`, `ram-edge`, `edges`, `timers` and `irq-modes`, and `crates/ps1/tests/nugget.rs` checks every case against `tests/expectations/ps1.txt`, with the reason for each that fails. `arbitration` and `priority` were only read. None of it is in the repository.
- **Not taken:** any code
- **Public:** an open repository

### nugget, drawing tests

- **Link:** <https://github.com/pcsx-redux/nugget/tree/8c5f24f27c648ca947f102cf0ec603de82d72a15/tests/gpu/raster>
- **Maker:** PCSX-Redux authors
- **Licence:** MIT
- **Read:** 2026-12-27
- **Learned, measured on consoles, mostly model SCPH-5501:** which pixels a triangle, a line and a rectangle cover; how colours and texture coordinates change across them and how they are rounded; which edges are too long; how coordinates repeat and meet the drawing area (`cull-disambiguation`); that dithering comes before blending (`dither-semi`)
- **Used for:** `scripts/build-ps1-tests.sh` builds all 28 programs, and `crates/ps1/tests/nugget.rs` checks every case. None of it is in the repository.
- **Not taken:** any code
- **Public:** an open repository

### nugget, controller port and BIOS tests

- **Link:** <https://github.com/pcsx-redux/nugget/tree/8c5f24f27c648ca947f102cf0ec603de82d72a15/tests/sio> and [`tests/bios`](https://github.com/pcsx-redux/nugget/tree/8c5f24f27c648ca947f102cf0ec603de82d72a15/tests/bios)
- **Maker:** PCSX-Redux authors
- **Licence:** MIT
- **Read:** not read, on purpose: only the names of the programs were listed, on 2026-12-28 ([why](ps1-bios/building.md#test-programs))
- **Used for:** `scripts/build-ps1-tests.sh` builds twelve programs of `tests/sio` and eighteen of `tests/bios`: those that need no disc, start screen or emulator script, and no file of nugget's own BIOS. Some are built with nugget's `psyqo` library (MIT) and with [EASTL](https://github.com/electronicarts/EASTL) and [EABase](https://github.com/electronicarts/EABase) (Electronic Arts, BSD 3-Clause), as nugget holds them. `crates/ps1/tests/nugget.rs` runs all thirty. None of it is in the repository.
- **Not taken:** any code
- **Public:** an open repository

### ps1-tests, drawing programs

- **Link:** <https://github.com/JaCzekanski/ps1-tests/releases/tag/build-158>. SHA-256 of the archive: `5de0e82854c1a511697a7ade381c2d778ec4b2fff4a7d7ac79e8098c35eb859b`
- **Maker:** Jakub Czekański
- **Licence:** MIT, for the tests themselves. The programs are linked with PSn00bSDK, whose README says that the code of its geometry library was taken from Sony's libraries. So they are only fetched and run, never committed, bundled or shipped.
- **Read:** 2026-12-27
- **Used for:** `scripts/fetch-ps1-tests.sh` downloads eleven programs from `gpu/`, each with a picture of all of video memory, and `crates/ps1/tests/pictures.rs` counts the pixels that differ. The photo in `rectangles` is not Pipit's to show: no picture is committed or used as a screenshot.
- **Learned from the pictures:** a copy inside video memory reads a row before it writes it (`vram-to-vram-overlap`), a rectangle turned left to right starts at the right texel of a pair (`texture-flip`), and colours along a line are rounded to the nearest (`lines`)
- **Results from real hardware:** not stated. Where a picture and nugget disagree, nugget counts.
- **Public:** an open repository

### ps1-tests, geometry program

- **Link:** `gte/test-all` in the archive of [ps1-tests, drawing programs](#ps1-tests-drawing-programs), with the same maker, licence and rule: linked with PSn00bSDK, so only run, never committed, bundled or shipped
- **Read:** 2026-12-28
- **Used for:** its 1,150 cases, 50 for the registers and 50 for each of the 22 commands, were read out of the program by a throwaway tool and compared with `crates/mips/src/gte.rs`. All agreed, FLAG included. `scripts/fetch-ps1-tests.sh` also downloads the program itself, and `crates/ps1/tests/geometry.rs` runs it in the whole console and records how many cases fail. No case is in the repository.
- **Results from real hardware:** not stated
- **Public:** an open repository

### PSn00bSDK

- **Link:** <https://github.com/Lameguy64/PSn00bSDK>, at commit `b0659ad`
- **Maker:** Lameguy64 and contributors
- **Licence:** MPL-2.0. Its README says that the code of its geometry library was taken from Sony's libraries; that part was not read.
- **Read:** 2026-12-27
- **Learned:** which BIOS calls the start of a program makes, for the stand-in in `crates/ps1/src/standin.rs`
- **Not taken:** any code
- **Public:** an open repository

### ps1-tests, turning triangle

- **Link:** `gpu/animated-triangle` in the archive of [ps1-tests, drawing programs](#ps1-tests-drawing-programs), with the same maker, licence and rule: linked with PSn00bSDK, so only run, never committed, bundled or shipped
- **Read:** 2026-12-28 (run only; its source was not read)
- **Used for:** `scripts/fetch-ps1-tests.sh` downloads it, and `crates/ps1/tests/models.rs` checks that it runs for 120 frames and that its picture changes
- **Results from real hardware:** not stated
- **Public:** an open repository

### ps1-bare-metal, spinning cube

- **Link:** <https://github.com/spicyjpeg/ps1-bare-metal/tree/8acb8d09e98b216e9a2e8d78d390f5c2da16b9a9/src/08_spinningCube>
- **Maker:** spicyjpeg
- **Licence:** MIT, "Copyright (c) 2023 spicyjpeg". It contains [printf](https://github.com/mpaland/printf) by Marco Paland (MIT) and arith64 (public domain).
- **Read:** 2026-12-28: the example, its linker script, its compiler flags and the options of its converter
- **Used for:** the free 3D demo. `scripts/build-ps1-demo.sh` builds it, unchanged, outside the project; `crates/ps1/tests/models.rs` runs it for 120 frames. The deploy workflow publishes it with its licences as a download beside the web app, `demos/spinning-cube.psexe`. It is not in the repository, not part of the app and not in a screenshot.
- **Learned:** nothing for Pipit's own code. Pipit's own turning model (`scripts/lib/ps1-cube.mjs`) is another shape, written from psx-spx.
- **Not taken:** any code. The compiler flags are repeated in the build script.
- **Results from real hardware:** not stated
- **Public:** an open repository

### PeterLemon/PSX, one demo

- **Link:** <https://github.com/PeterLemon/PSX/tree/6d20c132aba02cf387ed2224993ce9ee9a48e620/GPU/16BPP/RenderPolygon>
- **Maker:** Peter Lemon
- **Licence:** none seen (the file listing that was read was cut short)
- **Read:** 2026-12-27
- **Used for:** [getting-started.md](getting-started.md#playstation-add-a-program-and-watch-it-draw) names `RenderPolygon16BPP.exe` as a demo a user can get and add by hand. It is never committed, bundled or fetched by a script, and Pipit has not run it.
- **Learned:** the demo draws through the graphics ports only, and writes commands without waiting
- **Not taken:** any code
- **Results from real hardware:** its author writes that they test on a real console only
- **Public:** an open repository

### SingleStepTests r3000

- **Link:** <https://github.com/SingleStepTests/r3000/tree/51e227447d0b93882a8f13c87c6cee72819efdd3>
- **Maker:** SingleStepTests
- **Licence:** MIT
- **Used for:** a cross-check, downloaded by `scripts/fetch-ps1-tests.sh` and run by `crates/mips/tests/r3000.rs`: 1,000 cases for each of 55 instructions. **Not measured on a console:** they were generated from the ares emulator. 5,468 of them are exceptions, although its README says there are none.
- **Learned:** what the undocumented values of the `rt` field do in the "branch on less than zero" group
- **Public:** an open repository

## Compared against by the PlayStation checker

Nothing is taken from these. Only [the two checkers](ps1-bios/checking.md) read their source, on 2026-12-29, to answer whether Pipit's code is too similar. The copies were downloaded outside the project and are never shipped; whoever describes or writes Pipit's BIOS does not read them. Licences marked "unconfirmed" come from an earlier project note and were not read from the projects themselves.

| Project | Version compared | Licence |
|---------|------------------|---------|
| [OpenBIOS](https://github.com/pcsx-redux/nugget/blob/main/openbios/README.md), in nugget. Its README says it was rewritten from reverse engineering a dump of a retail BIOS. | nugget `8ef38900f8a4e1b717d082f67cc7c7f6711c4bca`, as recorded | MIT for the repository; the OpenBIOS README has no licence section |
| PCSX-Redux | `94515442160b9c9415f5dda1a146a3f79e65c171` | GPL-2.0, unconfirmed |
| Mednafen, and Beetle PSX | 1.32.1, and `1f313ad6c72f971ce76676c34e273a29b5d74443` | GPL-2.0, unconfirmed |
| DuckStation | `562fce1068c47c074f3523b4fd4cbd9a0a26cf37` in the first check, `cd07dfb12f76de5ffb3d6f8f4b7f1a4adea7badb` in the second, as [recorded](provenance/ps1-checks.md) | CC BY-NC-ND 4.0, some files PolyForm Strict, unconfirmed |

## Test programs

`scripts/fetch-test-roms.sh` downloads these on request into `tests/roms/`. None is part of the repository. Each is public in the sense that its maker serves it openly from a repository or release page. All were read on 2026-12-26.

| Source | Maker | Licence | What it checks, or where Pipit uses it | Results from real hardware |
|--------|-------|---------|----------------------------------------|----------------------------|
| [gba-tests](https://github.com/jsmolka/gba-tests) | jsmolka | MIT | GBA processor, memory, video, saves | not stated |
| [FuzzARM](https://github.com/DenSinH/FuzzARM) | DenSinH | GPL-3.0 | GBA processor instructions | not stated |
| [armwrestler-gba-fixed](https://github.com/destoer/armwrestler-gba-fixed) | destoer (author of the original not named) | none stated | GBA processor | not stated |
| [gb-test-roms](https://github.com/retrio/gb-test-roms) (Blargg's tests) | Blargg; repository by retrio | none stated | Game Boy processor and timing | not stated |
| [dmg-acid2](https://github.com/mattcurrie/dmg-acid2) v1.0 | mattcurrie | MIT | Game Boy video | compares with a photo from a real console |
| [cgb-acid2](https://github.com/mattcurrie/cgb-acid2) v1.1 | mattcurrie | MIT | Game Boy Color video | compares with a photo from a real device |
| [Mooneye test suite](https://github.com/Gekkio/mooneye-test-suite), build `mts-20260714-0944-31510e1` | Joonas Javanainen (Gekkio) | MIT | Game Boy behaviour | yes, run by hand on real consoles |
| [rockwrestler](https://github.com/RockPolish/rockwrestler) | RockPolish | none stated | DS processors and hardware | not stated |
| [WordleDS](https://github.com/Epicpkmn11/WordleDS) v3.2.3 | Epicpkmn11 (Pk11) | GPL-3.0 | DS 2D video and touch | not stated |
| [GodMode9i](https://github.com/DS-Homebrew/GodMode9i) v3.10.0 | DS-Homebrew, main developer RocketRobz | GPL-3.0 | DS console text and file browser. Its v3.10.0 release notes mention adding a dev DSi blowfish key; the program is only downloaded on request and is not in the repository. | not stated |
| [Nitro Engine examples](https://github.com/AntonioND/nitro-engine) v0.13.0 | AntonioND | examples CC0-1.0, library MIT | DS 3D video | not stated |

Release and commit dates are `unknown`: the pages read gave no year. When each was first named in the repository: not looked up.

## Not plain public documentation

These are other programs' behaviour or code, or have no named origin. They are listed apart so that nobody mistakes them for documentation.

### mGBA

- **Link:** <https://github.com/mgba-emu/mgba> (site: <https://mgba.io/>)
- **Maker:** Vicki Pfau
- **Licence:** MPL-2.0
- **Read:** 2026-12-26
- **First named in the repository:** 2026-10-07 (`2d0b4d5`)
- **Learned:** [architecture.md](architecture.md) says that where documentation is ambiguous, Pipit follows mGBA's behaviour. No code cites it. Whether any of its source code was read or copied is `unknown`.
- **Public:** an open-source project

### `librfu`, the Wireless Adapter driver inside games

- **Link:** none given here. The only public copy found is `src/librfu_rfu.c` in `pret/pokeemerald`, a decompilation of a commercial game.
- **Maker:** `unknown` (the driver's authors are not named; the `pret` group maintains the decompilation)
- **Licence:** `unknown` (no licence file or statement found)
- **Read:** 2026-12-26 (first lines only)
- **First named in the repository:** 2026-10-11 (`6254c75`)
- **Learned:** what a real adapter is expected to do. The code calls the driver's expectations "the ground truth". Whether the decompiled file was read or only games were watched running is `unknown`.
- **Public:** the driver ships inside commercial games. It is not published as documentation.

### "Published notes on the command set"

- **Link:** `unknown`
- **Maker:** `unknown`
- **Licence:** `unknown`
- **Read:** not identified
- **First named in the repository:** 2026-10-11 (`6254c75`)
- **Learned:** the Wireless Adapter's commands (`crates/gba/src/rfu.rs`)
- **Public:** `unknown`. The code does not name the notes. A likely candidate, not confirmed, is the [wireless adapter write-up in gba-link-connection](https://github.com/afska/gba-link-connection/blob/master/docs/wireless_adapter.md) (repository licence MIT; the write-up states none).

### `siirtc.c`, from a game decompilation

- **Link:** none given here. It is `src/siirtc.c` in `pret/pokeemerald`.
- **Maker:** `unknown` (the `pret` group maintains the decompilation)
- **Licence:** `unknown`
- **Read:** 2026-12-26 (header comment only)
- **First named in the repository:** 2026-10-07 (`2d0b4d5`)
- **Learned:** the order in which a game drives the cartridge clock chip. It is named only in a test helper (`crates/gba/src/cartridge/gpio.rs`).
- **Public:** an open repository, but the file is decompiled commercial game code

### libnds

- **Link:** <https://github.com/blocksds/libnds> or <https://github.com/devkitPro/libnds>; which one was meant is `unknown`
- **Maker:** BlocksDS or devkitPro
- **Licence:** Zlib for the BlocksDS version; zlib-style terms in `libnds_license.txt` for the devkitPro version
- **Read:** 2026-12-26
- **First named in the repository:** 2026-10-13 (`7ec788f`)
- **Learned:** the order of bits when the DS clock is read. It is named only in a test (`crates/nds/src/rtc.rs`).
- **Public:** an open-source homebrew library

### DS save-chip table

- **Link:** `unknown`
- **Maker:** `unknown`
- **Licence:** `unknown`
- **Read:** nothing to read; no source is named
- **First named in the repository:** 2026-10-13 (`31f8c73`), the table itself
- **Learned:** which save chip each listed game has (`crates/nds/src/savedb.rs`)
- **Public:** `unknown`. The file says the list holds games whose chip is public knowledge, and cannot be traced further from the repository.

## Pipit's own pictures, letters and programs

No outside source, except where a line below names one: these were drawn and written for Pipit, and show no logo.

- **Button pictures:** cross, circle, square and triangle in `web/src/ui/icons.ts`, plain shapes made of lines. The console maker's artwork was not looked at.
- **The other icons in that file:** older, and where they come from was not recorded
- **Letters and button pictures in the test program:** the 5 by 7 letters and the shapes in `scripts/lib/ps1-save-demo.mjs`
- **PlayStation programs:** `scripts/lib/ps1-demo.mjs`, `ps1-save-demo.mjs`, `ps1-cube.mjs` and `ps1-scene.mjs`, put together by `ps1-asm.mjs`. Encodings are from the [IDT instruction reference](#idt-instruction-reference), those of the 3D unit from [psx-spx](#psx-spx-stable-branch), and BIOS services, the pad and the memory card from the numbered [BIOS facts](ps1-bios/README.md). The graphics registers, commands, shown area and pixel formats are from [psx-spx](#psx-spx-stable-branch).
- **Random numbers in the speed scene:** `ps1-scene.mjs` uses the 32-bit xorshift generator with the shifts 13, 17 and 5, published by George Marsaglia ("Xorshift RNGs", Journal of Statistical Software, 2003). Named from memory on 2026-12-29: the paper was not opened, and where the shifts were taken from when the scene was written was not recorded. The numbers it starts from are Pipit's own choice; the scene's comment says what is known of them.
- **The BIOS image in the web check:** made by `scripts/lib/ps1-control-check.mjs`, and it only fills the screen with one colour, with registers and commands from the same page. No real BIOS file was used for any check.

## Games used by hand

Retail games are also run to compare behaviour. Use your own games. No game is part of the repository, and no text or code is taken from them into it.

## Planned for PlayStation 1

Only the processor with its 3D unit, its memory, a program loader, memory transfers, counters, the screen clock, drawing, the shown picture, the controller port, memory cards, the BIOS and its fact lists exist so far, and [their sources](#used-by-the-playstation-core) are listed apart. Everything in this section is **planned use**. All pages were read on 2026-12-26.

### Test programs and references

| Source | Maker | Licence | Planned use | Results from real hardware |
|--------|-------|---------|-------------|----------------------------|
| [nugget `tests/`](https://github.com/pcsx-redux/nugget/tree/main/tests) | PCSX-Redux authors | MIT | proof for most hardware and BIOS stages, and test descriptions for the describer | partly: single tests say they were checked on consoles. Some check OpenBIOS, not the retail BIOS; retail results are the ones to use. |
| [ps1-tests](https://github.com/JaCzekanski/ps1-tests) | Jakub Czekański | MIT | proof for the geometry, video decoding and disc stages | not stated |

Each is public as an open repository under the MIT licence.

### Results measured by Pipit

- **Link:** none yet
- **Maker:** Pipit
- **Licence:** not applicable
- **Will hold:** return values, register values, event order and controller and memory card behaviour measured on the developer's own console. No ROM, system code or internal tables are dumped.
- **Public:** not started; date `unknown`

### Not used as sources

| What | Why |
|------|-----|
| psx-spx `master` branch | its README says most recent changes were written by an AI and not all reviewed |
| PeterLemon/PSX, as a source of code | licence not confirmed; [one demo](#peterlemonpsx-one-demo) is only named for users |
| Other emulators (ares, PCSX-Redux, Mednafen/Beetle PSX, DuckStation, PCSX2) | only the checker may compare behaviour and look for similar text; Pipit's writers do not read their source |
| Disassemblies of Sony's BIOS, leaked development kits, OpenBIOS source | never opened by whoever describes or writes |

## Records of how Pipit is made

Every routine of the PlayStation BIOS has a record. The records live in [provenance/](provenance/README.md) and are tracked in git, because the project's `.vault` folder is not.

- **Each BIOS routine,** in `docs/provenance/ps1-bios/`: the model and version, the prompts and files it was given, the numbers of the facts used, the commit, and the result of the check.
- **Prompts,** in `docs/provenance/prompts/`.
- **Design decisions made by people,** in `docs/provenance/decisions.md`: who, when, what and why.
