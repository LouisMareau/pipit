# Record: events

One record for the routines of one part of the program, which share their code and tests. The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | OpenEvent, CloseEvent, WaitEvent, TestEvent, EnableEvent, DisableEvent, DeliverEvent, UnDeliverEvent, get_free_EvCB_slot |
| Code | In `crates/ps1/src/bios/`: `program/events.rs`. Each service is the label of its name in `program/` |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1005, PSF-2301 to PSF-2309, PSF-2323, PSF-2325 |
| Own choices | PSF-2302: with no routine nothing is run, and a routine receives 0. PSF-2305: UnDeliverEvent gives 0. PSF-2309: C 04h gives the event's number, or -1 |
| Test | `eleven_events_can_be_opened`, `an_event_that_becomes_ready`, `a_handle_that_is_none`, `an_event_that_runs_a_routine`, `waiting_for_an_interrupt`, `a_restored_run_continues_the_same` (6), in the same files. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program/events.rs` `3f62e274ad821b474e5b6a93ac33744fe87beee1`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | The brief held the card's results and notes, titles of other cards and vault notes, recent decisions and activity, room chat, the tool's memory index and a file name in `docs/research/`. None was acted on or opened. The describer could not be asked, as Workspace's tools did not answer: the result of DeliverEvent, and what an event's routine can find of the interrupted program. Requests, register values and exception addresses of the fetched test programs were seen while they ran, never their code or source |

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
