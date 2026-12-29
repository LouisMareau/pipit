//! `pipit exe`: runs a PlayStation test program and says whether it passed.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use pipit_ps1::report::{NoReport, Outcome, Plain, Report};
use pipit_ps1::{gpu, Card, ExeError, Ps1, Stop, Vram};

#[derive(clap::Args)]
pub struct Options {
    /// The program, a file that starts with `PS-X EXE`.
    program: PathBuf,
    /// Start on Pipit's own BIOS instead of the test scaffolding.
    #[arg(long)]
    pipit_bios: bool,
    /// Start on this BIOS file of your own, 512 KB.
    #[arg(long, conflicts_with = "pipit_bios")]
    bios: Option<PathBuf>,
    /// The memory card in the first slot, a file of 128 KB. It is made if it is not
    /// there, and written back at the end if the program changed it.
    #[arg(long)]
    card: Option<PathBuf>,
    /// Give up after this many instructions.
    #[arg(long, default_value_t = 300_000_000)]
    max_instructions: u64,
    /// Stop after this many frames, for a program that never ends.
    #[arg(long)]
    frames: Option<u32>,
    /// Write all of video memory, 1024 x 512 pixels, as a PNG at the end.
    #[arg(long)]
    vram_png: Option<PathBuf>,
    /// Write the picture on the screen as a PNG at the end.
    #[arg(long)]
    screenshot: Option<PathBuf>,
    /// Keep the terminal colour codes in the program's text.
    #[arg(long)]
    raw: bool,
    /// Print the processor registers at the end.
    #[arg(long)]
    regs: bool,
    /// Trace N instructions (address, opcode, registers) to stderr.
    #[arg(long)]
    trace: Option<u64>,
    /// Skip this many instructions before tracing starts.
    #[arg(long, default_value_t = 0)]
    trace_skip: u64,
}

/// The exit codes.
const PASSED: i32 = 0;
const FAILED: i32 = 1;
const NO_RESULT: i32 = 2;

/// How many instructions run between two looks at the program's text.
const SLICE: u64 = 1_000_000;

pub fn run(options: &Options) -> i32 {
    let name = options.program.display();
    let file = match fs::read(&options.program) {
        Ok(file) => file,
        Err(error) => {
            eprintln!("Error: reading {name}: {error}");
            return NO_RESULT;
        }
    };
    let console = match &options.bios {
        Some(path) => match fs::read(path) {
            Ok(image) => Ps1::with_own_bios(&file, &image),
            Err(error) => {
                eprintln!("Error: reading {}: {error}", path.display());
                return NO_RESULT;
            }
        },
        None if options.pipit_bios => Ps1::with_bios(&file),
        None => Ps1::new(&file),
    };
    let mut console = match console {
        Ok(console) => console,
        Err(error) => {
            let wrong = match (&options.bios, &error) {
                (Some(bios), ExeError::NotABios { .. }) => bios.display(),
                _ => name,
            };
            eprintln!("Error: {wrong}: {error}");
            return NO_RESULT;
        }
    };
    let new_card = match options.card.as_deref().map(insert_card) {
        None => false,
        Some(Ok((card, new))) => {
            console.insert_card(0, Some(card));
            new
        }
        Some(Err(error)) => {
            eprintln!("Error: {error}");
            return NO_RESULT;
        }
    };

    let mut screen = Screen { raw: options.raw, plain: Plain::default(), line: Vec::new() };
    let mut text = Vec::new();
    let mut left = options.max_instructions;
    let mut stop = Stop::Limit;
    if let Some(count) = options.trace {
        let skip = options.trace_skip.min(left);
        stop = console.run(skip);
        left -= skip;
        for _ in 0..count.min(left) {
            if stop != Stop::Limit {
                break;
            }
            eprintln!("{}", console.trace_line());
            stop = console.step().unwrap_or(Stop::Limit);
            left -= 1;
        }
    }
    let mut frames = options.frames.unwrap_or(u32::MAX);
    loop {
        let printed = console.take_text();
        screen.show(&printed);
        text.extend(printed);
        if stop != Stop::Limit || left == 0 || frames == 0 {
            break;
        }
        let before = console.machine.cpu.instructions;
        if options.frames.is_some() {
            stop = console.run_frames(1, left);
            frames -= 1;
        } else {
            stop = console.run(left.min(SLICE));
        }
        // At least 1: a step that only raises an exception runs no instruction.
        left = left.saturating_sub((console.machine.cpu.instructions - before).max(1));
    }
    screen.finish();
    if options.regs {
        println!("{}", console.registers());
    }

    if !console.unknown_requests().list().is_empty() {
        eprint!("Unknown BIOS requests. {}", console.unknown_requests());
    }

    if let Some(path) = &options.card {
        let changed = console.take_save_dirty() || new_card;
        let written = match console.save_data() {
            Some(data) if changed => fs::write(path, data),
            _ => Ok(()),
        };
        if let Err(error) = written {
            eprintln!("Error: writing {}: {error}", path.display());
            return NO_RESULT;
        }
    }

    if let Some(path) = &options.vram_png {
        if let Err(error) = write_vram(path, console.vram()) {
            eprintln!("Error: writing {}: {error}", path.display());
            return NO_RESULT;
        }
    }

    if let Some(path) = &options.screenshot {
        console.take_picture();
        let picture = console.picture();
        let written = crate::write_png(path, &picture.pixels, picture.width, picture.height);
        if let Err(error) = written {
            eprintln!("Error: writing {}: {error}", path.display());
            return NO_RESULT;
        }
    }

    match Report::read(&text) {
        Ok(report) => {
            let (passed, all) = (report.count(Outcome::Passed), report.cases.len());
            if report.passed() {
                println!("Result: PASS, {passed} of {all}");
                return PASSED;
            }
            println!("Result: FAIL, {passed} of {all}");
            for (name, outcome) in &report.cases {
                match outcome {
                    Outcome::Passed => {}
                    Outcome::Failed => println!("  failed: {name}"),
                    Outcome::Skipped => println!("  skipped: {name}"),
                }
            }
            FAILED
        }
        Err(reason) => {
            let reason = match reason {
                NoReport::NoSummary => "it printed no summary",
                NoReport::Contradiction => "its summary does not match its list of tests",
            };
            println!("Result: no test result: {reason}, and {}", describe(stop, options));
            NO_RESULT
        }
    }
}

