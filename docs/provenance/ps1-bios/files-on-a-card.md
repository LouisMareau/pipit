# Record: The device of the files on cards: reading and keeping the directory, opening and creating, reading and writing, finding

The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | The device of the files on cards: reading and keeping the directory, opening and creating, reading and writing, finding |
| Code | In `crates/ps1/src/bios/`: `program/cards.rs`, functions "service" and "device"; `program/card_ram.rs`; `parts/cards.rs` |
| Date | 2026-12-29 |
| Writer | Bellows, item `st_262a61a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-2-second-run.md](../prompts/ps1-bios-writer-part-2-second-run.md), committed as `59d01a9` before the code; the item's text is in [ps1-bios-writer-part-2.md](../prompts/ps1-bios-writer-part-2.md), `c730f5e`; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the brief that comes with every run. The room's `writer-progress.md`, by the two writers before |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests |
| Fact numbers | PSF-1712, PSF-1802 to PSF-1805, PSF-1810, PSF-1811, PSF-1813, PSF-1814, PSF-1817, PSF-4101 to PSF-4108, PSF-4201, PSF-4203 to PSF-4207, PSF-4211, PSF-4216, PSF-4217, PSF-4219 to PSF-4221, PSF-4224 to PSF-4230 |
| Own choices | PSF-4220: a service that needs the directory accepts a changed card and takes the flag back by writing frame 63, but a file of the card before is not carried over. PSF-4221: a call that waits, waits for its turn. PSF-4224: read and write that do not wait give 0 at once, and a second one before the first is done fails with 10h. PSF-4225: a length that is no multiple of 128 or goes past the end fails with 16h. PSF-4226: with no card the error is 10h. PSF-4228: without the card service a call fails with 10h. PSF-4229: new blocks keep what they held. PSF-4230: erasing changes only the directory. Not mentioned by any fact: a new file of 0 blocks or with a name of more than 20 characters fails with 10h |
| Test | `a_saved_file_after_a_restart`, `what_a_new_file_writes_into_the_directory`, `files_that_cannot_be_opened`, `places_and_lengths_in_a_file`, `a_transfer_that_is_not_waited_for`, `the_directory_is_read_ahead`, `a_broken_sector`, `searching_without_a_match`, `stopping_ends_a_wait`, `a_card_that_was_changed`, `names_and_patterns`, `the_frames_of_formatting`, `a_restored_run_writes_the_same`. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `d035818` in the writer's work folder, not landed. `git hash-object`: `program/cards.rs` `473c3d228f4803d27619bc546caa1040eb9cbc24`, `program/card_ram.rs` `f1ce77f386fe524a7fb739630c24e15f89e31576`, `parts/cards.rs` `ca93e8d55d13cb7e959cfe552f950704652bb589`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | History was to be kept out, but `git log --oneline` was run once and showed the titles of three commits. For the records this run looked at its own commit again. The brief held the card's notes and results, titles of other cards and vault notes, recent decisions and activity, room chat, a tool's memory index and commit titles. Names, recorded reasons, last register values and exception addresses of the fetched test programs were seen, and the last lines one of them printed, never code or source. None of it was used |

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
| Change | Place 4: names and patterns are kept to 24 bytes, with the reason. Place 6: `10h` without a card marked as a choice. Place 7: a name over 20 characters and a new file of 0 blocks wait for a fact. Place 8: a transfer that does not wait while the directory is not known, marked as a choice. Place 10: a found name of 20 characters cut to 19, marked as a choice. Undelete's `02h` waits for a fact |
| Routine | The device of the files on cards: reading and keeping the directory, opening and creating, reading and writing, finding |
| Code | In `crates/ps1/src/bios/`: `parts/cards.rs`, functions "serve", "put_name", "open", "next_file" and "over"; `program/card_ram.rs`, `SEARCH_ROOM` |
| Date | 2026-12-29 |
| Writer | Chisel, item `st_83deb077` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-fixes.md](../prompts/ps1-bios-writer-fixes.md), committed as `092dbf0` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the prompt file quotes; the list of places in the card's result under the search for unexplained values; and the brief that comes with every run |
| Files supplied | The fact files and `README.md`, `rules.md`, `checking.md` and `building.md` in `docs/ps1-bios/`; the room's `processor-manual/` folder with IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998), present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1802, PSF-1813, PSF-1817, PSF-4104, PSF-4206, PSF-4224, PSF-4226 |
| Own choices | PSF-4226: `10h` with no card. PSF-4224: `10h` for a transfer that does not wait while the directory is not known. PSF-1813 against PSF-4104: a found name of 20 characters is cut to 19. Missing facts, asked of the describer in one question after this commit: a name over 20 characters, a new file of 0 blocks, undelete once another file has taken a block |
| Test | `files_that_cannot_be_opened`, `a_found_name_of_20_characters`, `a_read_that_does_not_wait_for_the_directory`, `erased_renamed_and_brought_back`. Run with `cargo test -p pipit-ps1 --lib bios` |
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
| Change | The places that waited for the describer now name their facts: a name over 20 characters (PSF-4231), a new file of 0 blocks (PSF-4232), a found name of exactly 20 characters (PSF-4233) and undelete once another file has taken a block (PSF-4234). All four leave the behaviour unknown, so the code is unchanged and each is marked `Own choice:` |
| Routine | The device of the files on cards: reading and keeping the directory, opening and creating, reading and writing, finding |
| Code | In `crates/ps1/src/bios/`: `parts/cards.rs`, functions `put_name`, `open`, `next_file` and the undelete part of the function that changes a file by name; `program/cards.rs`, tests |
| Date | 2026-12-29 |
| Writer | Rasp, item `st_83deb077` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Prompts | [ps1-bios-writer-fixes-facts.md](../prompts/ps1-bios-writer-fixes-facts.md), committed as `e49fdcb` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text and the words that started the run, which the prompt file quotes; the director's answer to the earlier writer's question, naming the seven new facts and the choice to keep for each; and the brief that comes with every run |
| Files supplied | The fact files and `rules.md` in `docs/ps1-bios/`, with the facts added by the describer for this item (PSF-1508 to PSF-1509, PSF-1611 to PSF-1613, PSF-1716 to PSF-1718, PSF-1818, PSF-1962 to PSF-1968, PSF-2114, PSF-2115, PSF-2310, PSF-4220 to PSF-4234); the room's `processor-manual/` folder, present but not opened in this run; Pipit's code and tests; the record form and the records |
| Fact numbers | PSF-1813, PSF-1817, PSF-4104, PSF-4231, PSF-4232, PSF-4233, PSF-4234 |
| Own choices | PSF-4231: a name over 20 characters, in a new file or a rename, is refused with `10h` and the card is not touched. PSF-4232: a new file of 0 blocks is refused with `10h` and the card is not touched. PSF-4233: a found name of 20 characters is cut to 19 in the entry buffer, so the zero stays inside the field. PSF-4234: undelete fails with `02h` and changes nothing once another file has taken a block |
| Test | `files_that_cannot_be_opened`, `a_found_name_of_20_characters`, `erased_renamed_and_brought_back`. Run with `cargo test -p pipit-ps1 --lib bios` |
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
