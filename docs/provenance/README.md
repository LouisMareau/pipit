# Provenance records

This folder holds the records of how Pipit is made, so that anyone can read them. Every routine of the PlayStation BIOS has a record; the check has not been done yet. The facts, rules and checking behind it are in [../ps1-bios/](../ps1-bios/README.md).

| Where | What goes there |
|-------|-----------------|
| `ps1-bios/` | One record per BIOS routine: model and version, the prompts and files it was given, the numbers of the facts used, the commit, and the result of the check. Start from [the blank form](ps1-bios/TEMPLATE.md). |
| `prompts/` | The prompts, such as [the BIOS writer's](prompts/ps1-bios-writer.md) |
| `ps1-checks.md` | Results of the [checks](../ps1-bios/checking.md) on the rest of the PlayStation code. The first check creates it. |
| [`decisions.md`](decisions.md) | Design decisions made by people: who, when, what and why |

These files are tracked in git. Never put ROMs, BIOS files or leaked material in them. The sources Pipit learns from are listed in [../sources.md](../sources.md).
