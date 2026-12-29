# Record: What all file services share: finding a device by a file's name, handles, noting an error, calling a device, adding one

The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md). Bellows split this record on 2026-12-29 from Flint's record of the group "files". The entries under "Writing" are the group's, narrowed to this routine; the last row still speaks of the whole group.

## Writing

| Field | Entry |
|-------|-------|
| Routine | What all file services share: finding a device by a file's name, handles, noting an error, calling a device, adding one |
| Code | In `crates/ps1/src/bios/`: `program/files.rs`, function "helpers" and labels "file of a handle", "free handle", "let the device work", "add device"; `parts/devices.rs` |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1507, PSF-1712, PSF-1801, PSF-1802, PSF-1817 |
| Own choices | none |
| Test | `names_that_can_be_opened_and_names_that_cannot`, `handles_run_out`, `a_device_that_gives_up`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program/files.rs` `78b5c50df6a3c9a41591eb108a3472e4175b403e`, `parts/devices.rs` `d30ad68f9e498e275721e99135772db070788a23`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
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
| Change | Longer entries for open files, more places in a device's list, and devices without files |
| Routine | What all file services share: finding a device by a file's name, handles, noting an error, calling a device, adding one |
| Code | In `crates/ps1/src/bios/`: `program/files.rs`, labels "file of a handle" and "no files there"; `program/card_ram.rs` |
| Date | 2026-12-29 |
| Writer | Bellows, item `st_262a61a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-2-second-run.md](../prompts/ps1-bios-writer-part-2-second-run.md), committed as `59d01a9` before the code; the item's text is in [ps1-bios-writer-part-2.md](../prompts/ps1-bios-writer-part-2.md), `c730f5e`; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the brief that comes with every run. The room's `writer-progress.md`, by the two writers before |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests |
| Fact numbers | PSF-1801, PSF-1812, PSF-1814 |
| Own choices | none |
| Test | `handles_run_out`, `services_that_take_a_name`, `devices_are_there_once`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `d035818` in the writer's work folder, not landed. `git hash-object`: `program/files.rs` `c0f3a9720bccbd96dae229887fb384fe9caf3dfc`, `program/card_ram.rs` `f1ce77f386fe524a7fb739630c24e15f89e31576`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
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
| Change | Place 3: adding a device to a full list, and the number of places, wait for a fact; the code says so. Place 9, second case: what a device that has no files does with open and the other file services waits for a fact; the code says so |
| Routine | What all file services share: finding a device by a file's name, handles, noting an error, calling a device, adding one |
| Code | In `crates/ps1/src/bios/`: `program/files.rs`, labels "add device" and "no files there"; `program/ram.rs`, `DEVICE_COUNT` |
| Date | 2026-12-29 |
| Writer | Chisel, item `st_83deb077` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-fixes.md](../prompts/ps1-bios-writer-fixes.md), committed as `092dbf0` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the prompt file quotes; the list of places in the card's result under the search for unexplained values; and the brief that comes with every run |
| Files supplied | The fact files and `README.md`, `rules.md`, `checking.md` and `building.md` in `docs/ps1-bios/`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998), present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1817, PSF-1966 |
| Own choices | none. Missing facts, asked of the describer in one question after this commit: how many devices there can be and what adding one to a full list does (until then it is not added, with no error); what file services do on a device that has no files (until then `10h`) |
| Test | `services_that_take_a_name`. Run with `cargo test -p pipit-ps1 --lib bios` |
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
| Change | The number of devices is now a fact, PSF-1968: 10 places instead of 8. What adding one to a full list does, and what the file services that take a name do on a device that has no files, now have facts that leave them unknown (PSF-1968, PSF-1818); both choices are marked `Own choice:`. A new test checks that 10 devices fit and an eleventh is not added |
| Routine | What all file services share: finding a device by a file's name, handles, noting an error, calling a device, adding one |
| Code | In `crates/ps1/src/bios/`: `program/files.rs`, function "helpers" and labels "file of a handle", "free handle", "let the device work", "add device"; `parts/devices.rs` |
| Date | 2026-12-29 |
| Writer | Rasp, item `st_83deb077` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-fixes-facts.md](../prompts/ps1-bios-writer-fixes-facts.md), committed as `e49fdcb` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the words that started the run, which the prompt file quotes; the director's answer to the earlier writer's question, naming the seven new facts and the choice to keep for each; and the brief that comes with every run |
| Files supplied | The fact files and `rules.md` in `docs/ps1-bios/`, with the facts added by the describer for this item (PSF-1508 to PSF-1509, PSF-1611 to PSF-1613, PSF-1716 to PSF-1718, PSF-1818, PSF-1962 to PSF-1968, PSF-2114, PSF-2115, PSF-2310, PSF-4220 to PSF-4234); the room's `processor-manual/` folder, present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1968, PSF-1963, PSF-1711, PSF-1818, PSF-1817 |
| Own choices | PSF-1968 leaves unknown what adding a device to a full list does: it is not added, with no error. PSF-1818 leaves unknown what open, format, erase, undelete and firstfile2 do on a device that has no files: they fail with `10h` |
| Test | `room_for_ten_devices` (new), `services_that_take_a_name`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `a72e472` in the writer's work folder, not landed. `git hash-object`: `program/ram.rs` `dc6868e828ad44a47e19419ae343e053b9c48e4f`, `program/files.rs` `2128f3c65ad92ad25223b35a81449c5b18884246`, `program/memory.rs` `d45d350bd41ebb6cbafcc8cae1c37f51e3b264e8`, `program/cards.rs` `f7649149c9d9a6a6a8cd555e6ec22abd2bf745e8`, `parts/cards.rs` `fa956f085000dd050e38c7e344113d0c83622521`. Not committed, and needed to build: `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, `mod.rs` `4b913804b73854f450b18d36e29170e8243e7828`, `host.rs` `2ec1b29865e6fa94a81afdc853b87918fe25074b` |
| Rules broken or material seen that should have been kept out | The brief held this card's description, notes, items and results (earlier runs' results and evaluations included), the titles of other cards, the team's names and roles, titles of vault notes, recent decisions and activity, room chat, the tool's memory index (names and one-line hooks of memory files about other projects), the user's e-mail address and the titles of recent commits in the git status. None of it was acted on. Nothing was opened outside what the prompt allows; no git history, vault, memory or web was used. The `pipit-ps1` tests ran the fetched test programs as recorded; their code and source were not seen |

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
| Change | The comment above "no files there" names the services that fail there (format, erase, undelete and rename) and says that firstfile2 and nextfile put the last error back and give 0 (PSF-1816); it no longer names open. Undelete on the terminal is now tested, and the tests' notes name PSF-1818 as a choice. No behaviour changes |
| Routine | What all file services share: finding a device by a file's name, handles, noting an error, calling a device, adding one |
| Code | In `crates/ps1/src/bios/`: `program/files.rs`, label "no files there" |
| Date | 2026-12-29 |
| Writer | Burin, item `st_d08c0400` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-last-fixes.md](../prompts/ps1-bios-writer-last-fixes.md), committed as `d57b77a` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the words that started the run, which the prompt file quotes (they list the five points of the reviewer's second look), and the brief that comes with every run |
| Files supplied | The fact files and `rules.md` in `docs/ps1-bios/`; the room's `processor-manual/` folder, present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1816, PSF-1817, PSF-1818 |
| Own choices | PSF-1818: format, erase, undelete and rename on a device that has no files fail with `10h` (unchanged) |
| Test | `services_that_take_a_name` (undelete on the terminal added), `handles_run_out`, `renaming_across_devices`. Run with `cargo test -p pipit-ps1 --release`: 231 unit, 14 compare, 27 console, 68 nugget and 1 pictures test passed |
| Commit | `7f336c3` in the writer's work folder, not landed. `git hash-object`: `program/files.rs` `00b80f5c56372a199972f58f037a4813f73186b3`. Not committed, and needed to build: `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, `mod.rs` `4b913804b73854f450b18d36e29170e8243e7828`, `host.rs` `2ec1b29865e6fa94a81afdc853b87918fe25074b` |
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
