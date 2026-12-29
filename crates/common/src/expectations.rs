//! Compares what test programs did with the results recorded for them, so that a
//! result can neither get worse nor get better unnoticed.
//!
//! A record is text with one line per test: suite, test, result, and a reason
//! where the result is not perfect. `#` starts a comment line. Reading and
//! writing the file is left to the caller.

use std::cmp::Ordering;
use std::fmt;

/// What a test that counts its cases has when all of them pass.
const ALL: u32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Score {
    Fail,
    Pass,
    /// How many of a test's 1,000 cases passed.
    Count(u32),
    /// How many pixels of a picture, or cases of a program that only counts them, are
    /// wrong, written `d12`. Fewer is better.
    Differ(u32),
}

impl Score {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "fail" => Some(Self::Fail),
            "pass" => Some(Self::Pass),
            _ => match text.strip_prefix('d') {
                Some(count) => count.parse().ok().map(Self::Differ),
                None => text.parse().ok().filter(|&n| n <= ALL).map(Self::Count),
            },
        }
    }

    fn perfect(self) -> bool {
        matches!(self, Self::Pass | Self::Count(ALL) | Self::Differ(0))
    }

    /// Better is greater. `None` for two that measure different things.
    fn against(self, recorded: Self) -> Option<Ordering> {
        match (self, recorded) {
            (Self::Count(a), Self::Count(b)) => Some(a.cmp(&b)),
            (Self::Differ(a), Self::Differ(b)) => Some(b.cmp(&a)),
            (Self::Pass | Self::Fail, Self::Pass | Self::Fail) => {
                Some((self == Self::Pass).cmp(&(recorded == Self::Pass)))
            }
            _ => None,
        }
    }
}

impl fmt::Display for Score {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Fail => f.pad("fail"),
            Self::Pass => f.pad("pass"),
            Self::Count(n) => f.pad(&n.to_string()),
            Self::Differ(n) => f.pad(&format!("d{n}")),
        }
    }
}

struct Line<'a> {
    suite: &'a str,
    test: &'a str,
    score: Score,
    reason: &'a str,
}

impl<'a> Line<'a> {
    /// `None` for a comment or an empty line.
    fn parse(text: &'a str) -> Result<Option<Self>, String> {
        let mut rest = text.trim();
        if rest.is_empty() || rest.starts_with('#') {
            return Ok(None);
        }
        let mut word = || {
            let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            rest = after.trim_start();
            word
        };
        let (suite, test, score) = (word(), word(), word());
        let score = Score::parse(score).ok_or(format!("cannot read this line: {text}"))?;
        Ok(Some(Self { suite, test, score, reason: rest }))
    }

    fn write(&self) -> String {
        let Self { suite, test, score, reason } = self;
        format!("{suite:<10} {test:<40} {score:<6} {reason}").trim_end().to_string()
    }
}

