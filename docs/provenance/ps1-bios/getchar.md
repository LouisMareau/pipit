# Record: getchar

The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md). Bellows split this record on 2026-12-29 from Flint's record of the group "text". The entries under "Writing" are the group's, narrowed to this routine; the last row still speaks of the whole group.

## Writing

| Field | Entry |
|-------|-------|
| Routine | getchar (A 3Bh, B 3Ch) |
| Code | In `crates/ps1/src/bios/`: `program/text.rs`, label "getchar" |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1703 |
| Own choices | none |
| Test | `typed_text`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program/text.rs` `cbb1478069ce0ba8f0c8b9f931263a7baadd0df0`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | The brief held the card's results and notes, titles of other cards and vault notes, recent decisions and activity, room chat, the tool's memory index and a file name in `docs/research/`. None was acted on or opened. The describer could not be asked, as Workspace's tools did not answer: the results of printf, puts and putchar; signs, `%%`, unknown conversions and precision with numbers in printf; what reading an unconnected terminal gives; what _ioabort does with no file service under way. Requests, register values and exception addresses of the fetched test programs were seen while they ran, never their code or source |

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

### 2026-12-29

#### Writing

| Field | Entry |
|-------|-------|
| Change | PSF-1718 is cited; the code is the same |
| Routine | getchar (A 3Bh, B 3Ch) |
| Code | In `crates/ps1/src/bios/`: `program/text.rs`, label "getchar" |
| Date | 2026-12-29 |
| Writer | Bellows, item `st_262a61a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-2-second-run.md](../prompts/ps1-bios-writer-part-2-second-run.md), committed as `59d01a9` before the code; the item's text is in [ps1-bios-writer-part-2.md](../prompts/ps1-bios-writer-part-2.md), `c730f5e`; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the brief that comes with every run. The room's `writer-progress.md`, by the two writers before |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests |
| Fact numbers | PSF-1703, PSF-1718 |
| Own choices | PSF-1718: with no terminal connected it returns at once and gives 7Fh, the low 7 bits of -1 |
| Test | `typed_text`, `results_that_are_choices`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `d035818` in the writer's work folder, not landed. `git hash-object`: `program/text.rs` `d8a7ccb71490552ac991ba45c71b72bfa13fea48`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | History was to be kept out, but `git log --oneline` was run once and showed the titles of three commits. For the records this run looked at its own commit again. The brief held the card's notes and results, titles of other cards and vault notes, recent decisions and activity, room chat, a tool's memory index and commit titles. Names, recorded reasons, last register values and exception addresses of the fetched test programs were seen, and the last lines one of them printed, never code or source. None of it was used |

#### Check

| Field | Entry |
|-------|-------|
| Checker | Assay (bios-checker), item `st_ccb01286` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Date | 2026-12-29 |
| Commit checked | `bd47c7e29e735501e751d7389f61f01b9689deaf` |
| Unexplained-values search | See the last "Check" table of this record |
| Versions compared | OpenBIOS: nugget `8ef38900f8a4e1b717d082f67cc7c7f6711c4bca`; PCSX-Redux `94515442160b9c9415f5dda1a146a3f79e65c171`; Mednafen 1.32.1 and Beetle PSX `1f313ad6c72f971ce76676c34e273a29b5d74443`; DuckStation `562fce1068c47c074f3523b4fd4cbd9a0a26cf37` |
| Answer | `fine` |

### 2026-12-29, fixes before the check

#### Writing

| Field | Entry |
|-------|-------|
| Change | Place 11: the test said that no fact describes reading with nothing to read; PSF-1718 now does, and the test names it and says it checks a choice |
| Routine | getchar (A 3Bh, B 3Ch) |
| Code | In `crates/ps1/src/bios/`: `program/text.rs`, function "getting" (unchanged) |
| Date | 2026-12-29 |
| Writer | Chisel, item `st_83deb077` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-fixes.md](../prompts/ps1-bios-writer-fixes.md), committed as `092dbf0` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the prompt file quotes; the list of places in the card's result under the search for unexplained values; and the brief that comes with every run |
| Files supplied | The fact files and `README.md`, `rules.md`, `checking.md` and `building.md` in `docs/ps1-bios/`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998), present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1703, PSF-1718 |
| Own choices | PSF-1718: with no terminal, reading fails and getchar gives the low 7 bits of -1 (as before) |
| Test | `typed_text`. Run with `cargo test -p pipit-ps1 --lib bios` |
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
