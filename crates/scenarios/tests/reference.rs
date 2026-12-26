//! Comparison with the independent Python oracle.
//!
//! Each run executes `tools/oracle/case_study.py`, so the reference values
//! cannot drift from the script. The tests need `python3`.

// `clippy.toml` accepts `unwrap` in test functions, not in their helpers.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, process};

/// Directory of oracle tables, deleted on drop.
struct Oracle(PathBuf);

impl Oracle
{
    /// Runs the oracle, which refuses to write inside the repository.
    fn run(test: &str) -> Self
    {
        let out = env::temp_dir().join(format!("pocsag-oracle-{}-{test}", process::id()));
        fs::create_dir(&out).unwrap();
        let oracle = Self(out);
        let script =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/oracle/case_study.py");
        let run = Command::new("python3").arg("-I").arg(script).arg(&oracle.0).output().unwrap();
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
        oracle
    }

    /// Returns the values of the first column of a table.
    fn first_column(&self, table: &str) -> Vec<String>
    {
        let text = fs::read_to_string(self.0.join(table)).unwrap();
        text.lines().skip(1).map(|row| row.split(',').next().unwrap().to_owned()).collect()
    }
}

impl Drop for Oracle
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_oracle_covers_the_three_scenarios()
{
    let cases = Oracle::run("scenarios").first_column("scenarios.csv");
    let expected =
    [
        "S1 reference",
        "S2 250 W",
        "S2 1 kW",
        "S2 4 kW",
        "S3 EN 300 224-1",
        "S3 EN 300 113 blocking",
    ];
    assert_eq!(cases, expected);
}