/// The card in the file at `path`, or a new one if there is no file, and whether
/// it is new.
fn insert_card(path: &Path) -> Result<(Card, bool), String> {
    match fs::read(path) {
        Ok(data) => {
            let card = Card::from_bytes(&data);
            let card = card.ok_or(format!("{} is not a memory card of 128 KB", path.display()))?;
            Ok((card, false))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok((Card::formatted(), true)),
        Err(error) => Err(format!("reading {}: {error}", path.display())),
    }
}

/// The 5 bits of each colour become the upper 5 of 8, so that nothing is lost.
fn write_vram(path: &PathBuf, vram: &Vram) -> anyhow::Result<()> {
    let pixels: Vec<u32> = vram
        .bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&bytes| {
            let pixel = u32::from(u16::from_le_bytes(bytes));
            (pixel & 0x1F) << 19 | (pixel & 0x3E0) << 6 | (pixel & 0x7C00) >> 7
        })
        .collect();
    crate::write_png(path, &pixels, gpu::WIDTH as u32, gpu::HEIGHT as u32)
}

fn describe(stop: Stop, options: &Options) -> String {
    match stop {
        Stop::Exited(code) => format!("ended with exit code {code}"),
        Stop::Returned => "returned from its first function".into(),
        Stop::UnknownCall { vector, function } => {
            format!("called BIOS function {function:X}h at {vector:X}h, which does not exist yet")
        }
        Stop::Exception { code, epc, bad_vaddr } => {
            format!("raised exception {code} at {epc:08X}h (last bad address {bad_vaddr:08X}h)")
        }
        Stop::Limit => match options.frames {
            Some(frames) => format!("was still running after at most {frames} frames"),
            None => {
                format!("was still running after {} instructions", options.max_instructions)
            }
        },
    }
}

/// Shows text by whole lines, since a character can be split between two pieces.
struct Screen {
    raw: bool,
    plain: Plain,
    line: Vec<u8>,
}

impl Screen {
    fn show(&mut self, text: &[u8]) {
        if self.raw {
            self.line.extend(text);
        } else {
            self.line.extend(self.plain.feed(text));
        }
        if let Some(end) = self.line.iter().rposition(|&b| b == b'\n') {
            let rest = self.line.split_off(end + 1);
            print!("{}", String::from_utf8_lossy(&self.line));
            self.line = rest;
        }
        // Only a failed flush is ignored; `print!` panics if the output is closed.
        let _ = std::io::stdout().flush();
    }

    fn finish(self) {
        if !self.line.is_empty() {
            println!("{}", String::from_utf8_lossy(&self.line));
        }
    }
}
