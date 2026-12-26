//! Exporter of the report data and figures.
//!
//! Usage: `cargo run -p export -- REPORT_DIR`. Tables go to
//! `REPORT_DIR/data/tool` and figures to `REPORT_DIR/figures`. The oracle owns
//! the files directly under `REPORT_DIR/data`.

use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fmt, fs, io};

/// Reason to stop the export.
#[derive(Debug)]
enum ExportError
{
    /// The command line does not hold exactly one directory.
    Usage,
    /// The report directory does not exist.
    NotADirectory(PathBuf),
    /// The system refused an operation.
    Io(io::Error),
}

impl fmt::Display for ExportError
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        match self
        {
            Self::Usage => write!(f, "usage: export REPORT_DIR"),
            Self::NotADirectory(path) => write!(f, "not a directory: {}", path.display()),
            Self::Io(error) => write!(f, "{error}"),
        }
    }
}

impl Error for ExportError {}

impl From<io::Error> for ExportError
{
    fn from(error: io::Error) -> Self
    {
        Self::Io(error)
    }
}

/// Output directories of the exporter.
#[derive(Debug, PartialEq)]
struct Layout
{
    /// CSV tables.
    tables: PathBuf,
    /// SVG figures.
    figures: PathBuf,
}

/// Returns the report directory named on the command line.
fn report_dir(mut args: impl Iterator<Item = OsString>) -> Result<PathBuf, ExportError>
{
    match (args.next(), args.next())
    {
        (Some(dir), None) => Ok(PathBuf::from(dir)),
        _ => Err(ExportError::Usage),
    }
}

/// Creates the output directories under an existing report directory.
fn prepare(report: &Path) -> Result<Layout, ExportError>
{
    if !report.is_dir()
    {
        return Err(ExportError::NotADirectory(report.to_owned()));
    }
    let layout = Layout { tables: report.join("data/tool"), figures: report.join("figures") };
    fs::create_dir_all(&layout.tables)?;
    fs::create_dir_all(&layout.figures)?;
    Ok(layout)
}

fn main() -> ExitCode
{
    match report_dir(env::args_os().skip(1)).and_then(|dir| prepare(&dir))
    {
        Ok(layout) =>
        {
            println!("tables: {}", layout.tables.display());
            println!("figures: {}", layout.figures.display());
            println!("0 files written: no scenario is defined");
            ExitCode::SUCCESS
        }
        Err(error) =>
        {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn takes_exactly_one_directory()
    {
        let parse = |args: &[&str]| report_dir(args.iter().map(OsString::from));
        assert_eq!(parse(&["report"]).unwrap(), PathBuf::from("report"));
        assert!(matches!(parse(&[]), Err(ExportError::Usage)));
        assert!(matches!(parse(&["a", "b"]), Err(ExportError::Usage)));
    }

    #[test]
    fn refuses_a_missing_directory()
    {
        let error = prepare(Path::new("/nonexistent/report")).unwrap_err();
        assert_eq!(error.to_string(), "not a directory: /nonexistent/report");
    }
}
