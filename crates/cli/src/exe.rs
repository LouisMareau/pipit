//! `pipit exe`: runs a PlayStation test program and says whether it passed.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use pipit_ps1::report::{NoReport, Outcome, Plain, Report};
use pipit_ps1::{Ps1, Stop};

#[derive(clap::Args)]
pub struct Options {
    /// The program, a file that starts with `PS-X EXE`.
    program: PathBuf,
    /// Give up after this many instructions.
    #[arg(long, default_value_t = 300_000_000)]
    max_instructions: u64,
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
    let mut console = match Ps1::new(&file) {
        Ok(console) => console,
        Err(error) => {
            eprintln!("Error: {name}: {error}");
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
    loop {
        let printed = console.take_text();
        screen.show(&printed);
        text.extend(printed);
        if stop != Stop::Limit || left == 0 {
            break;
        }
        let slice = left.min(SLICE);
        stop = console.run(slice);
        left -= slice;
    }
    screen.finish();
    if options.regs {
        println!("{}", console.registers());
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
        Stop::Limit => {
            format!("was still running after {} instructions", options.max_instructions)
        }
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
