# Prompt: PlayStation BIOS writer, fixes before the check, the places that waited for facts

Used on 2026-12-29 by Rasp, together with [the BIOS writer's prompt](ps1-bios-writer.md). It finishes the item of [ps1-bios-writer-fixes.md](ps1-bios-writer-fixes.md): the places an earlier writer left waiting for facts of the describer. The item's text and the words that started this run are below as they were given.

Left out, because it is a long general brief and not about the routines: how Workspace is used, the project's description and file tree, the lists of the vault's notes, decisions and activity, the room's chat, the team, and this card's description, notes, items and results. Also left out: the director's answer to the earlier writer's question, which lists the seven facts and the choice to keep for each; what it says is in the records changed by this run. What of the brief a writer should not have been given is in each record changed by this run.

---

## The item

BIOS writer, fixes before the check, to be done before st_ccb01286 starts. Same limits as BIOS writer parts 1 and 2: a new writer in a fresh session; only the fact list, the processor's manual and Pipit's own code; no other item on this card. Fix the eleven places and the small points listed in this card's result under the search for unexplained values (A: values without a reason or with a wrong one; B: choices not marked `Own choice:`; C: comments out of date). Where no fact mentions the behaviour at all (places 3, 7 and the second case of 9), ask the describer for a fact first. Update each changed routine's record and its test, run the pipit-ps1 tests, clippy and formatting, and commit. (st_83deb077) — bios-writer

## The words that started the run

Finish item st_83deb077. An earlier writer fixed most places and left only those that waited for facts. The facts are now in docs/ps1-bios/facts-calls.md, facts-events.md and facts-pad-card.md in the work folder (uncommitted there; do not revert or commit others' changes). Look in the code for the places marked as waiting for a fact: adding a device and a full device list (PSF-1968, PSF-1963), open with a name over 20 characters or a new file of 0 blocks (PSF-4231, PSF-4232), file calls on a device with no files (PSF-1818), a found name of exactly 20 characters (PSF-4233), SetMem with another size (PSF-1613), and undelete (PSF-4234 and nearby). Turn each into code that follows the fact, or into `Own choice:` where the fact says unknown; if a behaviour has no fact at all, ask the describer. Also check the new facts on other marked choices and comments (PSF-1508, 1509, 1611, 1612, 1716 to 1718, 1962 to 1967, 2114, 2115, 2310, 4220 to 4230) and cite them where the code already makes that choice. Update each changed routine's record and test, run the pipit-ps1 tests, clippy and formatting, commit only your own changes, then tick the item. Save your prompt under docs/provenance/prompts/ as earlier writers did.
