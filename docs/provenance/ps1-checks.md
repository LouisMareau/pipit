# Checks of the rest of the PlayStation code

The procedure is in [`docs/ps1-bios/checking.md`](../ps1-bios/checking.md). The BIOS routines' answers are in their records in [`ps1-bios/`](ps1-bios/).

## 2026-12-29

Files checked: `crates/ps1/src/card.rs`, `crates/ps1/src/sio.rs`, `crates/ps1/src/requests.rs`, `crates/ps1/src/lib.rs`, `crates/ps1/src/memory.rs`, `crates/ps1/src/events.rs`, `crates/ps1/src/exe.rs`, `crates/ps1/src/compare.rs`, `crates/ps1/src/placeholders.rs`, `crates/ps1/src/bios/mod.rs`, `crates/ps1/src/bios/asm.rs`, `crates/ps1/src/bios/host.rs`, `crates/ps1/src/bios/parts.rs`, `crates/ps1/src/bios/parts/bytes.rs`, `crates/ps1/src/bios/program.rs`, `crates/ps1/src/bios/program/code.rs`, `crates/ps1/src/bios/program/ram.rs`, `crates/ps1/src/bios/program/card_ram.rs`, `crates/ps1/src/bios/program/testing.rs`, `crates/ps1/tests/console.rs`, `crates/ps1/tests/nugget.rs`, `crates/cli/src/exe.rs`, `crates/wasm/src/lib.rs`, `scripts/build-ps1-tests.sh`, `tests/expectations/ps1.rs`, `tests/expectations/ps1.txt`

| Field | Entry |
|-------|-------|
| Checker | Assay (bios-checker), item `st_ccb01286` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Date | 2026-12-29 |
| Commit checked | `bd47c7e29e735501e751d7389f61f01b9689deaf` |
| Unexplained-values search | Done before the check by Iris, items `st_abd8e450` and `st_2a81eff6` |
| Versions compared | OpenBIOS: nugget `8ef38900f8a4e1b717d082f67cc7c7f6711c4bca`; PCSX-Redux `94515442160b9c9415f5dda1a146a3f79e65c171`; Mednafen 1.32.1 and Beetle PSX `1f313ad6c72f971ce76676c34e273a29b5d74443`; DuckStation `562fce1068c47c074f3523b4fd4cbd9a0a26cf37` |
| Answer | `fine` |

## 2026-12-29, second check

Files checked: `crates/ps1/src/memory.rs`, `crates/wasm/src/lib.rs`, `scripts/lib/ps1-asm.mjs`, `scripts/lib/ps1-control-check.mjs`, `scripts/lib/ps1-demo.mjs`, `scripts/lib/ps1-save-demo.mjs`, `scripts/lib/ps1-web-check.mjs`, `scripts/make-ps1-programs.mjs`, `scripts/ps1-web.mjs`, `scripts/smoke-web.mjs`, `web/src/features/pad.ts`, `web/src/features/ps1-bios.ts`, `web/src/features/saves.ts`, `web/src/platform/emulator-client.ts`, `web/src/platform/input.ts`, `web/src/platform/worker.ts`, `web/src/types.ts`, `web/src/ui/app.ts`, `web/src/ui/controller-settings.ts`, `web/src/ui/icons.ts`, `web/src/ui/keyboard-settings.ts`, `web/src/ui/layout-editor.ts`, `web/src/ui/library.ts`, `web/src/ui/request-log.ts`, `web/src/ui/styles.css`, `web/src/ui/touch-controls.ts`, `web/tests/pad.test.mjs`

| Field | Entry |
|-------|-------|
| Checker | Touchstone (bios-checker), item `st_c249441c` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Date | 2026-12-29 |
| Commit checked | `20cec77670f967f5b1ddf053b7bea9c4df41cdca` |
| Unexplained-values search | Done before the check by Iris, item `st_f04f85bd`, with the origins added by Solder, item `st_c7a62749` |
| Versions compared | OpenBIOS: nugget `8ef38900f8a4e1b717d082f67cc7c7f6711c4bca`; PCSX-Redux `94515442160b9c9415f5dda1a146a3f79e65c171`; Mednafen 1.32.1 and Beetle PSX `1f313ad6c72f971ce76676c34e273a29b5d74443`; DuckStation `cd07dfb12f76de5ffb3d6f8f4b7f1a4adea7badb` |
| Answer | `fine` |

## 2026-12-29, third check

Files checked: `crates/ps1/src/lib.rs`, `crates/ps1/src/memory.rs`, `crates/ps1/src/compare.rs`, `crates/ps1/src/placeholders.rs`, `crates/ps1/tests/console.rs`, `crates/ps1/tests/nugget.rs`, `crates/wasm/src/lib.rs`, `crates/cli/src/bench.rs`, `scripts/build-ps1-tests.sh`, `scripts/smoke-web.mjs`, `scripts/lib/ps1-asm.mjs`, `scripts/lib/ps1-demo.mjs`, `scripts/lib/ps1-web-check.mjs`, `tests/expectations/ps1.txt`, `web/src/platform/worker.ts`, `web/src/platform/emulator-client.ts`, `web/src/types.ts`, `web/src/ui/app.ts`, `web/src/ui/library.ts`, `web/src/ui/styles.css`, `crates/mips/src/gte.rs`, `crates/mips/src/gte/delays.rs`, `crates/mips/src/interpreter.rs`, `crates/mips/src/lib.rs`, `crates/mips/tests/gte.rs`, `crates/mips/tests/processor.rs`, `crates/mips/tests/r3000.rs`, `crates/ps1/src/speed.rs`, `crates/ps1/src/standin.rs`, `crates/ps1/src/gpu/mod.rs`, `crates/ps1/src/gpu/software.rs`, `crates/ps1/tests/geometry.rs`, `crates/ps1/tests/models.rs`, `scripts/lib/ps1-3d.mjs`, `scripts/lib/ps1-cube.mjs`, `scripts/lib/ps1-scene.mjs`, `scripts/ps1-scene.mjs`, `scripts/bench-web.mjs`, `scripts/phone-bench.mjs`, `scripts/build-ps1-demo.sh`, `web/src/bench.ts`, `web/src/platform/bench-worker.ts`, `web/src/features/speed.ts`

| Field | Entry |
|-------|-------|
| Checker | Loupe (bios-checker), item `st_548a5a66` |
| Model and version | Claude Opus 5.5 (`claude-opus-5-5`) |
| Date | 2026-12-29 |
| Commit checked | `59810ced5cd58befe05093883f393baf866b08af` |
| Unexplained-values search | Iris, item `st_3e6a83e3`, 2026-12-29, at `59810ce` |
| Versions compared | OpenBIOS: nugget `8ef38900f8a4e1b717d082f67cc7c7f6711c4bca`; PCSX-Redux `94515442160b9c9415f5dda1a146a3f79e65c171`; Mednafen 1.32.1 and Beetle PSX `1f313ad6c72f971ce76676c34e273a29b5d74443`; DuckStation `cd07dfb12f76de5ffb3d6f8f4b7f1a4adea7badb` |
| Answer | `fine` |

**Order of the steps (added by Rivet, item `st_7b22e2ca`, not by the checker):** the unexplained-values search named in the table ran alongside this check, not before it as [the procedure](../ps1-bios/checking.md#constants-tables-and-comments-nobody-can-explain) asks. Both looked at `59810ce`. The search found values without an origin; the notes on them were added after the check had answered, under the same item `st_7b22e2ca`, as comments and one entry in [`sources.md`](../sources.md). No value or behaviour changed. The commit checked does not contain these notes.
