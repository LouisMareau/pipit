# Record: text

One record for the routines of one part of the program, which share their code and tests. The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | putchar, puts, printf, getchar, gets, FlushStdInOutPut, KernelRedirect, _ioabort, PrintInstalledDevices, the terminal's device |
| Code | In `crates/ps1/src/bios/`: `program/text.rs`, `parts/format.rs`. Each service is the label of its name in `program/` |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1012, PSF-1507, PSF-1701 to PSF-1712, PSF-1815, PSF-1817 |
| Own choices | PSF-1702: puts adds no line end. PSF-1706: `%s` of address 0 is empty. KernelRedirect 1 ends the run, where the facts say that it hangs |
| Test | `putchar`, `puts`, `printf_conversions`, `printf_modifiers`, `where_text_goes`, `the_devices_are_printed`, `typed_text` (7), in the same files. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program/text.rs` `cbb1478069ce0ba8f0c8b9f931263a7baadd0df0`, `parts/format.rs` `3feec18e60156c65e3aa640e77df78bf187d6ab1`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | The brief held the card's results and notes, titles of other cards and vault notes, recent decisions and activity, room chat, the tool's memory index and a file name in `docs/research/`. None was acted on or opened. The describer could not be asked, as Workspace's tools did not answer: the results of printf, puts and putchar; signs, `%%`, unknown conversions and precision with numbers in printf; what reading an unconnected terminal gives; what _ioabort does with no file service under way. Requests, register values and exception addresses of the fetched test programs were seen while they ran, never their code or source |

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
