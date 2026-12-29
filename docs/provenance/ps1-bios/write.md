# Record: write

The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md). Bellows split this record on 2026-12-29 from Flint's record of the group "files". The entries under "Writing" are the group's, narrowed to this routine; the last row still speaks of the whole group.

## Writing

| Field | Entry |
|-------|-------|
| Routine | write (A 03h, B 35h) |
| Code | In `crates/ps1/src/bios/`: `program/files.rs`, label "write" |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1805, PSF-1817 |
| Own choices | none |
| Test | `the_terminal_as_a_file`, `a_handle_that_is_not_open`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program/files.rs` `78b5c50df6a3c9a41591eb108a3472e4175b403e`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | The brief held the card's results and notes, titles of other cards and vault notes, recent decisions and activity, room chat, the tool's memory index and a file name in `docs/research/`. None was acted on or opened. The describer could not be asked, as Workspace's tools did not answer: what a file service returns after _ioabort. There is no disc or memory card device yet, and AddDrv goes to the log. Requests, register values and exception addresses of the fetched test programs were seen while they ran, never their code or source |

## Check

| Field | Entry |
|-------|-------|
| Checker | Assay (bios-checker), item `st_ccb01286` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Date | 2026-12-29 |
| Commit checked | `bd47c7e29e735501e751d7389f61f01b9689deaf` |
| Unexplained-values search | See the last "Check" table of this record |
| Versions compared | OpenBIOS: nugget `8ef38900f8a4e1b717d082f67cc7c7f6711c4bca`; PCSX-Redux `94515442160b9c9415f5dda1a146a3f79e65c171`; Mednafen 1.32.1 and Beetle PSX `1f313ad6c72f971ce76676c34e273a29b5d74443`; DuckStation `562fce1068c47c074f3523b4fd4cbd9a0a26cf37` |
| Answer | `fine` |

The procedure is in `docs/ps1-bios/checking.md`.

## Later changes

### 2026-12-29, fixes before the check

#### Writing

| Field | Entry |
|-------|-------|
| Change | Place 8: a write that does not wait, while the directory is not known, fails with `10h`; marked as a choice |
| Routine | write (A 03h, B 35h) |
| Code | In `crates/ps1/src/bios/`: `parts/cards.rs`, function "serve" |
| Date | 2026-12-29 |
| Writer | Chisel, item `st_83deb077` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-fixes.md](../prompts/ps1-bios-writer-fixes.md), committed as `092dbf0` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the prompt file quotes; the list of places in the card's result under the search for unexplained values; and the brief that comes with every run |
| Files supplied | The fact files and `README.md`, `rules.md`, `checking.md` and `building.md` in `docs/ps1-bios/`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998), present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1817, PSF-4206, PSF-4224 |
| Own choices | PSF-4224 leaves unknown what a read or write with mode bit 15 returns at once; while the directory is not known, it fails with `10h` |
| Test | `a_read_that_does_not_wait_for_the_directory` (the same path as a read). Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `808cb39` and `4e9e391` in the writer's work folder, not landed. Not committed, and needed to build: `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, `mod.rs` `4b913804b73854f450b18d36e29170e8243e7828`, `host.rs` `2ec1b29865e6fa94a81afdc853b87918fe25074b` (`git hash-object`) |
| Rules broken or material seen that should have been kept out | The brief held this card's description, notes, items and results (earlier runs' results and evaluations included), the titles of other cards and of the board's items, names of the describer and the reviewers, titles of vault notes, recent decisions and activity, room chat, the tool's memory index (names of memory files) and the titles of recent commits in the git status. None of it was acted on. Nothing was opened outside what the prompt allows; no git history, vault, memory or web was used. No fetched test program was run in this run |

#### Check

| Field | Entry |
|-------|-------|
| Checker | Assay (bios-checker), item `st_ccb01286` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Date | 2026-12-29 |
| Commit checked | `bd47c7e29e735501e751d7389f61f01b9689deaf` |
| Unexplained-values search | Iris, 2026-12-29. All new PlayStation code searched at `403bfa7`, and the places fixed after it read again at `a72e472`. Nothing is left without an origin |
| Versions compared | OpenBIOS: nugget `8ef38900f8a4e1b717d082f67cc7c7f6711c4bca`; PCSX-Redux `94515442160b9c9415f5dda1a146a3f79e65c171`; Mednafen 1.32.1 and Beetle PSX `1f313ad6c72f971ce76676c34e273a29b5d74443`; DuckStation `562fce1068c47c074f3523b4fd4cbd9a0a26cf37` |
| Answer | `fine` |
