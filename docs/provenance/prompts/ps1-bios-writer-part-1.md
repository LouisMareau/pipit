# Prompt: PlayStation BIOS writer, part 1

Used on 2026-12-29 by Flint, together with [the BIOS writer's prompt](ps1-bios-writer.md). The item's text and the words that started the run are below as they were given.

Left out, because it is a long general brief and not about the routines: how Workspace is used, the project's description and file tree, the lists of the vault's notes, decisions and activity, the room's chat, and this card's notes, items and results. It also held the names of a tool's memory files and the user's e-mail address. What of it a writer should not have been given is in each record.

---

BIOS writer, part 1. Fresh session; read only the fact list in docs/ps1-bios/ (with its rules), the processor's manual and Pipit's own code: no web, docs/research, other cards, or any other BIOS, disassembly or emulator source. You must not have worked on the facts or their check, or hold another item on this card. Write the BIOS program's start-up, the request dispatch, the ordinary services and the interrupt, event, thread and timer services, with Rust behind it for slow parts; unknown requests go to the log. A missing fact is asked of the describer with question_ask and arrives as a numbered fact; do not guess. Each routine gets a test tied to its fact numbers and a record in docs/provenance/ps1-bios/, prompts saved as the rules say. Run nugget bios without reading it, in CI with results that only get better. Commit so the records can name the commit.

---

Do checklist item st_9ca3a0a1 (BIOS writer, part 1) of your card, task_bb6789119f964821a39d0d6d0cd6c5ab. Your fact numbers are PSF-1000 to PSF-2999. Your prompt file is docs/provenance/prompts/ps1-bios-writer.md: read it first, then docs/ps1-bios/rules.md and docs/ps1-bios/building.md. The processor manual is in your room's folder, processor-manual/. Save this prompt, word for word, beside the writer's prompt, as the rules say about prompts.

The prompt file speaks of one routine; you are writing every routine your item names, each with its test and its record. Where a fact says `unknown`, follow "Where a fact says `unknown`" in rules.md. For behaviour that no fact mentions, ask the describer, Marginalia, with question_ask: ask only for the fact, and use the answer only as it stands in the fact files.

For commits, use only commands that show the present state (status, diff, add, commit, rev-parse), never ones that show history or old contents.

The run is long and can be cut off, so keep a short progress note in your room's folder (writer-progress.md: what is written, what is tested, what is next) and read it first if it is there. When the item is done, tick it with task_update and write your result: a plain lead of one or two sentences, a blank line, then what you built, the exact test commands and counts, and what is left.
