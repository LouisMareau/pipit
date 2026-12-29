# Record: The transfer of a sector: the turns of the slots, the exchange with a card, its interrupt, and how it ends

The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | The transfer of a sector: the turns of the slots, the exchange with a card, its interrupt, and how it ends |
| Code | In `crates/ps1/src/bios/`: `program/cards.rs`, function "transfer"; `parts/cards.rs`, functions "byte", "flag" and "over"; `program/exceptions.rs`, label "enqueue the card" |
| Date | 2026-12-29 |
| Writer | Bellows, item `st_262a61a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-2-second-run.md](../prompts/ps1-bios-writer-part-2-second-run.md), committed as `59d01a9` before the code; the item's text is in [ps1-bios-writer-part-2.md](../prompts/ps1-bios-writer-part-2.md), `c730f5e`; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the brief that comes with every run. The room's `writer-progress.md`, by the two writers before |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests |
| Fact numbers | PSF-2102, PSF-3010, PSF-4001 to PSF-4006, PSF-4205, PSF-4207 to PSF-4210, PSF-4212, PSF-4220 |
| Own choices | PSF-4209: the lower class hears of each sector: `0004h` done, `0100h` no answer, `2000h` changed card, `8000h` error, `8001h` an earlier write that failed. PSF-4208 calls `0100h` busy and PSF-2322 time-out; it is used as time-out |
| Test | `a_sector_goes_there_and_back`, `a_read_and_its_events`, `two_operations_at_once`, `asking_after_a_failed_write`, `a_restored_run_writes_the_same`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `d035818` in the writer's work folder, not landed. `git hash-object`: `program/cards.rs` `473c3d228f4803d27619bc546caa1040eb9cbc24`, `parts/cards.rs` `ca93e8d55d13cb7e959cfe552f950704652bb589`, `program/exceptions.rs` `42d7af464562f62ce5fe49013e9a04ace0e8857d`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | History was to be kept out, but `git log --oneline` was run once and showed the titles of three commits. For the records this run looked at its own commit again. The brief held the card's notes and results, titles of other cards and vault notes, recent decisions and activity, room chat, a tool's memory index and commit titles. Names, recorded reasons, last register values and exception addresses of the fetched test programs were seen, and the last lines one of them printed, never code or source. None of it was used |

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
