# Record: <routine>

A blank form. Copy it to `<routine>.md` in this folder and fill in every field. Write `unknown` where something cannot be established. The rules are in [../../ps1-bios/rules.md](../../ps1-bios/rules.md).

## Writing

| Field | Entry |
|-------|-------|
| Routine | |
| Code | files and function names |
| Date | |
| Writer | resident, and run if known |
| Model and version | |
| Prompts | prompt files, and the commit each was read at |
| Other words given to the writer | the item's text, or `none` |
| Files supplied | every file or folder given, the processor manual with its edition |
| Fact numbers | |
| Own choices | each point a fact leaves `unknown`, with its number and what the code does there, or `none` |
| Test | |
| Commit | filled in by whoever starts the check, once the change is in the project's history |
| Rules broken or material seen that should have been kept out | or `none known` |

Every run also receives a brief and memory that it cannot list in full. See "What cannot be technically enforced" in the rules.

## Check

| Field | Entry |
|-------|-------|
| Checker | resident, and run if known |
| Model and version | |
| Date | |
| Commit checked | |
| Unexplained-values search | filled in before the check by whoever did it, not the checker: who, date, and that nothing is left without an origin |
| Versions compared | version or commit of OpenBIOS, PCSX-Redux, Mednafen and DuckStation, all four every time; `unknown` for one that cannot be seen |
| Answer | `fine`, or `too similar here:` followed by the place in Pipit's code, and nothing else |

The procedure is in `docs/ps1-bios/checking.md`.

## Later changes

Add a new pair of "Writing" and "Check" tables for each change. Leave the earlier ones.
