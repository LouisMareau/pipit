# Record: start-up and running programs

One record for the routines of one part of the program, which share their code and tests. The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | The start from power-on and A A0h, the layout of the BIOS's RAM, Exec, LoadExec, FlushCache |
| Code | In `crates/ps1/src/bios/`: `program.rs`, `program/ram.rs`, `program/running.rs`. Each service is the label of its name in `program/` |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1002, PSF-1004 to PSF-1006, PSF-1008 to PSF-1010, PSF-1012 to PSF-1019, PSF-1101, PSF-1105, PSF-1312, PSF-1501, PSF-1507, PSF-1607, PSF-1701, PSF-1801, PSF-1816, PSF-1851, PSF-1853 to PSF-1857, PSF-1950, PSF-1951, PSF-2101, PSF-2103, PSF-2107 to PSF-2109, PSF-2111, PSF-2506, PSF-2507 |
| Own choices | PSF-1014: interrupts and coprocessor 2 are on at the first program's start. PSF-1019: the program's own stack values win. PSF-2506: interrupts of the timers and the vertical blank end at once at the start. PSF-1607: the pool of kernel memory has 24 KB. PSF-1856: the reported fault is left out. LoadExec has no disc to load from: it goes to the log and the first program runs again |
| Test | `what_the_first_program_finds`, `how_a_program_ends`, `a_jump_to_address_0`, `exec`, `flush_cache`, `starting_over` (6), in the same files. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program.rs` `7ee41aaaae7f791bdbfff800bfaebf343295727a`, `program/ram.rs` `d15d00d404e1c8b38c8be42de4ad1b323801882f`, `program/running.rs` `e22340065af051bf9987564e0104bae3b07a38e8`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | The brief held the card's results and notes, titles of other cards and vault notes, recent decisions and activity, room chat, the tool's memory index and a file name in `docs/research/`. None was acted on or opened. The describer could not be asked, as Workspace's tools did not answer: whether the interrupt mask is 0 at the first program's start. Requests, register values and exception addresses of the fetched test programs were seen while they ran, never their code or source |

## Check

| Field | Entry |
|-------|-------|
| Checker | |
| Model and version | |
| Date | |
| Commit checked | |
| Unexplained-values search | |
| Versions compared | |
| Answer | |

The procedure is in `docs/ps1-bios/checking.md`.

## Later changes

None.
