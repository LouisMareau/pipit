//! Runs nugget's processor, transfer, timer, drawing and geometry test programs and compares
//! every case with the recorded results. The programs are not part of the repository:
//! `scripts/build-ps1-tests.sh` builds them.

#[path = "../../../tests/expectations/ps1.rs"]
mod expectations;

use pipit_common::expectations::Score;
use pipit_ps1::report::{Outcome, Report};
use pipit_ps1::{Ps1, Stop};
use std::sync::Mutex;

/// Most programs need fewer than 150 million.
const MAX_INSTRUCTIONS: u64 = 300_000_000;

/// The programs run side by side, but only one may write to the record at a time.
static RECORD: Mutex<()> = Mutex::new(());

/// Runs `file`, below the folder of the programs, and compares it as `suite`.
///
/// Besides its cases a program has the line `finishes`: whether it came to its
/// end with a summary that fits them. One that does not has no other result.
fn check(suite: &str, file: &str, max_instructions: u64) {
    let Some((stop, text)) = run(file, max_instructions) else {
        return;
    };
    let mut measured = Vec::new();
    match Report::read(&text) {
        Ok(report) => {
            measured.push(("finishes".to_string(), Score::Pass));
            measured.extend(report.cases.into_iter().map(|(name, outcome)| {
                // A skipped case did not pass.
                let passed = outcome == Outcome::Passed;
                (name, if passed { Score::Pass } else { Score::Fail })
            }));
        }
        Err(error) => {
            println!("{suite} gave no result: {error:?}, {stop:?}");
            measured.push(("finishes".to_string(), Score::Fail));
        }
    }
    compare(suite, &measured);
}

/// How the program ended and what it printed, `None` if it is not there.
fn run(file: &str, max_instructions: u64) -> Option<(Stop, Vec<u8>)> {
    let path = format!("nugget/{file}.ps-exe");
    let path = expectations::test_file(&path, "build-ps1-tests.sh")?;
    let mut console = Ps1::new(&std::fs::read(path).unwrap()).unwrap();
    let stop = console.run(max_instructions);
    let text = console.take_text();
    println!("{}", String::from_utf8_lossy(&text));
    Some((stop, text))
}

fn compare(suite: &str, measured: &[(String, Score)]) {
    let _guard = RECORD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    expectations::compare(suite, measured);
}

/// This one has a summary of its own, with numbers but no names.
#[test]
fn raster_cull_disambiguation() {
    let Some((stop, text)) = run("raster/cull-disambiguation", MAX_INSTRUCTIONS) else {
        return;
    };
    let text = String::from_utf8_lossy(&text);
    let number = |name: &str| {
        let after = text.rsplit_once(name)?.1.trim_start();
        after.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u32>().ok()
    };
    let numbers = (number("| Passing:"), number("| Failing:"), number("=== Checks:"));
    let (finishes, passes) = match numbers {
        (Some(passing), Some(failing), Some(checks)) => {
            let fits = passing + failing == checks && checks == 27 && stop == Stop::Exited(0);
            (fits, fits && failing == 0)
        }
        _ => (false, false),
    };
    let score = |good| if good { Score::Pass } else { Score::Fail };
    let measured = [("finishes", score(finishes)), ("all_27_checks", score(passes))];
    compare("raster-cull-disambiguation", &measured.map(|(name, s)| (name.to_string(), s)));
}

/// This one prints a letter per command, input and distance between write and use,
/// and counts those that are not what six consoles gave.
#[test]
fn gte_write_to_use() {
    let Some((stop, text)) = run("gte/write-to-use", MAX_INSTRUCTIONS) else {
        return;
    };
    let text = String::from_utf8_lossy(&text);
    let mismatches = ["GWU-PASS mismatches=", "GWU-FAIL mismatches="]
        .iter()
        .find_map(|name| text.rsplit_once(name)?.1.lines().next()?.trim().parse().ok());
    let finishes = text.contains("GWU-DONE cells=271 blind=0 ") && matches!(stop, Stop::Exited(_));
    let mut measured = Vec::new();
    match mismatches {
        Some(count) if finishes => {
            measured.push(("finishes".to_string(), Score::Pass));
            measured.push(("mismatches".to_string(), Score::Differ(count)));
        }
        _ => measured.push(("finishes".to_string(), Score::Fail)),
    }
    compare("gte-write-to-use", &measured);
}

macro_rules! programs {
    ($($name:ident: $suite:literal, $file:literal, $max:expr;)*) => {
        $(#[test]
        fn $name() {
            check($suite, $file, $max);
        })*
    };
}

