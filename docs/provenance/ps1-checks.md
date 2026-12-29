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
