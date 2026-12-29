# Record: exceptions and chains

One record for the routines of one part of the program, which share their code and tests. The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | The exception entry (C 06h) and its installation (C 07h), ReturnFromException, HookEntryInt, ResetEntryInt, the system calls, SysEnqIntRP, SysDeqIntRP, C 00h, C 01h, InitDefInt, SetIrqAutoAck |
| Code | In `crates/ps1/src/bios/`: `program/exceptions.rs`. Each service is the label of its name in `program/` |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1104, PSF-1505, PSF-1952, PSF-2001 to PSF-2003, PSF-2010, PSF-2012, PSF-2101 to PSF-2109, PSF-2111 to PSF-2113, PSF-2201 to PSF-2206, PSF-2320, PSF-2324, PSF-2404 to PSF-2406 |
| Own choices | PSF-2104, PSF-2105: chain routines receive 0, and adding or removing an element gives 0; an element that is first already stays so. PSF-2111: SetIrqAutoAck gives 0. PSF-2406: system call 3 takes the address of a thread's block and otherwise changes nothing |
| Test | `the_own_handlers_can_be_added_again`, `an_interrupt_is_not_seen_by_what_it_interrupts`, `chains_run_in_order_and_a_handler_can_end_it`, `an_element_can_be_taken_out`, `a_program_can_go_in_front_of_the_handler`, `a_program_can_say_what_runs_after_the_chains`, `the_last_handler_delivers_and_acknowledges`, `an_exception_in_a_handler`, `critical_sections`, `events_of_the_processor` (10), in the same files. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program/exceptions.rs` `9ee8bf10b34a744b03631343ea923170478f4404`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | The brief held the card's results and notes, titles of other cards and vault notes, recent decisions and activity, room chat, the tool's memory index and a file name in `docs/research/`. None was acted on or opened. The describer could not be asked, as Workspace's tools did not answer: how a program's routine finds the registers kept for what was interrupted; what an exception inside a handler does (here the run ends with it); what an interrupt at a command of the geometry processor does. Requests, register values and exception addresses of the fetched test programs were seen while they ran, never their code or source |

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
