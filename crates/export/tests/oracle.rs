//! Comparison of the exported tables with those of the Python oracle.
//!
//! The test runs both programs and reads their files, so it covers the text
//! that the report quotes. It needs `python3`.

// `clippy.toml` accepts these in test functions, not in their helpers.
#![allow(clippy::unwrap_used, clippy::panic, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, process};

/// Directory deleted on drop.
struct Scratch(PathBuf);

impl Drop for Scratch
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs a program and checks its status.
fn run(command: &mut Command)
{
    let output = command.output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

/// Splits a CSV line. A field between quotes can hold commas.
fn fields(line: &str) -> Vec<String>
{
    let mut fields = vec![String::new()];
    let mut quoted = false;
    for character in line.chars()
    {
        match character
        {
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(String::new()),
            other => fields.last_mut().unwrap().push(other),
        }
    }
    fields
}

/// Reads the rows of a table, header first.
fn rows(path: &Path) -> Vec<Vec<String>>
{
    fs::read_to_string(path).unwrap().lines().map(fields).collect()
}

/// Asserts that two cells hold the same text or close numbers.
fn close(tool: &str, oracle: &str, tolerance: impl Fn(f64) -> f64, place: &str)
{
    match (tool.parse::<f64>(), oracle.parse::<f64>())
    {
        (Ok(tool), Ok(oracle)) => assert!(
            // The last term covers the decimal conversion of a whole step.
            (tool - oracle).abs() <= tolerance(oracle) + 1e-9,
            "{place}: tool {tool}, oracle {oracle}",
        ),
        _ => assert_eq!(tool, oracle, "{place}"),
    }
}

#[test]
fn the_exported_tables_match_the_oracle()
{
    let scratch = Scratch(env::temp_dir().join(format!("pocsag-export-{}", process::id())));
    let (report, expected) = (scratch.0.join("report"), scratch.0.join("oracle"));
    fs::create_dir_all(&report).unwrap();
    fs::create_dir_all(&expected).unwrap();
    run(Command::new(env!("CARGO_BIN_EXE_export")).arg(&report));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/oracle/case_study.py");
    run(Command::new("python3").arg("-I").arg(script).arg(&expected));

    // The tables of the oracle hold rounded values. The areas come from two
    // integration grids: the tolerance adds 0.1 % to the rounding.
    let rounding = |step: f64| move |_: f64| step;
    let compare = |name: &str, lines: usize, columns: usize, tolerance: &dyn Fn(f64) -> f64|
    {
        let tool = rows(&report.join("data/tool").join(name));
        let oracle = rows(&expected.join(name));
        assert_eq!((oracle.len(), oracle[0].len()), (lines, columns), "{name}");
        assert_eq!(tool.len(), oracle.len(), "{name}: rows");
        for (tool, oracle) in tool.iter().zip(&oracle)
        {
            // `map.csv` alone has one more column in the tool, the last one.
            let extra = usize::from(name == "map.csv");
            assert_eq!(tool.len(), oracle.len() + extra, "{name}: columns");
            for ((tool, oracle_cell), column) in tool.iter().zip(oracle).zip(1..)
            {
                let place = format!("{name}, {}, column {column}", oracle[0]);
                close(tool, oracle_cell, tolerance, &place);
            }
        }
    };
    compare("scenarios.csv", 7, 30, &rounding(0.01));
    compare("sensitivity.csv", 11, 30, &rounding(0.01));
    compare("mitigations.csv", 10, 30, &rounding(0.01));
    compare("s1_curves.csv", 162, 6, &rounding(0.01));
    compare("map.csv", 13, 7, &|area| 0.05 + 0.001 * area);

    // The oracle asserts that unwanted emissions exceed the selectivity part.
    let areas = rows(&report.join("data/tool/map.csv"));
    assert!(areas[1..].iter().all(|row| row[7] == "0.0"));

    // The oracle adds four rows of context, which the model does not compute.
    let tool = rows(&report.join("data/tool/reference.csv"));
    let oracle = rows(&expected.join("reference.csv"));
    let context =
    [
        "block edge offsets from POCSAG, low",
        "block edge offsets from POCSAG, high",
        "DAB+ ERP",
        "thermal noise in 25 kHz, NF 0",
    ];
    let expected: Vec<_> =
        oracle.iter().filter(|row| !context.contains(&row[0].as_str())).collect();
    assert_eq!((tool.len(), oracle.len()), (expected.len(), expected.len() + context.len()));
    for (tool, oracle) in tool.iter().zip(expected)
    {
        for (tool, cell) in tool.iter().zip(oracle)
        {
            close(tool, cell, rounding(1e-4), &format!("reference.csv, {}", oracle[0]));
        }
    }
}
