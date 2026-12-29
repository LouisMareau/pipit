# Record: The terminal's device, without a line

The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md). Bellows split this record on 2026-12-29 from Flint's record of the group "text". The entries under "Writing" are the group's, narrowed to this routine; the last row still speaks of the whole group.

## Writing

| Field | Entry |
|-------|-------|
| Routine | The terminal's device, without a line |
| Code | In `crates/ps1/src/bios/`: `program/text.rs`, label "terminal without a line" |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1012, PSF-1710, PSF-1712, PSF-1815, PSF-1817 |
| Own choices | none |
| Test | `where_text_goes`. Run with `cargo test -p pipit-ps1 --lib bios` |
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
| Change | The device has places for closing and for files, which it has none of |
| Routine | The terminal's device, without a line |
| Code | In `crates/ps1/src/bios/`: `program/text.rs`, label "terminal without a line" |
| Date | 2026-12-29 |
| Writer | Bellows, item `st_262a61a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-2-second-run.md](../prompts/ps1-bios-writer-part-2-second-run.md), committed as `59d01a9` before the code; the item's text is in [ps1-bios-writer-part-2.md](../prompts/ps1-bios-writer-part-2.md), `c730f5e`; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the brief that comes with every run. The room's `writer-progress.md`, by the two writers before |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests |
| Fact numbers | PSF-1712, PSF-1814, PSF-1817 |
| Own choices | none |
| Test | `services_that_take_a_name`, `renaming_across_devices`. Run with `cargo test -p pipit-ps1 --lib bios` |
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

### 2026-12-29, last small fixes before the check

#### Writing

| Field | Entry |
|-------|-------|
| Change | Opening the terminal is marked `Own choice:` (PSF-1818). The notes of the tests that use the terminal's other file services name PSF-1818 and say these are choices; undelete there is now tested. No behaviour changes |
| Routine | The terminal's device, without a line |
| Code | In `crates/ps1/src/bios/`: `program/text.rs`, label "open the terminal"; `program/files.rs`, label "no files there" |
| Date | 2026-12-29 |
| Writer | Burin, item `st_d08c0400` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-last-fixes.md](../prompts/ps1-bios-writer-last-fixes.md), committed as `d57b77a` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the words that started the run, which the prompt file quotes (they list the five points of the reviewer's second look), and the brief that comes with every run |
| Files supplied | The fact files and `rules.md` in `docs/ps1-bios/`; the room's `processor-manual/` folder, present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1712, PSF-1816, PSF-1817, PSF-1818 |
| Own choices | PSF-1818: opening port 0 works whatever name follows; format, erase, undelete and rename fail with `10h`; firstfile2 gives 0 with no error number, which is PSF-1816 |
| Test | `names_that_can_be_opened_and_names_that_cannot`, `services_that_take_a_name`, `handles_run_out`, `renaming_across_devices`. Run with `cargo test -p pipit-ps1 --release`: 231 unit, 14 compare, 27 console, 68 nugget and 1 pictures test passed |
| Commit | `7f336c3` in the writer's work folder, not landed. `git hash-object`: `program/files.rs` `00b80f5c56372a199972f58f037a4813f73186b3`, `program/text.rs` `c1148e3775761bb608bc7252e520bc544ad3266b`. Not committed, and needed to build: `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, `mod.rs` `4b913804b73854f450b18d36e29170e8243e7828`, `host.rs` `2ec1b29865e6fa94a81afdc853b87918fe25074b` |
| Rules broken or material seen that should have been kept out | The brief held this card's description, notes, items and results (earlier runs' results and evaluations included), the titles of other cards, the team's names and roles, titles of vault notes, recent decisions and activity, room chat, the tool's memory index (names and one-line hooks of memory files about other projects), the user's e-mail address and the titles of recent commits in the git status. The run's own instructions asked it to read Workspace's memory first; the collective and this environment's memory were read once and were both empty. `git log --oneline` was run to see the last commits' titles and the run's own new commits. None of it was acted on. No vault, web or other history was used. The `pipit-ps1` tests ran the fetched test programs as recorded; their code and source were not seen |

#### Check

| Field | Entry |
|-------|-------|
| Checker | Assay (bios-checker), item `st_ccb01286` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Date | 2026-12-29 |
| Commit checked | `bd47c7e29e735501e751d7389f61f01b9689deaf` |
| Unexplained-values search | Iris, 2026-12-29. All new PlayStation code searched at `403bfa7`, and the places fixed after it read again at `a72e472` and `7f336c3`. Nothing is left without an origin. Rename on a device that has no files is marked as a choice under PSF-1818, which does not name rename; the describer is to add it to the fact |
| Versions compared | OpenBIOS: nugget `8ef38900f8a4e1b717d082f67cc7c7f6711c4bca`; PCSX-Redux `94515442160b9c9415f5dda1a146a3f79e65c171`; Mednafen 1.32.1 and Beetle PSX `1f313ad6c72f971ce76676c34e273a29b5d74443`; DuckStation `562fce1068c47c074f3523b4fd4cbd9a0a26cf37` |
| Answer | `fine` |
