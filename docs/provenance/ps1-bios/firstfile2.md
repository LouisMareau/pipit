# Record: firstfile2

The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md). Bellows split this record on 2026-12-29 from Flint's record of the group "files". The entries under "Writing" are the group's, narrowed to this routine; the last row still speaks of the whole group.

## Writing

| Field | Entry |
|-------|-------|
| Routine | firstfile2 (B 42h) |
| Code | In `crates/ps1/src/bios/`: `program/files.rs`, at that commit a routine that finds no file |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1810, PSF-1816 |
| Own choices | none |
| Test | `services_that_take_a_name`. Run with `cargo test -p pipit-ps1 --lib bios` |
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

### 2026-12-29

#### Writing

| Field | Entry |
|-------|-------|
| Change | It is asked of the device, and searches a memory card |
| Routine | firstfile2 (B 42h) |
| Code | In `crates/ps1/src/bios/`: `program/files.rs`, label "firstfile2"; `program/cards.rs`, function "device"; `parts/cards.rs` |
| Date | 2026-12-29 |
| Writer | Bellows, item `st_262a61a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-2-second-run.md](../prompts/ps1-bios-writer-part-2-second-run.md), committed as `59d01a9` before the code; the item's text is in [ps1-bios-writer-part-2.md](../prompts/ps1-bios-writer-part-2.md), `c730f5e`; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the brief that comes with every run. The room's `writer-progress.md`, by the two writers before |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests |
| Fact numbers | PSF-1801, PSF-1810 to PSF-1813, PSF-1816, PSF-4217 |
| Own choices | A name of 20 characters, which PSF-4104 allows, is cut to 19, as PSF-1813 gives the field 20 bytes with the ending zero; no fact says what happens |
| Test | `a_saved_file_after_a_restart`, `erased_renamed_and_brought_back`, `searching_without_a_match`, `names_and_patterns`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `d035818` in the writer's work folder, not landed. `git hash-object`: `program/files.rs` `c0f3a9720bccbd96dae229887fb384fe9caf3dfc`, `program/cards.rs` `473c3d228f4803d27619bc546caa1040eb9cbc24`, `parts/cards.rs` `ca93e8d55d13cb7e959cfe552f950704652bb589`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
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
| Change | Place 10: a found name of 20 characters is cut to 19; marked as a choice, with a new test, and asked of the describer. Place 4: a pattern is kept to 23 characters |
| Routine | firstfile2 (B 42h) |
| Code | In `crates/ps1/src/bios/`: `parts/cards.rs`, function "next_file" |
| Date | 2026-12-29 |
| Writer | Chisel, item `st_83deb077` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-fixes.md](../prompts/ps1-bios-writer-fixes.md), committed as `092dbf0` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the prompt file quotes; the list of places in the card's result under the search for unexplained values; and the brief that comes with every run |
| Files supplied | The fact files and `README.md`, `rules.md`, `checking.md` and `building.md` in `docs/ps1-bios/`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998), present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1810, PSF-1813, PSF-4104 |
| Own choices | PSF-1813 (20 bytes ending in zero) and PSF-4104 (20 characters) disagree: the name is cut to 19, so the zero stays in the field |
| Test | `a_found_name_of_20_characters`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `808cb39` and `4e9e391` in the writer's work folder, not landed. Not committed, and needed to build: `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, `mod.rs` `4b913804b73854f450b18d36e29170e8243e7828`, `host.rs` `2ec1b29865e6fa94a81afdc853b87918fe25074b` (`git hash-object`) |
| Rules broken or material seen that should have been kept out | The brief held this card's description, notes, items and results (earlier runs' results and evaluations included), the titles of other cards and of the board's items, names of the describer and the reviewers, titles of vault notes, recent decisions and activity, room chat, the tool's memory index (names of memory files) and the titles of recent commits in the git status. None of it was acted on. Nothing was opened outside what the prompt allows; no git history, vault, memory or web was used. No fetched test program was run in this run |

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

### 2026-12-29, fixes that waited for facts

#### Writing

