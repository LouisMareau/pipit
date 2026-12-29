//! `pipit bench` for a PlayStation program: the same work and the same figures as
//! the web app's speed page (web/src/bench.ts).

use std::time::Instant;

use pipit_ps1::speed::{Drawing, Switched};
use pipit_ps1::{Interpreter, Ps1};

/// Frames before the measuring starts.
const WARM_UP: u32 = 120;

/// What the measured frames of a pass came to.
struct Pass {
    console: Ps1<Interpreter, Switched>,
    instructions: u64,
    commands: u64,
    /// The milliseconds of each frame.
    times: Vec<f64>,
}

/// Runs the program from its start.
fn pass(program: &[u8], frames: u32, drawing: Drawing) -> anyhow::Result<Pass> {
    let mut console = Ps1::with_parts(program, Interpreter, Switched::default())?;
    let mut copy: Vec<u32> = Vec::new();
    let mut run = |console: &mut Ps1<Interpreter, Switched>, frames| {
        let mut times = Vec::new();
        for _ in 0..frames {
            let start = Instant::now();
            let stop = console.run_frame();
            copy.clear();
            copy.extend(&console.picture().pixels);
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            anyhow::ensure!(stop.is_none(), "the program stopped: {stop:?}");
        }
        Ok(times)
    };
    // Counting begins with the measured frames.
    console.renderer.drawing = if drawing == Drawing::Counted { Drawing::Off } else { drawing };
    run(&mut console, WARM_UP)?;
    console.renderer.drawing = drawing;
    let cpu = &console.machine.cpu;
    let (instructions, commands) = (cpu.instructions, cpu.gte.commands);
    let times = run(&mut console, frames)?;
    let cpu = &console.machine.cpu;
    let (instructions, commands) = (cpu.instructions - instructions, cpu.gte.commands - commands);
    Ok(Pass { console, instructions, commands, times })
}

/// The time that `part` of the frames did not go over.
fn within(times: &[f64], part: f64) -> f64 {
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[((sorted.len() as f64 * part).ceil() as usize).max(1) - 1]
}

fn mean(times: &[f64]) -> f64 {
    times.iter().sum::<f64>() / times.len() as f64
}

pub fn run(program: &[u8], frames: u32) -> anyhow::Result<()> {
    anyhow::ensure!(frames > 0, "at least one frame has to be measured");
    let counted = pass(program, frames, Drawing::Counted)?;
    let counts = counted.console.renderer.counts;
    let each = |count: u64| (count as f64 / f64::from(frames)).round();
    println!(
        "in a frame: {} instructions, {} 3D commands, {} triangles, {} pixels ({} blended)",
        each(counted.instructions),
        each(counted.commands),
        each(counts.triangles),
        each(counts.pixels),
        each(counts.blended),
    );
    let times = pass(program, frames, Drawing::On)?.times;
    let undrawn = pass(program, frames, Drawing::Off)?.times;
    let (total, rest) = (mean(&times), mean(&undrawn));
    println!(
        "{frames} frames after {WARM_UP}: median {:.2} ms, slow frame (95 of 100 are faster) {:.2} ms, \
         worst {:.2} ms, mean {total:.2} ms",
        within(&times, 0.5),
        within(&times, 0.95),
        within(&times, 1.0),
    );
    println!(
        "of the mean: software picture {:.2} ms, processor, 3D unit and the rest {rest:.2} ms",
        total - rest
    );
    let rate = counted.console.frame_rate();
    println!("{:.1}x real time ({rate:.2} frames a second)", 1000.0 / total / rate);
    Ok(())
}
