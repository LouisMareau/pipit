//! Reads pass and fail out of what a nugget test program prints.

/// Removes terminal colour codes (`ESC [ … letter`) from text that comes in
/// pieces of any size.
#[derive(Default)]
pub struct Plain {
    state: Escape,
}

#[derive(Default)]
enum Escape {
    #[default]
    Outside,
    Started,
    Inside,
}

impl Plain {
    pub fn feed(&mut self, text: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(text.len());
        for &byte in text {
            self.state = match (&self.state, byte) {
                (Escape::Outside, 0x1B) => Escape::Started,
                (Escape::Started, b'[') => Escape::Inside,
                (Escape::Inside, byte) if !byte.is_ascii_alphabetic() => Escape::Inside,
                (Escape::Inside, _) => Escape::Outside,
                _ => {
                    out.push(byte);
                    Escape::Outside
                }
            };
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed,
    /// Not run, which is not a pass.
    Skipped,
}

/// What a test program said about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Every case in the order printed, by its name in the test's source.
    pub cases: Vec<(String, Outcome)>,
}

/// Why the text holds no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoReport {
    /// The summary line is missing, whatever else was printed.
    NoSummary,
    /// The summary and the lines for single cases do not agree.
    Contradiction,
}

impl Report {
    /// Reads everything a program printed, colour codes included or not.
    pub fn read(text: &[u8]) -> Result<Self, NoReport> {
        let plain = Plain::default().feed(text);
        let text = String::from_utf8_lossy(&plain);
        let cases: Vec<_> = text.lines().filter_map(case).collect();
        let summary = text.lines().find_map(summary).ok_or(NoReport::NoSummary)?;
        let report = Self { cases };
        let count = |outcome| report.count(outcome);
        let counted = Summary {
            success: count(Outcome::Failed) == 0,
            tests: report.cases.len(),
            passing: count(Outcome::Passed),
            failing: count(Outcome::Failed),
            skipped: count(Outcome::Skipped),
        };
        if summary != counted {
            return Err(NoReport::Contradiction);
        }
        Ok(report)
    }

    pub fn count(&self, outcome: Outcome) -> usize {
        self.cases.iter().filter(|(_, o)| *o == outcome).count()
    }

    /// Every case ran and passed, and there was at least one.
    pub fn passed(&self) -> bool {
        !self.cases.is_empty() && self.count(Outcome::Passed) == self.cases.len()
    }
}

/// `  ✓ name of the case`, with `_` printed as a space.
fn case(line: &str) -> Option<(String, Outcome)> {
    let (mark, name) = line.trim_end().strip_prefix("  ")?.split_once(' ')?;
    let outcome = match mark {
        "✓" | "+" => Outcome::Passed,
        "X" | "-" => Outcome::Failed,
        "o" => Outcome::Skipped,
        _ => return None,
    };
    Some((name.replace(' ', "_"), outcome))
}

#[derive(PartialEq, Eq)]
struct Summary {
    success: bool,
    tests: usize,
    passing: usize,
    failing: usize,
    skipped: usize,
}

/// `Synthesis: SUCCESS Tests: 23 | Passing: 23 | Failing: 0`, and at times
/// ` | Skipped: 1`.
fn summary(line: &str) -> Option<Summary> {
    let (verdict, counts) = line.trim().strip_prefix("Synthesis: ")?.split_once(' ')?;
    let mut counts = counts.trim_start().split(" | ");
    let mut next = |name: &str| counts.next()?.strip_prefix(name)?.trim().parse().ok();
    Some(Summary {
        success: match verdict {
            "SUCCESS" => true,
            "FAILURE" => false,
            _ => return None,
        },
        tests: next("Tests:")?,
        passing: next("Passing:")?,
        failing: next("Failing:")?,
        skipped: next("Skipped:").unwrap_or(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASS: &str = "\x1b[32m  ✓ first case\x1b[0m\n  + second\n\n\
        Synthesis: \x1b[1;32mSUCCESS\x1b[0m Tests: 2 | Passing: 2 | Failing: 0\n";

    #[test]
    fn a_pass() {
        let report = Report::read(PASS.as_bytes()).unwrap();
        assert!(report.passed());
        let names: Vec<_> = report.cases.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["first_case", "second"]);
    }

    #[test]
    fn a_failure_and_a_skipped_case() {
        let text = "  ✓ a\n  X b\n  o c\n\
            Synthesis: FAILURE Tests: 3 | Passing: 1 | Failing: 1 | Skipped: 1\n";
        let report = Report::read(text.as_bytes()).unwrap();
        assert!(!report.passed());
        assert_eq!(report.cases[1], ("b".into(), Outcome::Failed));
        assert_eq!(report.cases[2], ("c".into(), Outcome::Skipped));

        let text = "  ✓ a\n  o c\n\
            Synthesis: SUCCESS Tests: 2 | Passing: 1 | Failing: 0 | Skipped: 1\n";
        assert!(!Report::read(text.as_bytes()).unwrap().passed(), "skipped is not passed");
    }

    #[test]
    fn no_result_without_a_summary() {
        assert_eq!(Report::read(b"  \xE2\x9C\x93 a\n"), Err(NoReport::NoSummary));
        assert_eq!(Report::read(b""), Err(NoReport::NoSummary));
        let empty = Report::read(b"Synthesis: SUCCESS Tests: 0 | Passing: 0 | Failing: 0");
        assert!(!empty.unwrap().passed(), "no case at all");
    }

    #[test]
    fn numbers_that_disagree() {
        let missing_line = PASS.replace("  + second\n", "");
        assert_eq!(Report::read(missing_line.as_bytes()), Err(NoReport::Contradiction));
        let verdict = PASS.replace("SUCCESS", "FAILURE");
        assert_eq!(Report::read(verdict.as_bytes()), Err(NoReport::Contradiction));
    }

    #[test]
    fn colour_codes_can_be_split_anywhere() {
        let mut plain = Plain::default();
        let out: Vec<u8> = PASS.bytes().flat_map(|b| plain.feed(&[b])).collect();
        assert_eq!(out, Plain::default().feed(PASS.as_bytes()));
        assert!(!out.contains(&0x1B));
        assert!(out.starts_with("  ✓ first case\n".as_bytes()));
    }
}