| Field | Entry |
|-------|-------|
| Change | A found name of exactly 20 characters (PSF-4233) and firstfile2 on a device that has no files (PSF-1818) now have facts that leave them unknown; the choices are marked `Own choice:` |
| Routine | firstfile2 (B 42h) |
| Code | In `crates/ps1/src/bios/`: `parts/cards.rs`, function `next_file`; `program/files.rs`, label "no files there" |
| Date | 2026-12-29 |
| Writer | Rasp, item `st_83deb077` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-fixes-facts.md](../prompts/ps1-bios-writer-fixes-facts.md), committed as `e49fdcb` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the words that started the run, which the prompt file quotes; the director's answer to the earlier writer's question, naming the seven new facts and the choice to keep for each; and the brief that comes with every run |
| Files supplied | The fact files and `rules.md` in `docs/ps1-bios/`, with the facts added by the describer for this item (PSF-1508 to PSF-1509, PSF-1611 to PSF-1613, PSF-1716 to PSF-1718, PSF-1818, PSF-1962 to PSF-1968, PSF-2114, PSF-2115, PSF-2310, PSF-4220 to PSF-4234); the room's `processor-manual/` folder, present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1810, PSF-1813, PSF-1818, PSF-4104, PSF-4233 |
| Own choices | PSF-4233: a found name of 20 characters is cut to 19, so the zero stays inside the field and what follows is not overwritten. PSF-1818: on a device that has no files the search fails with `10h` |
| Test | `a_found_name_of_20_characters`, `services_that_take_a_name`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `a72e472` in the writer's work folder, not landed. `git hash-object`: `program/ram.rs` `dc6868e828ad44a47e19419ae343e053b9c48e4f`, `program/files.rs` `2128f3c65ad92ad25223b35a81449c5b18884246`, `program/memory.rs` `d45d350bd41ebb6cbafcc8cae1c37f51e3b264e8`, `program/cards.rs` `f7649149c9d9a6a6a8cd555e6ec22abd2bf745e8`, `parts/cards.rs` `fa956f085000dd050e38c7e344113d0c83622521`. Not committed, and needed to build: `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, `mod.rs` `4b913804b73854f450b18d36e29170e8243e7828`, `host.rs` `2ec1b29865e6fa94a81afdc853b87918fe25074b` |
| Rules broken or material seen that should have been kept out | The brief held this card's description, notes, items and results (earlier runs' results and evaluations included), the titles of other cards, the team's names and roles, titles of vault notes, recent decisions and activity, room chat, the tool's memory index (names and one-line hooks of memory files about other projects), the user's e-mail address and the titles of recent commits in the git status. None of it was acted on. Nothing was opened outside what the prompt allows; no git history, vault, memory or web was used. The `pipit-ps1` tests ran the fetched test programs as recorded; their code and source were not seen |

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

### 2026-12-29, last small fixes before the check

#### Writing

| Field | Entry |
|-------|-------|
| Change | Correction of the entry before: it says the search fails with `10h` on a device that has no files. A program gets 0 and no error number, because firstfile2 puts the last error back (PSF-1816); the `10h` the terminal's routine notes is never seen. The comment above "no files there" now says so. No behaviour changes |
| Routine | firstfile2 (B 42h) |
| Code | In `crates/ps1/src/bios/`: `program/files.rs`, the comment above label "no files there"; firstfile2 itself is unchanged |
| Date | 2026-12-29 |
| Writer | Burin, item `st_d08c0400` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-last-fixes.md](../prompts/ps1-bios-writer-last-fixes.md), committed as `d57b77a` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the words that started the run, which the prompt file quotes (they list the five points of the reviewer's second look), and the brief that comes with every run |
| Files supplied | The fact files and `rules.md` in `docs/ps1-bios/`; the room's `processor-manual/` folder, present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1816, PSF-1818 |
| Own choices | PSF-4233: a found name of 20 characters is cut to 19 (unchanged). PSF-1818: on a device that has no files the search finds nothing and gives 0; that no error number follows is PSF-1816, not a choice |
| Test | `services_that_take_a_name`, `a_found_name_of_20_characters`. Run with `cargo test -p pipit-ps1 --release`: 231 unit, 14 compare, 27 console, 68 nugget and 1 pictures test passed |
| Commit | `7f336c3` in the writer's work folder, not landed. `git hash-object`: `program/files.rs` `00b80f5c56372a199972f58f037a4813f73186b3`. Not committed, and needed to build: `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, `mod.rs` `4b913804b73854f450b18d36e29170e8243e7828`, `host.rs` `2ec1b29865e6fa94a81afdc853b87918fe25074b` |
| Rules broken or material seen that should have been kept out | The brief held this card's description, notes, items and results (earlier runs' results and evaluations included), the titles of other cards, the team's names and roles, titles of vault notes, recent decisions and activity, room chat, the tool's memory index (names and one-line hooks of memory files about other projects), the user's e-mail address and the titles of recent commits in the git status. The run's own instructions asked it to read Workspace's memory first; the collective and this environment's memory were read once and were both empty. `git log --oneline` was run to see the last commits' titles and the run's own new commits. None of it was acted on. No vault, web or other history was used. The `pipit-ps1` tests ran the fetched test programs as recorded; their code and source were not seen |

#### Check

| Field | Entry |
|-------|-------|
| Checker | Assay (bios-checker), item `st_ccb01286` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Date | 2026-12-29 |
| Commit checked | `bd47c7e29e735501e751d7389f61f01b9689deaf` |
| Unexplained-values search | Iris, 2026-12-29. All new PlayStation code searched at `403bfa7`, and the places fixed after it read again at `a72e472` and `7f336c3`. Nothing is left without an origin |
| Versions compared | OpenBIOS: nugget `8ef38900f8a4e1b717d082f67cc7c7f6711c4bca`; PCSX-Redux `94515442160b9c9415f5dda1a146a3f79e65c171`; Mednafen 1.32.1 and Beetle PSX `1f313ad6c72f971ce76676c34e273a29b5d74443`; DuckStation `562fce1068c47c074f3523b4fd4cbd9a0a26cf37` |
| Answer | `fine` |