programs! {
    cpu: "cpu", "cpu", MAX_INSTRUCTIONS;
    load_delay: "load-delay", "load-delay", MAX_INSTRUCTIONS;
    icache: "icache", "icache", MAX_INSTRUCTIONS;
    dma: "dma-dma", "dma/dma", MAX_INSTRUCTIONS;
    dma_list_end_window: "dma-list-end-window", "dma/list-end-window", MAX_INSTRUCTIONS;
    dma_rewrite2: "dma-rewrite2", "dma/rewrite2", MAX_INSTRUCTIONS;
    dma_ram_edge: "dma-ram-edge", "dma/ram-edge", MAX_INSTRUCTIONS;
    // It waits 3,000 times for a sound chip that does not answer, which takes
    // 2.7 thousand million.
    dma_edges: "dma-edges", "dma/edges", 4_000_000_000;
    timers: "timers-timers", "timers/timers", MAX_INSTRUCTIONS;
    timers_irq_modes: "timers-irq-modes", "timers/irq-modes", MAX_INSTRUCTIONS;
    gte: "gte-gte", "gte/gte", MAX_INSTRUCTIONS;
    gte_read_delay: "gte-read-delay", "gte/read-delay", MAX_INSTRUCTIONS;
    gte_store_delay_branch: "gte-store-delay-branch", "gte/store-delay-branch", MAX_INSTRUCTIONS;
    gte_store_results: "gte-store-results", "gte/store-results", MAX_INSTRUCTIONS;
    raster_abr_matrix: "raster-abr-matrix", "raster/abr-matrix", MAX_INSTRUCTIONS;
    raster_affine: "raster-affine", "raster/affine", MAX_INSTRUCTIONS;
    raster_cross_primitive_mask: "raster-cross-primitive-mask", "raster/cross-primitive-mask", MAX_INSTRUCTIONS;
    raster_cull_thresholds: "raster-cull-thresholds", "raster/cull-thresholds", MAX_INSTRUCTIONS;
    raster_dither: "raster-dither", "raster/dither", MAX_INSTRUCTIONS;
    raster_dither_classes: "raster-dither-classes", "raster/dither-classes", MAX_INSTRUCTIONS;
    raster_dither_semi: "raster-dither-semi", "raster/dither-semi", MAX_INSTRUCTIONS;
    raster_edge_walker_precision: "raster-edge-walker-precision", "raster/edge-walker-precision", MAX_INSTRUCTIONS;
    raster_edge_walker_stress: "raster-edge-walker-stress", "raster/edge-walker-stress", MAX_INSTRUCTIONS;
    raster_edges_clipping: "raster-edges-clipping", "raster/edges-clipping", MAX_INSTRUCTIONS;
    raster_gouraud_color: "raster-gouraud-color", "raster/gouraud-color", MAX_INSTRUCTIONS;
    raster_line_endpoints_mask_bit: "raster-line-endpoints-mask-bit", "raster/line-endpoints-mask-bit", MAX_INSTRUCTIONS;
    raster_lines: "raster-lines", "raster/lines", MAX_INSTRUCTIONS;
    raster_narrow_area: "raster-narrow-area", "raster/narrow-area", MAX_INSTRUCTIONS;
    raster_quad_flat: "raster-quad-flat", "raster/quad-flat", MAX_INSTRUCTIONS;
    raster_row_walk_drift: "raster-row-walk-drift", "raster/row-walk-drift", MAX_INSTRUCTIONS;
    raster_semi_gate: "raster-semi-gate", "raster/semi-gate", MAX_INSTRUCTIONS;
    raster_slanted_gouraud: "raster-slanted-gouraud", "raster/slanted-gouraud", MAX_INSTRUCTIONS;
    raster_stride_sign_cross: "raster-stride-sign-cross", "raster/stride-sign-cross", MAX_INSTRUCTIONS;
    raster_stride_sweep: "raster-stride-sweep", "raster/stride-sweep", MAX_INSTRUCTIONS;
    raster_tex_depth_3: "raster-tex-depth-3", "raster/tex-depth-3", MAX_INSTRUCTIONS;
    raster_tex_rect: "raster-tex-rect", "raster/tex-rect", MAX_INSTRUCTIONS;
    raster_tex_window_exhaustive: "raster-tex-window-exhaustive", "raster/tex-window-exhaustive", MAX_INSTRUCTIONS;
    raster_texture_basic: "raster-texture-basic", "raster/texture-basic", MAX_INSTRUCTIONS;
    raster_texture_window_8_15: "raster-texture-window-8-15", "raster/texture-window-8-15", MAX_INSTRUCTIONS;
    raster_uv_boundary: "raster-uv-boundary", "raster/uv-boundary", MAX_INSTRUCTIONS;
    raster_uv_overflow: "raster-uv-overflow", "raster/uv-overflow", MAX_INSTRUCTIONS;
}
