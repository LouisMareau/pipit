//! Runs nugget's processor test programs and compares every case with the
//! recorded results. The programs are not part of the repository:
//! `scripts/build-ps1-tests.sh` builds them.

#[path = "../../../tests/expectations/ps1.rs"]
mod expectations;

use pipit_common::expectations::Score;
use pipit_ps1::report::{Outcome, Report};
use pipit_ps1::Ps1;

/// The longest program, `icache`, needs about 3.2 million.
const MAX_INSTRUCTIONS: u64 = 300_000_000;

// One test for all three, because they may write to the same record.
#[test]
fn nugget_processor_tests() {
    for suite in ["cpu", "load-delay", "icache"] {
        let path = format!("nugget/{suite}.ps-exe");
        let Some(path) = expectations::test_file(&path, "build-ps1-tests.sh") else {
            continue;
        };
        let mut console = Ps1::new(&std::fs::read(path).unwrap()).unwrap();
        let stop = console.run(MAX_INSTRUCTIONS);
        let text = console.take_text();
        let printed = String::from_utf8_lossy(&text);
        println!("{printed}");
        let report = Report::read(&text)
            .unwrap_or_else(|error| panic!("{suite} gave no result: {error:?}, {stop:?}"));
        let measured: Vec<_> = report
            .cases
            .into_iter()
            .map(|(name, outcome)| {
                // A skipped case did not pass.
                let passed = outcome == Outcome::Passed;
                (name, if passed { Score::Pass } else { Score::Fail })
            })
            .collect();
        expectations::compare(suite, &measured);
    }
}
