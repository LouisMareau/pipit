// The file side of the recorded PlayStation results, shared by the tests of
// `crates/mips` and `crates/ps1`. The rules are in `pipit_common::expectations`.

use pipit_common::expectations::{check, update, Score};
use std::path::{Path, PathBuf};

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("tests")
}

pub fn switched_on(variable: &str) -> bool {
    std::env::var(variable).is_ok_and(|value| !value.is_empty() && value != "0")
}

/// The path of a downloaded or built test file or folder, `None` if it is not
/// there. With `PIPIT_REQUIRE_PS1_TESTS=1`, as in CI, that fails instead.
pub fn test_file(path: &str, script: &str) -> Option<PathBuf> {
    let file = tests().join("roms").join("ps1").join(path);
    if file.exists() {
        return Some(file);
    }
    let missing = format!("{} not found; scripts/{script} gets it", file.display());
    assert!(!switched_on("PIPIT_REQUIRE_PS1_TESTS"), "{missing}");
    eprintln!("skipping: {missing}");
    None
}

/// Compares a suite with `ps1.txt`. With `PIPIT_RECORD=1`, better results and new
/// tests are written into it first. Only one test may record at a time.
pub fn compare(suite: &str, measured: &[(String, Score)]) {
    let path = tests().join("expectations").join("ps1.txt");
    let mut record = std::fs::read_to_string(&path).unwrap();
    if switched_on("PIPIT_RECORD") {
        record = update(&record, suite, measured).unwrap_or_else(|e| panic!("not recorded:\n{e}"));
        std::fs::write(&path, &record).unwrap();
    }
    if let Err(problems) = check(&record, suite, measured) {
        panic!(
            "not as recorded in tests/expectations/ps1.txt:\n{problems}\n\
             (PIPIT_RECORD=1 records what is better or new)"
        );
    }
}
