# Record: Reading the controllers, and the handler of the vertical blank that does it

The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | Reading the controllers, and the handler of the vertical blank that does it |
| Code | In `crates/ps1/src/bios/`: `program/pads.rs`, labels "read a controller" and "handle the controllers"; `program/exceptions.rs`, label "enqueue the controllers" |
| Date | 2026-12-29 |
| Writer | Bellows, item `st_262a61a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-2-second-run.md](../prompts/ps1-bios-writer-part-2-second-run.md), committed as `59d01a9` before the code; the item's text is in [ps1-bios-writer-part-2.md](../prompts/ps1-bios-writer-part-2.md), `c730f5e`; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the brief that comes with every run. The room's `writer-progress.md`, by the two writers before |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests |
| Fact numbers | PSF-2102, PSF-2506 to PSF-2508, PSF-3101 to PSF-3104, PSF-3202, PSF-3203, PSF-3208 |
| Own choices | none beyond those of ChangeClearPAD |
| Test | `both_slots_are_read_at_every_blank`, `who_acknowledges_the_blank`, `controllers_with_the_cards`, `a_restored_run_reads_the_same`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `d035818` in the writer's work folder, not landed. `git hash-object`: `program/pads.rs` `88d00dbdd46d1cad3bdbdbb5c30512b8645d5aae`, `program/exceptions.rs` `42d7af464562f62ce5fe49013e9a04ace0e8857d`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | History was to be kept out, but `git log --oneline` was run once and showed the titles of three commits. For the records this run looked at its own commit again. The brief held the card's notes and results, titles of other cards and vault notes, recent decisions and activity, room chat, a tool's memory index and commit titles. Names, recorded reasons, last register values and exception addresses of the fetched test programs were seen, and the last lines one of them printed, never code or source. None of it was used |

## Check

| Field | Entry |
|-------|-------|
| Checker | Assay (bios-checker), item `st_ccb01286` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Date | 2026-12-29 |
| Commit checked | `bd47c7e29e735501e751d7389f61f01b9689deaf` |
| Unexplained-values search | Iris, 2026-12-29. All new PlayStation code searched at `403bfa7`; this record's code has not been changed since, up to `a72e472`. Nothing is left without an origin |
| Versions compared | OpenBIOS: nugget `8ef38900f8a4e1b717d082f67cc7c7f6711c4bca`; PCSX-Redux `94515442160b9c9415f5dda1a146a3f79e65c171`; Mednafen 1.32.1 and Beetle PSX `1f313ad6c72f971ce76676c34e273a29b5d74443`; DuckStation `562fce1068c47c074f3523b4fd4cbd9a0a26cf37` |
| Answer | `fine` |

The procedure is in `docs/ps1-bios/checking.md`.

## Later changes

None.
