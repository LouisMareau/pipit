# PlayStation test programs: how they get into CI

Dated 2026-12-27. Written by Solder for card F-350. This is a research note: no PlayStation code or CI step exists yet. "Tried" means it was run for this note; "read" means it comes from the source files or a page; "proposed" is a decision for the items that follow.

## Answer

- **nugget `cpu`, `load-delay`, `icache`:** build them from source with Ubuntu's own MIPS compiler, in a temporary folder outside the project, and copy in only the three finished programs and the licence. Tried: it takes about six seconds. There are no ready-made binaries that can be pinned.
- **No BIOS source reaches the project.** Only 59 named files of nugget are checked out, all outside the project. `openbios/` is never downloaded, and the three programs do not use it.
- **SingleStepTests r3000:** download one 10.6 MB archive of a pinned commit. No tool is needed. Contrary to its README, the data does contain exceptions.
- **`icache` needs more than a processor.** Without a stand-in for a few graphics and DMA registers it waits for ever and prints no result. The stand-in is described below.
- **No decision by the user is needed.**

## What to pin

| Source | Commit | Licence | Real hardware |
|--------|--------|---------|---------------|
| [nugget](https://github.com/pcsx-redux/nugget) | `8c5f24f27c648ca947f102cf0ec603de82d72a15` (2026-12-26) | MIT, "Copyright (c) 2019 PCSX-Redux authors" | `load-delay` names five console models it passes on; the `icache` source says it probes real hardware; `cpu` makes no such statement in the parts read |
| [libcester](https://github.com/pcsx-redux/libcester), nugget's submodule `third_party/libcester` | `1875a92cb29822999642dfb7bfd881eb1247999a` | MIT, "Copyright (c) 2020 exoticlibraries Adewale Azeez" | not applicable (test library) |
| [SingleStepTests r3000](https://github.com/SingleStepTests/r3000) | `51e227447d0b93882a8f13c87c6cee72819efdd3` (2026-09-04) | MIT, "Copyright (c) 2025 SingleStepTests" | no: generated from the ares emulator |

The nugget commit pins the libcester commit.

## Ready-made nugget binaries

Searched on 2026-12-27:

| Place | Found |
|-------|-------|
| nugget releases | none |
| nugget CI artifact `hwfarm-tests` | **all three programs**, but each artifact expires after seven days, and downloading one needs a GitHub login |
| pcsx-redux CI artifact `guest-tests` | `cpu` only; expires after 90 days |
| pcsx-redux releases | none listed by the GitHub API |
| GitHub code search for `load-delay.ps-exe` and `icache.ps-exe` | references in other projects, no binaries |
| Web search | nothing |

Not checked: the old pcsx-redux Azure artifacts page, which did not load without JavaScript. An expiring artifact cannot be pinned, so building is the way.

## Building the nugget programs

### Compiler

| Where | Compiler | State |
|-------|----------|-------|
| CI, Ubuntu 24.04 | `g++-mipsel-linux-gnu` from Ubuntu's packages (GCC 12.4.0, binutils 2.42), plus `make` and `git` | tried in WSL Ubuntu 24.04, not on a GitHub runner |
| This Windows PC | the same, inside the installed WSL Ubuntu 24.04 | tried. Unpacked in the home folder without installing (47.5 MB download); the normal way is `sudo apt-get install g++-mipsel-linux-gnu` |
| Windows without WSL | nugget's own `g++-mipsel-none-elf-16.2.0.zip` (90 MB) plus a `make` | exists, not tried, not needed |
| Docker | `ghcr.io/grumpycoders/pcsx-redux-build` | what nugget's CI uses; not tried, not needed |

nugget's guide says no distribution package works. For these three programs Ubuntu's does, with two settings: `PREFIX=mipsel-linux-gnu FORMAT=elf32-tradlittlemips`. Without the second, linking fails with "target elf32-littlemips not found".

Do not pass `PCSX_TESTS=true`: it leaves out the cases PCSX-Redux fails.

### Files needed

Tried with exactly this sparse list, 59 files in all:

```
/LICENSE /common.mk /ps-exe.ld /nooverlay.ld
/tests/common.mk /tests/runtime/
/tests/cpu/cpu/ /tests/cpu/load-delay/ /tests/cpu/icache/
/tests/cpu/cop0/cester-cop0.c /tests/cpu/cop0/exceptions.cpp
/third_party/libcester
/common/crt0/{args.c,crt0.inc,crt0cxx.s,init-array.h,memory-c.c,memory-s.s}
/common/hardware/{counters.h,dma.h,hwregs.h,hwregs.inc,pcsxcmd.h,pcsxhw.h}
/common/kernel/{pcdrv-probe.h,pcdrv.h,threads.h}
/common/libc/{alloc.c,alloc.h,xprintf.c,xprintf.h}
/common/psxlibc/{circularbuffer.h,device.h,handlers.h,stdio.h,string.h}
/common/syscalls/{printf.s,syscalls.h}
/common/util/{encoder.hh,mips.hh}
```

The braces are shorthand: git needs one full path per file. `common/` is nugget's shared library, not the BIOS, but it describes BIOS calls and structures, so it stays outside the project too.

### Proposed script

`scripts/build-ps1-tests.sh`, run on Linux or in WSL. Steps 2 to 4 were tried in this form:

1. Make a work folder with `mktemp -d` and stop if it is inside the project.
2. `git init`, add the remote, set `remote.origin.promisor=true` and `remote.origin.partialclonefilter=blob:none`, then `git sparse-checkout set --no-cone` with the list above.
3. `git fetch --depth 1 --filter=blob:none origin <commit>`, `git checkout FETCH_HEAD`, `git submodule update --init --depth 1 third_party/libcester`.
4. For each program: `make -C tests/cpu/<name> PREFIX=mipsel-linux-gnu FORMAT=elf32-tradlittlemips all`. Build them one after the other, since they share object files.
5. Copy `cpu.ps-exe`, `load-delay.ps-exe`, `icache.ps-exe` and the two licences to `tests/roms/ps1/nugget/`, which `.gitignore` already covers. Delete the work folder.

From Windows Git Bash, sparse paths that start with `/` get rewritten unless `MSYS_NO_PATHCONV=1` is set. Inside WSL this does not happen.

Sizes with this compiler: `cpu` 43,008 bytes, `load-delay` 40,960, `icache` 55,296. Two builds in the same folder were byte-identical; in another folder 20 bytes differ, the linker's build ID. A compiler update can change the bytes too, so do not make CI compare checksums.

### Proposed CI shape

- A job on `ubuntu-24.04` (fixed, not `ubuntu-latest`, so the compiler stays the same) installs the package, runs the script and uploads `tests/roms/ps1/nugget/` as an artifact.
- The existing Rust job, on Ubuntu and Windows, needs that job, downloads the artifact to the same place and runs the tests. Windows runners then need no MIPS compiler.
- A missing file must fail in CI and skip with a message on a developer's machine, for example through an environment variable that CI sets.
- Keep both downloads out of `scripts/fetch-test-roms.sh`: the web job runs that script too and does not need them.

## Keeping BIOS source out, and checking it

Never add nugget as a clone, submodule or archive anywhere under the project folder: all three bring in `openbios/`. Building outside and copying only named files is the rule.

Proposed checks, to run in CI after the files arrive and at review:

1. In the work folder, before building: `test ! -e openbios`.
2. `tests/roms/ps1/` holds only `*.ps-exe`, `*.json.bin` and licence files:
   `find tests/roms/ps1 -type f ! -name '*.ps-exe' ! -name '*.json.bin' ! -name 'LICENSE*'` prints nothing.
3. Nothing in the project has the name: `find . -name node_modules -prune -o -iname '*openbios*' -print` prints nothing. Run on `D:\Software\pipit` for this note: nothing.
4. `git ls-files` lists no `.ps-exe` and no `.json.bin`.

Check 2 is the strong one, since it does not depend on what a file is called.

How this note was made: `openbios/` was seen only as a folder name in a listing. No file in it was downloaded or opened. The nugget files read were the tests, their runtime, the build files, and parts of `common/` (start-up code, call wrappers, host probe). Someone who must stay independent as BIOS writer should not read nugget's `common/`, and does not need to.

## How the three programs behave

### Start

Each is a console program file: the text `PS-X EXE`, then a 2,048-byte header, then the data. Read from the three built files: load address and entry point `80010000h`, stack `801FFF00h`, initial `$gp` 0. They clear their own uninitialised memory.

On the way to `main`, each one:

- sets the coprocessor 2 bit in the status register;
- reads the register at `1F80101Ch` and adds to it until it is at least `80000h`. Zero works;
- asks whether a debugging host is present. This uses the "open event" call. **If that call returns -1, the program skips the rest of the probe** and goes on without arguments. That is the simplest stand-in.

### Text output

Text comes one character at a time through BIOS function `B0h:3Dh` (character in `$a0`). `icache` also prints notes through the BIOS's formatted print, `A0h:3Fh`. The output contains terminal colour codes (`ESC [ … m`), which must be removed before matching.

### Pass or fail

The summary line, once the colour codes are gone:

```
Synthesis: SUCCESS Tests: 23 | Passing: 23 | Failing: 0
```

It says `FAILURE` when a case fails, and gains `| Skipped: n` when cases are skipped. nugget's own runner accepts only this pattern, and Pipit should do the same: `^Synthesis: SUCCESS Tests: [0-9]+ \| Passing: [1-9][0-9]* \| Failing: 0`.

Lines for single cases, starting with a tick or `X`, are what the recorded results can use. **All of them are printed after the last case has run**, so a program that hangs in one case reports nothing about the others.

| Program | Cases in the source |
|---------|---------------------|
| `cpu` | 23 |
| `load-delay` | 8 |
| `icache` | 24 |

### End

After the summary the program writes its exit code to `1F802082h` (an emulator port that can be ignored), then runs **`break` with code 4 and the exit code in `$a0`**. The runner stops there. Judge by the summary line; the rule for the exit code was not followed to the end in the source. A runner also needs a limit on instructions or time, and reaching it is a failure.

### BIOS calls to stand in for

Found by listing the calls in the built programs. There is no other BIOS entry in them.

| Call | How it is reached | Stand-in | Used by |
|------|-------------------|----------|---------|
| enter / leave critical section | `syscall` with `$a0` = 1 / 2 | turn interrupts off / on; "enter" returns whether they were on | all |
| open event | `B0h:08h` | return -1 | all |
| enable event, close event, return from exception | in the binary | not reached once "open event" fails | none |
| put character | `B0h:3Dh` | output it | all |
| formatted print | `A0h:3Fh` | `%s`, `%d`, `%ld`, `%lx`, `%08lx` are the only formats `icache` uses | `icache`; the others only on an error path |
| flush instruction cache | `A0h:44h` | must really empty the emulated cache | `cpu`, `icache` |
| exit | `A0h:3Ah` | stop | only if `break` returns |

Function numbers go in `$t1`, and the program jumps to `A0h` or `B0h`. The other `break` codes in the binaries (`0,101h` to `0,106h` for the debugging host, `7` from the compiler for division by zero) should not be reached; report one if it is.

`cpu` replaces the code at `40h` and `80h` with its own handler and puts the old words back at the end, so that memory must be writable and execute normally. A stand-in that catches `syscall` directly, without running code at `80h`, avoids any clash.

### Hardware they touch

| Program | Beyond processor, cache and RAM |
|---------|---------------------------------|
| `load-delay` | coprocessor 2 data register 6 must keep a value written to it. No GTE command runs. |
| `cpu` | interrupt mask and status, and the DMA registers, are saved, cleared and restored. Plain storage is enough. |
| `icache` | the cache control register `FFFE0130h`, cache isolation through the status register, and the devices below |

`icache` case by case, for a stage with no graphics, sound, video or disc:

| Case | Needs | Without it |
|------|-------|------------|
| `dma_keeps_stale_cache` | DMA channel 6 (ordering table clear), two words | **waits for ever** if the busy bit never clears |
| `gpu_dma_keeps_stale_cache` | graphics status bits 26 and 27 set; upload to and read back from video memory over DMA channel 2 | **waits for ever** if a status bit or the busy bit is wrong; otherwise fails |
| `mdec_dma_keeps_stale_cache`, `spu_dma_keeps_stale_cache`, `cdrom_dma_keeps_stale_cache` | the video decoder, sound memory, CD-ROM buffer | gives up after a bounded wait and fails |
| `rom_is_cached` | the words `03E00008h`, `00000000h` (return, no-op) at a 16-byte boundary between `BFC10000h` and `BFC18000h` | fails |
| `expansion_rom_is_cached` | the same in a cartridge at `1F000000h`, plus timer 2 and realistic ROM timing | fails |

**Proposed for stage 1:** implement DMA channel 6 for this case; have the graphics status register read `1C000000h` (always ready); clear the busy bit of every other DMA channel at once without moving data; place the two words above in an otherwise empty ROM area. Then the program should reach its summary, with the graphics, video, sound, CD-ROM and expansion cases recorded as known failures and the reason "device not built yet". These are placeholders, to be marked as such in the code and replaced by the card for pictures, timers and memory transfers.

None of the programs has been run for this note. The tables come from their source and binaries.

## SingleStepTests r3000

### Getting it

`https://codeload.github.com/SingleStepTests/r3000/tar.gz/51e227447d0b93882a8f13c87c6cee72819efdd3`: 10,562,811 bytes, SHA-256 on 2026-12-27 `45d4b21905ec87e27a170540cd17544249603df829dd48bd2b915aac3f1dab6d`. GitHub does not promise that archive bytes stay the same, so rely on the commit. Unpack only `v1/` and `LICENSE` to `tests/roms/ps1/r3000/`. That is 55 files, 23,946,132 bytes. The repository holds no BIOS material.

### Format

One binary file per instruction, little-endian, no padding. The layout is documented by the repository's `transcode_json.py`; the JSON form is not needed. A parser written for this note read all 55 files to their exact last byte: 1,000 tests each, 55,000 in all.

| Part | Content |
|------|---------|
| File | `i32` number of tests, then the tests |
| Test | name (1 length byte + 50 bytes), `u32` opcode, `u32` opcode address, initial state, final state, cycles |
| State (172 bytes) | 32 `u32` registers; `u32` HI, LO, EPC, TAR, CAUSE, PC; `u32` branch target, slot, taken (in that order); `i32` load target (-1 = none), `u32` load value |
| Cycles | `u32` count, then per entry `i64` value, `u32` action, `i64` address, `u32` size |

Actions: 1 read, 2 write, 4 fetch.

### What the data holds

| Observation | Consequence for the runner |
|-------------|----------------------------|
| Each test is **one instruction**, with 1 to 3 bus entries, the first always the fetch. The README's "run 4 cycles" does not fit the data. | Run one instruction, then compare. |
| 3,377 tests start in a taken branch's delay slot, and 13,621 with a load pending. | Both must be settable from outside. |
| **Exceptions are present**, although the README says they are disabled: 5,468 tests go to `80000080h`. BREAK and SYSCALL always; ADD and SUB on overflow; LW, LH, LHU, SW and SH on a misaligned address. | Compare EPC and CAUSE too. Do not filter these tests out. |
| In the exceptions checked, a pending load still completes, and in a delay slot EPC is the branch and bit 31 of CAUSE is set. | Useful checks of the core. |
| CAUSE also holds bits 28 and 29 copied from the opcode, and bit 30 (branch taken). TAR changes only in delay slots. | Real-console meaning unconfirmed: this is what ares does. If the core differs, record it with the reason. |
| The status register is not in the data. | Set one that sends exceptions to `80000080h`, with the cache off. |
| `LWL`, `LWR`, `SWL`, `SWR` appear as one or two bus entries of 1, 2 or 4 bytes. | Compare the bytes read or written, not the number of entries. |
| `SHL.json.bin` is the **store halfword** instruction (opcode 29h). There is no `SH` file. | Name it `SH` in the results. |
| Memory is a flat 32-bit space with no devices. | The runner needs its own bus: answer reads from the entries, record writes. |

There are no coprocessor tests. It has no text output, needs no BIOS and ends by itself: a pass is a match with the final state and the bus entries. It shows agreement with one emulator, not with a console.

**Proposed recorded result:** passes out of 1,000 per file.

This corrects `docs/research/sources-inventory.md`, entry P4 ("exceptions disabled"), and the card's text, which both follow the README.

## Processor manual

Two official documents, both opened on 2026-12-27 on the site of Renesas, which took over the maker, IDT:

| Document | Covers | SHA-256 |
|----------|--------|---------|
| [IDT MIPS Microprocessor Family Software Developer's Guide](https://www.renesas.com/en/document/mas/idt-mips-software-developers-guide-vol-1), September 2000 | the RC30xx family among others: status and cause registers, exceptions, cache isolation, delays | `9fb655b40b4c340a341a406217c7a4afd0a84039b0ed743e5e4ddfcdc7ee5bee` |
| [IDT assembler reference, volume 2](https://www.renesas.com/en/document/mas/idt-assembler-software-reference-guide-vol-2), version 3.0, December 1998 | every instruction, with the MIPS I encoding table | `124b082bf981ba77a176db9fb1c88182b869e9ddedd7863028494520b7482892` |

Both are copyright IDT and state that no licence is granted, so take facts only, never text. They describe IDT's processors, not Sony's: the PlayStation's cache control register, missing address translation and exact timing are not in them. The design item should confirm the choice and add both to `docs/sources.md` with the code that uses them.

## Not verified

- The build on a GitHub runner. It was tried on the same Ubuntu version in WSL.
- Any of the programs actually running, since there is no core yet.
- That the proposed stand-ins are enough for `icache` to finish. The first run will show it.
- The CPU programs' results on consoles, beyond what their own source states.
