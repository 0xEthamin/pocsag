//! Exporter of the report data and figures.
//!
//! Usage: `cargo run -p export -- REPORT_DIR`. Tables go to
//! `REPORT_DIR/data/tool` and figures to `REPORT_DIR/figures`. The oracle owns
//! the files directly under `REPORT_DIR/data`. The exporter refuses to write
//! inside this repository.

mod content;

use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fmt, fs, io};

use ::figures::FigureError;

/// Reason to stop the export.
#[derive(Debug)]
enum ExportError
{
    /// The command line does not hold exactly one directory.
    Usage,
    /// The report directory does not exist.
    NotADirectory(PathBuf),
    /// The report directory is inside this repository.
    InsideRepository(PathBuf),
    /// A figure or a table cannot be computed.
    Figure(FigureError),
    /// An output directory or file is a symbolic link.
    Link(PathBuf),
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
            Self::InsideRepository(path) =>
            {
                write!(f, "refused: {} is inside the repository", path.display())
            }
            Self::Link(path) => write!(f, "refused: {} is a link", path.display()),
            Self::Figure(error) => write!(f, "{error}"),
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

impl From<FigureError> for ExportError
{
    fn from(error: FigureError) -> Self
    {
        Self::Figure(error)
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
    let report = report.canonicalize()?;
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // A copied binary can run where the sources do not exist.
    if repository.canonicalize().is_ok_and(|repository| report.starts_with(repository))
    {
        return Err(ExportError::InsideRepository(report));
    }
    let layout = Layout { tables: report.join("data/tool"), figures: report.join("figures") };
    fs::create_dir_all(&layout.tables)?;
    fs::create_dir_all(&layout.figures)?;
    // A link could lead to the files of the oracle or into the repository.
    for directory in [&layout.tables, &layout.figures]
    {
        if directory.canonicalize()? != *directory
        {
            return Err(ExportError::Link(directory.clone()));
        }
    }
    Ok(layout)
}

/// Writes a file and records its path. Refuses to follow a link.
fn save(path: PathBuf, content: &[u8], written: &mut Vec<PathBuf>) -> Result<(), ExportError>
{
    if path.is_symlink()
    {
        return Err(ExportError::Link(path));
    }
    fs::write(&path, content)?;
    written.push(path);
    Ok(())
}

/// Computes and writes each file. Returns their paths.
fn export(report: &Path) -> Result<Vec<PathBuf>, ExportError>
{
    let tables = content::tables()?;
    let figures = content::figures()?;
    let layout = prepare(report)?;
    let mut written = Vec::with_capacity(tables.len() + figures.len() + 1);
    let texts = tables.iter().map(|file| (&layout.tables, file));
    for (directory, (name, text)) in texts.chain(figures.iter().map(|file| (&layout.figures, file)))
    {
        save(directory.join(name), text.as_bytes(), &mut written)?;
    }
    let background = layout.figures.join(::figures::METZ.href);
    save(background, content::BACKGROUND, &mut written)?;
    Ok(written)
}

fn main() -> ExitCode
{
    match report_dir(env::args_os().skip(1)).and_then(|dir| export(&dir))
    {
        Ok(written) =>
        {
            for path in written
            {
                println!("{}", path.display());
            }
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

    #[test]
    fn refuses_a_directory_inside_the_repository()
    {
        let error = prepare(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap_err();
        assert!(matches!(error, ExportError::InsideRepository(_)), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_linked_output()
    {
        let report = env::temp_dir().join(format!("pocsag-link-{}", std::process::id()));
        fs::create_dir_all(report.join("data")).unwrap();
        std::os::unix::fs::symlink(".", report.join("data/tool")).unwrap();
        let directory = prepare(&report);
        let file = save(report.join("data/tool"), b"", &mut Vec::new());
        fs::remove_dir_all(&report).unwrap();
        assert!(matches!(directory, Err(ExportError::Link(_))));
        assert!(matches!(file, Err(ExportError::Link(_))));
    }
}