/// Checks everything `suite` did against the record. The error lists every
/// difference, better results included: those have to be recorded.
pub fn check(record: &str, suite: &str, measured: &[(String, Score)]) -> Result<(), String> {
    let mut problems = Vec::new();
    let mut seen = Vec::new();
    for line in record.lines() {
        let line = match Line::parse(line) {
            Ok(Some(line)) if line.suite == suite => line,
            Ok(_) => continue,
            Err(problem) => {
                problems.push(problem);
                continue;
            }
        };
        let Line { test, score: recorded, reason, .. } = line;
        if seen.contains(&test) {
            problems.push(format!("{suite} {test}: recorded twice"));
            continue;
        }
        seen.push(test);
        if !recorded.perfect() && reason.is_empty() {
            problems.push(format!("{suite} {test}: recorded as {recorded} without a reason"));
        }
        let Some((_, now)) = measured.iter().find(|(name, _)| name == test) else {
            problems.push(format!("{suite} {test}: recorded, but it did not run"));
            continue;
        };
        problems.extend(match now.against(recorded) {
            Some(Ordering::Equal) => None,
            Some(Ordering::Less) => Some(format!("{suite} {test}: worse, {now} was {recorded}")),
            Some(Ordering::Greater) => {
                Some(format!("{suite} {test}: better, {now} was {recorded}; record it"))
            }
            None => Some(format!("{suite} {test}: {now} cannot be compared with {recorded}")),
        });
    }
    for (index, (test, now)) in measured.iter().enumerate() {
        if measured[..index].iter().any(|(name, _)| name == test) {
            problems.push(format!("{suite} {test}: ran twice under one name"));
        } else if !seen.contains(&test.as_str()) {
            problems.push(format!("{suite} {test}: {now}, but it is not recorded"));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// The record with the better results and new tests of `suite` written in.
/// Everything else stays as it is. A worse or missing result is an error: only a
/// person lowers a record.
pub fn update(record: &str, suite: &str, measured: &[(String, Score)]) -> Result<String, String> {
    let mut lines = Vec::new();
    let mut problems = Vec::new();
    let mut known = Vec::new();
    // Where new tests go: behind the last line of their suite.
    let mut end = None;
    for text in record.lines() {
        let mut text = text.to_string();
        if let Some(line) = Line::parse(&text)?.filter(|line| line.suite == suite) {
            end = Some(lines.len() + 1);
            known.push(line.test.to_string());
            let now = measured.iter().find(|(name, _)| name == line.test).map(|&(_, now)| now);
            match now.and_then(|now| Some((now, now.against(line.score)?))) {
                Some((_, Ordering::Equal)) => {}
                Some((score, Ordering::Greater)) => {
                    let reason = if score.perfect() { "" } else { line.reason };
                    text = Line { score, reason, ..line }.write();
                }
                _ => problems.push(format!(
                    "{suite} {}: {} was {}; lower the record by hand if that is right",
                    line.test,
                    now.map_or("did not run".into(), |now| now.to_string()),
                    line.score
                )),
            }
        }
        lines.push(text);
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let new = measured
        .iter()
        .filter(|(test, _)| !known.contains(test))
        .map(|(test, score)| Line { suite, test, score: *score, reason: "" }.write());
    let end = end.unwrap_or(lines.len());
    lines.splice(end..end, new);
    Ok(lines.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use Score::{Count, Differ, Fail, Pass};

    const RECORD: &str = "\
# suite test result reason
a one 1000
a two 990 rounding
b one pass
b two fail no graphics yet
";

    fn measured(scores: &[(&str, Score)]) -> Vec<(String, Score)> {
        scores.iter().map(|&(test, score)| (test.to_string(), score)).collect()
    }

    fn problem(record: &str, suite: &str, scores: &[(&str, Score)]) -> String {
        check(record, suite, &measured(scores)).unwrap_err()
    }

    #[test]
    fn the_same_results_pass() {
        assert_eq!(
            check(RECORD, "a", &measured(&[("two", Count(990)), ("one", Count(1000))])),
            Ok(())
        );
        assert_eq!(check(RECORD, "b", &measured(&[("one", Pass), ("two", Fail)])), Ok(()));
    }

    #[test]
    fn a_worse_result_fails() {
        let text = problem(RECORD, "a", &[("one", Count(999)), ("two", Count(990))]);
        assert_eq!(text, "a one: worse, 999 was 1000");
        let text = problem(RECORD, "b", &[("one", Fail), ("two", Fail)]);
        assert_eq!(text, "b one: worse, fail was pass");
    }

    #[test]
    fn a_better_result_fails_until_it_is_recorded() {
        let text = problem(RECORD, "a", &[("one", Count(1000)), ("two", Count(991))]);
        assert_eq!(text, "a two: better, 991 was 990; record it");
        let text = problem(RECORD, "b", &[("one", Pass), ("two", Pass)]);
        assert_eq!(text, "b two: better, pass was fail; record it");
    }

    #[test]
    fn a_picture_is_better_with_fewer_wrong_pixels() {
        let record = "p one d12 rounding\np two d0";
        assert_eq!(
            check(record, "p", &measured(&[("one", Differ(12)), ("two", Differ(0))])),
            Ok(())
        );
        let text = problem(record, "p", &[("one", Differ(13)), ("two", Differ(1))]);
        assert_eq!(text, "p one: worse, d13 was d12\np two: worse, d1 was d0");
        let text = problem(record, "p", &[("one", Differ(2)), ("two", Pass)]);
        assert_eq!(
            text,
            "p one: better, d2 was d12; record it\np two: pass cannot be compared with d0"
        );
        assert_eq!(
            problem("p one d1", "p", &[("one", Differ(1))]),
            "p one: recorded as d1 without a reason"
        );
        let updated = update(record, "p", &measured(&[("one", Differ(0)), ("two", Differ(0))]));
        let line = |test| format!("{:<10} {test:<40} d0\n", "p");
        assert_eq!(updated.unwrap(), line("one") + "p two d0\n");
    }

    #[test]
    fn a_test_missing_on_either_side_fails() {
        assert_eq!(problem(RECORD, "b", &[("one", Pass)]), "b two: recorded, but it did not run");
        let text = problem(RECORD, "b", &[("one", Pass), ("two", Fail), ("three", Pass)]);
        assert_eq!(text, "b three: pass, but it is not recorded");
        assert_eq!(problem(RECORD, "c", &[("one", Pass)]), "c one: pass, but it is not recorded");
    }

    #[test]
    fn an_imperfect_result_needs_a_reason() {
        assert_eq!(
            problem("b one fail", "b", &[("one", Fail)]),
            "b one: recorded as fail without a reason"
        );
        assert_eq!(
            problem("a one 999", "a", &[("one", Count(999))]),
            "a one: recorded as 999 without a reason"
        );
    }

    #[test]
    fn a_doubtful_record_fails() {
        assert_eq!(
            problem("b one pass\nb one pass", "b", &[("one", Pass)]),
            "b one: recorded twice"
        );
        let twice = [("one", Pass), ("one", Fail)];
        assert_eq!(problem("b one pass", "b", &twice), "b one: ran twice under one name");
        assert_eq!(problem("b one", "b", &[]), "cannot read this line: b one");
        assert_eq!(problem("a one 1001", "b", &[]), "cannot read this line: a one 1001");
        let text = problem("b one pass", "b", &[("one", Count(1000))]);
        assert_eq!(text, "b one: 1000 cannot be compared with pass");
    }

    #[test]
    fn an_update_writes_better_and_new_results_only() {
        let now = measured(&[("one", Pass), ("two", Pass), ("three", Fail)]);
        let updated = update(RECORD, "b", &now).unwrap();
        let line = |test, score| format!("{:<10} {test:<40} {score}\n", "b");
        let kept = RECORD.strip_suffix("b two fail no graphics yet\n").unwrap();
        assert_eq!(updated, format!("{kept}{}{}", line("two", "pass"), line("three", "fail")));

        let now = measured(&[("one", Count(1000)), ("two", Count(995)), ("three", Count(1000))]);
        let updated = update(RECORD, "a", &now).unwrap();
        assert!(updated.contains("995    rounding\n"), "{updated}");
        assert!(updated.ends_with("b one pass\nb two fail no graphics yet\n"), "{updated}");
        assert_eq!(check(&updated, "a", &now), Ok(()));
    }

    #[test]
    fn an_update_refuses_anything_worse() {
        let error = update(RECORD, "b", &measured(&[("one", Fail), ("two", Fail)])).unwrap_err();
        assert_eq!(error, "b one: fail was pass; lower the record by hand if that is right");
        let error = update(RECORD, "b", &measured(&[("one", Pass)])).unwrap_err();
        assert_eq!(error, "b two: did not run was fail; lower the record by hand if that is right");
    }
}
