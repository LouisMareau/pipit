# PlayStation BIOS: checking

A checker looks at whether Pipit's new PlayStation code is too close to other projects' code, and answers `fine` or `too similar here`. Nothing more comes back, so that the check cannot teach Pipit's writers what the other code looks like.

Checks made so far are in the routines' records and in [ps1-checks.md](../provenance/ps1-checks.md). The roles and the reasons for this separation are in [the rules](rules.md). This page is for the checker and for whoever starts a check. It is not one of the things a writer is given.

A `fine` means one checker, comparing the versions it was given, saw nothing too close. It is not proof, and not a legal conclusion.

## What is checked

| Check | Code | When |
|-------|------|------|
| Each routine | a BIOS routine, its comments and its tests | after it is written, and after every later change |
| The rest | all other new or changed PlayStation code, tests and comments | before a PlayStation stage counts as done |

The check is made on a commit, after the writer's run has ended. A routine is not finished, and is not released, until its record says `fine`.

## Who checks

A separate run, by a resident who:

- wrote no facts for the routine being checked;
- has written no BIOS code, and did not write the code being checked.

Reading other projects' code changes what a resident may do afterwards. **A checker never later writes PlayStation code, BIOS or emulator, and never later writes facts.** [The sources page](../sources.md) keeps that code away from writers, and [the rules](rules.md) keep OpenBIOS's source away from describers.

## What it compares against

The source of all four:

- OpenBIOS
- PCSX-Redux
- Mednafen (also as Beetle PSX)
- DuckStation

[The sources page](../sources.md) lists them as used for comparison only. The checker compares against every one of them, every time, for each routine and for the rest.

The checker reads copies kept outside the project folder, the room and `D:\Brainstorm`. [The user has decided](../provenance/decisions.md) that the checker's own run downloads them, and that no other run may. It puts them in a new folder, `D:\Packages\scratch\ps1-check`, reads them without building or running anything, and deletes the folder before it ends, so that no later run finds them. The record's "Versions compared" says which commits they were. Nothing from them is copied into the project, a work folder, a room or another scratch file. If a copy is missing, there is no answer: the answer field stays empty, and the checker reports only `not checked: a project's source was not available`.

## What counts as too similar

The question is whether Pipit's code shares more with one of those projects than the facts, the processor manual and the hardware require. Look for:

- the same or nearly the same names, comments or messages;
- the same unusual constants or tables, with nothing in the facts or manual that leads to them;
- the same order of steps or the same split into functions, where another was just as natural;
- the same odd behaviour or workaround that no fact asks for.

What a fact or the hardware forces is not similarity: a register's address, a result a game expects, or the only sensible way to do a very small thing. If the checker is in doubt, the answer is `too similar here`.

The check is not a test or a code review. Bugs, missing features and differences in behaviour are not reported.

## The answer

The whole answer is one of these two:

```text
fine
```

```text
too similar here: <file>, <function or block>, lines <first>-<last>
```

Several places are listed one after another, separated by `;`. A place is always in Pipit's code, at the commit checked.

**Nothing else is said about the comparison, anywhere:** not in the result, a card or its notes, a question, chat, a log, the vault, memory, a commit message, a code comment or any other file. That means:

- never the other code, or a line or name from it;
- never a description of it;
- never which project it resembles, how many, how strongly or in what way;
- never a reason, or a hint on how to differ.

This also holds when someone asks, the user's teammates and the reviewer included. A checker saves no memory about what it read. Its run ends with the answer and no summary.

## Where the answer goes

For a routine, in the "Check" table of its record, `docs/provenance/ps1-bios/<routine>.md` ([blank form](../provenance/ps1-bios/TEMPLATE.md)):

| Field | Entry |
|-------|-------|
| Checker | the resident, and the run if known |
| Model and version | |
| Date | |
| Commit checked | |
| Unexplained-values search | who did [the search](#constants-tables-and-comments-nobody-can-explain), and when |
| Versions compared | the version or commit of all four projects, or `unknown` for one that cannot be seen |
| Answer | `fine`, or `too similar here:` and the place |

The versions are listed for all four whatever the answer is, so they point to none of them.

For the rest of the PlayStation code, the same table, preceded by a line naming the files checked, is added to `docs/provenance/ps1-checks.md`. The first check creates that file. Earlier entries stay.

### An invented example

Not a real check, routine or file.

| Field | Entry |
|-------|-------|
| Answer | `too similar here: crates/example/src/lamp.rs, set_colour, lines 10-24` |

## Starting a check

1. Pick a checker as described above. The work folder holds the commit to check.
2. The run needs network access, since the checker downloads the four copies itself. Do not download them for it.
3. The item names the routine (or files), the commit and this page. It says nothing about any other project.
4. No writer or describer is in the checker's room.
5. The checker fills in the "Check" table and posts the answer. It writes nothing else.

As [the rules](rules.md#what-cannot-be-technically-enforced) say of writers, much of this rests on instructions. Nothing known here stops a checker's run from writing more than the answer. Whoever reads a longer one removes the extra text, tells the user, and notes in the record that it was there.

## After `too similar here`

1. The record keeps the answer. The routine is not finished.
2. A writer run gets the words `too similar here`, the place, and the fact numbers of the routine. It gets nothing else, and it does not ask the checker why.
3. The writer removes the marked part and writes it again from the facts and the manual. Renaming or reshuffling the old lines is not enough.
4. The record gets a new pair of "Writing" and "Check" tables, and the new commit is checked in the same way.
5. If the same routine comes back a third time, the user is asked, with only the routine, the places and the number of rounds. A decision goes into `docs/provenance/decisions.md`.

The earlier version stays in the project's history, as the earlier entries stay in the record. Removing it from the history is the user's decision.

For code outside the BIOS the steps are the same, with a writer who has not read the four projects' source.

## Constants, tables and comments nobody can explain

This is a second search, over all new PlayStation code, before each comparison of "the rest" and before a routine's check. It needs only Pipit's code, so **whoever does it opens no other project's source**. A reviewer can do it.

Every constant, table and comment needs an origin that can be pointed to:

- a fact number, for BIOS code;
- a source on [the sources page](../sources.md) or the processor manual;
- Pipit's own measurement;
- an `Own choice:` comment, where a fact says `unknown`;
- or a plain reason, such as a size Pipit chose itself.

For each one without an origin, the reviewer names the place and asks the author. The author adds the origin where the value stands. "It works" or "the model produced it" is not an origin. What still has none is removed and written again from a source. If a game needs a value that no source gives, it is measured on a console or the user is asked.

This search is finished before the checker starts, and it is never fed by the checker's reading: the checker does not report unexplained values it noticed by comparing.
