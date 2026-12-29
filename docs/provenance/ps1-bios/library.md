# Record: memory, strings, numbers, sorting, random numbers and saved jumps

One record for the routines of one part of the program, which share their code and tests. The form and the rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | memcpy, memset, memmove, memcmp, bcmp, memchr, bcopy, bzero, strcat, strncat, strcmp, strncmp, strcpy, strncpy, strlen, strchr, strrchr, index, rindex, strpbrk, strspn, strcspn, strtok, strstr, todigit, toupper, tolower, strtoul, strtol, atoi, atol, atob, abs, labs, rand, srand, qsort, lsearch, bsearch, setjmp, longjmp |
| Code | In `crates/ps1/src/bios/`: `program/library.rs`, `parts.rs`, `parts/bytes.rs`, `parts/strings.rs`, `parts/numbers.rs`. Each service is the label of its name in `program/` |
| Date | 2026-12-29 |
| Writer | Flint, item `st_9ca3a0a1` |
| Model and version | Claude Opus 5.6 (`claude-opus-5-6`) |
| Prompts | [ps1-bios-writer-part-1.md](../prompts/ps1-bios-writer-part-1.md), committed as `9c6dc65` before the code; [ps1-bios-writer.md](../prompts/ps1-bios-writer.md), read with changes that were not committed, `git hash-object` `7069803de9df3a1e88d6e9b50b93c61f6f9a286e` |
| Other words given to the writer | The item's text, which the first prompt file quotes, and the brief that comes with every run |
| Files supplied | The fact files and rules in `docs/ps1-bios/`, without `checking.md`; IDT's MIPS Microprocessor Family Software Developer's Guide (September 2000) and IDT's instruction set reference (version 3.0, December 1998); Pipit's code and tests. The two manuals were searched only after the code was written, to check the points that comments cite |
| Fact numbers | PSF-1201 to PSF-1208, PSF-1301 to PSF-1314, PSF-1401 to PSF-1407, PSF-1409, PSF-1501 to PSF-1506, PSF-1857 |
| Own choices | PSF-1302: the limit of strncat counts the bytes written, the zero among them. PSF-1311: strspn and strcspn are as the source describes them. PSF-1312: strtok cuts off a string longer than its room. PSF-1401, PSF-1402: 80h to FFh are no digits and do not change case. PSF-1403: no blanks above 7Fh. PSF-1409: the most negative number comes back as it is. PSF-1501: the number before any srand is 0. PSF-1504: the routine gets the key's address first |
| Test | `memcpy`, `memset_and_bzero`, `memmove`, `memcmp_and_bcmp`, `memchr`, `bcopy`, `strcat_and_strncat`, `strcmp_and_strncmp`, `strcpy_and_strncpy`, `lengths_and_places`, `lists_of_characters`, `strtok`, `strstr`, `digits_and_letters`, `numbers_from_text`, `abs_and_labs`, `random_numbers`, `qsort`, `lsearch_and_bsearch`, `saved_jumps` (20), in the same files. Run with `cargo test -p pipit-ps1 --lib bios` |
| Commit | `1327ee8` in the writer's work folder, not landed. `git hash-object`: `program/library.rs` `9f7f7a3f9a6483865f41c833e594bcbaab69f6d3`, `parts.rs` `05752ee25ec384266bc7c158bf7631fc9cbd740b`, `parts/bytes.rs` `f6e04f52ccf8d4475f6e06f7c50093c7ca4d6dc2`, `parts/strings.rs` `26638e03b4b548d184b9ebdf5dbd9a3868843169`, `parts/numbers.rs` `eff0ca4d8e15d7aebd4b9d458f3f2c77a265b19f`. The assembler it is written with, `asm.rs` `9c82ea27a3c5531bd2f7a954ee0f1befb1850c1e`, was not committed |
| Rules broken or material seen that should have been kept out | The brief held the card's results and notes, titles of other cards and vault notes, recent decisions and activity, room chat, the tool's memory index and a file name in `docs/research/`. None was acted on or opened. The describer could not be asked, as Workspace's tools did not answer: the result of srand. Requests, register values and exception addresses of the fetched test programs were seen while they ran, never their code or source |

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
