//! Runs the geometry program of ps1-tests, 1,150 cases, and compares how many fail
//! with the recorded results. The program is not part of the repository:
//! `scripts/fetch-ps1-tests.sh` downloads it.

#[path = "../../../tests/expectations/ps1.rs"]
mod expectations;

use pipit_common::expectations::Score;
use pipit_ps1::{Ps1, Stop};

/// 50 for the registers and 50 for each of the 22 commands.
const CASES: u32 = 1150;
/// Own choice, no measurement is recorded: it makes a program that never finishes fail
/// the test instead of hanging it.
const MAX_INSTRUCTIONS: u64 = 300_000_000;
/// It is looked at this often whether the program has printed its last line. After
/// that it waits for ever.
const LOOK_EVERY: u64 = 1_000_000;

#[test]
fn every_command_and_register() {
    let Some(file) =
        expectations::test_file("ps1-tests/test-all/test-all.ps-exe", "fetch-ps1-tests.sh")
    else {
        return;
    };
    let mut console = Ps1::new(&std::fs::read(file).unwrap()).unwrap();
    let mut text = String::new();
    for _ in 0..MAX_INSTRUCTIONS / LOOK_EVERY {
        let stop = console.run(LOOK_EVERY);
        text += &String::from_utf8_lossy(&console.take_text());
        if stop != Stop::Limit || text.contains("Done.") {
            println!("{stop:?}");
            break;
        }
    }
    println!("{text}");
    let number = |name: &str| -> Option<u32> {
        text.rsplit_once(name)?.1.lines().next()?.trim().parse().ok()
    };
    let mut measured = Vec::new();
    match (number("Passed tests:"), number("Failed tests:")) {
        (Some(passed), Some(failed)) if passed + failed == CASES && text.contains("Done.") => {
            measured.push(("finishes".to_string(), Score::Pass));
            measured.push(("failed_tests".to_string(), Score::Differ(failed)));
        }
        _ => measured.push(("finishes".to_string(), Score::Fail)),
    }
    expectations::compare("gte-test-all", &measured);
}
