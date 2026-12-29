# Record: heap, kernel memory and settings

One record for the routines of one part of the program, which share their code and tests. The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | malloc, free, calloc, realloc, InitHeap, alloc_kernel_memory, free_kernel_memory, SetConf, GetConf, SetMem |
| Code | In `crates/ps1/src/bios/`: `program/memory.rs`, `parts/heap.rs`. Each service is the label of its name in `program/` |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1004 to PSF-1006, PSF-1016, PSF-1018, PSF-1601 to PSF-1610, PSF-1940, PSF-2102, PSF-2402 |
| Own choices | PSF-1607: kernel memory that cannot be had gives 0. PSF-2402: the threads' places start with the first program's status register |
| Test | `blocks_come_from_the_heap_and_go_back`, `cleared_and_moved_blocks`, `the_pool_is_ready`, `settings_are_given_and_changed`, `settings_there_is_no_room_for`, `the_memory_size` (6), in the same files. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program/memory.rs` `cc6569454e2509e71e21e62b7ed25adf2de87c2c`, `parts/heap.rs` `88d7235d7b0929e899596a4afb6c8012536c701a`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | The brief held the card's results and notes, titles of other cards and vault notes, recent decisions and activity, room chat, the tool's memory index and a file name in `docs/research/`. None was acted on or opened. The describer could not be asked, as Workspace's tools did not answer: what SetConf does with numbers there is no room for (here nothing changes and it goes to the log), and the result of InitHeap. Requests, register values and exception addresses of the fetched test programs were seen while they ran, never their code or source |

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
