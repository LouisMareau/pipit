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
| Checker | |
| Model and version | |
| Date | |
| Commit checked | |
| Unexplained-values search | |
| Versions compared | |
| Answer | |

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
| Checker | |
| Model and version | |
| Date | |
| Commit checked | |
| Unexplained-values search | |
| Versions compared | |
| Answer | |
