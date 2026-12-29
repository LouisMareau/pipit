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
| Checker | |
| Model and version | |
| Date | |
| Commit checked | |
| Unexplained-values search | |
| Versions compared | |
| Answer | |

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
| Checker | |
| Model and version | |
| Date | |
| Commit checked | |
| Unexplained-values search | |
| Versions compared | |
| Answer | |
