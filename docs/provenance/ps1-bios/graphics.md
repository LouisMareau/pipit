# Record: graphics services

One record for the routines of one part of the program, which share their code and tests. The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | GPU_dw, gpu_send_dma, SendGP1Command, GPU_cw, GPU_cwp, send_gpu_linked_list, gpu_abort_dma, GetGPUStatus, gpu_sync, Krom2RawAdd, Krom2Offset |
| Code | In `crates/ps1/src/bios/`: `program/graphics.rs`. Each service is the label of its name in `program/` |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1901 to PSF-1907, PSF-1920 to PSF-1922 |
| Own choices | PSF-1901: GPU_dw gives 0. PSF-1921: every character picture is empty. PSF-1922: Krom2Offset gives 0. The number of turns gpu_sync waits is Pipit's own |
| Test | `a_picture_word_by_word`, `a_picture_by_dma`, `single_words`, `a_list_and_stopping_it`, `character_pictures` (5), in the same files. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program/graphics.rs` `8f8b26a31120bf4655f81dc3efdf84ddfa27b928`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | The brief held the card's results and notes, titles of other cards and vault notes, recent decisions and activity, room chat, the tool's memory index and a file name in `docs/research/`. None was acted on or opened. The describer could not be asked, as Workspace's tools did not answer: nothing was missing here. Requests, register values and exception addresses of the fetched test programs were seen while they ran, never their code or source |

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
