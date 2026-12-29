# Record: asking for services

One record for the routines of one part of the program, which share their code and tests. The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | The ways in through A0h, B0h and C0h, the three tables, GetB0Table, GetC0Table, the numbers that do nothing, those that stop the machine, and those that are not built or are no services |
| Code | In `crates/ps1/src/bios/`: `program/services.rs`, `program/code.rs`. Each service is the label of its name in `program/` |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1101 to PSF-1103, PSF-1105, PSF-1110 to PSF-1115, PSF-1408, PSF-1713, PSF-1903, PSF-1952, PSF-1960, PSF-1961 |
| Own choices | PSF-1112: table A from C0h on goes to the log and gives 0 |
| Test | `each_address_has_its_table`, `a_service_keeps_the_registers_it_has_to`, `a_program_can_change_a_table`, `numbers_that_do_nothing`, `a_service_that_is_not_built_goes_to_the_log`, `what_stops_the_machine`, `the_ways_in_can_be_installed_again` (7), in the same files. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program/services.rs` `11019321761c6efbc040fc086a4843c0b697a1bc`, `program/code.rs` `83face0bd4798579debe7dfe2cbae4af53e107f7`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | The brief held the card's results and notes, titles of other cards and vault notes, recent decisions and activity, room chat, the tool's memory index and a file name in `docs/research/`. None was acted on or opened. The describer could not be asked, as Workspace's tools did not answer: what A 52h, 96h to 99h and C 08h, 09h, 12h, 15h to 18h and 1Ch do beyond their names; they go to the log. Requests, register values and exception addresses of the fetched test programs were seen while they ran, never their code or source |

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
