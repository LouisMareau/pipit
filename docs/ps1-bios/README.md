# PlayStation BIOS

Pipit has its own PlayStation BIOS, so that a player needs no BIOS file. **It is written and checked ([how](../legal.md#how-the-bios-was-made)), and it has no disc services.** These pages hold what games ask of a BIOS, and how Pipit's own is independently written.

## The facts

Numbered facts in plain words, each with its source. None is confirmed on a console yet, and many points are marked unknown.

| File | Covers | Numbers |
|------|--------|---------|
| [facts-calls.md](facts-calls.md) | start-up and ordinary services | `PSF-1000` to `PSF-1999` |
| [facts-events.md](facts-events.md) | interrupts, exceptions, events, threads, timers | `PSF-2000` to `PSF-2999` |
| [facts-pad-card.md](facts-pad-card.md) | controller port and controllers, memory cards | `PSF-3000` to `PSF-4999` |

Disc services are not written yet (`PSF-5000` on). The [index of areas](facts-calls.md#index-of-areas) shows where each subject is. Each file ends with its open points.

## How it is made

| Page | What it says |
|------|--------------|
| [rules.md](rules.md) | who does what, who may read what, how a fact is written, what happens when a game asks for something unknown |
| [building.md](building.md) | how the BIOS is built and tested, and how its program calls into Rust |
| [checking.md](checking.md) | how new PlayStation code is checked for being too similar to other projects |
| [The record form](../provenance/ps1-bios/TEMPLATE.md) | what is noted for each routine; the records go in the same folder |
| [The writer's prompt](../provenance/prompts/ps1-bios-writer.md) | what a writer run is told |
| [Sources](../sources.md) | where the facts come from |

## If you are writing BIOS code

Read [the rules](rules.md) first. A writer is given the fact files, the processor manual and Pipit's code, with the writer's prompt. A writer may also read this page, the rules, [building.md](building.md) and the record form. `checking.md` is not one of the things a writer is given, and the rules list what is kept out.
