//! Scenarios: the studies of the report, and scenario files in TOML.
//!
//! A scenario file holds a title and one to three studies, in the units of the
//! interface. [`parse`] accepts a file only if each study can be computed.

#![deny(clippy::pedantic, clippy::as_conversions, clippy::indexing_slicing)]

pub mod cases;
pub mod input;
pub mod presets;

use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::input::{InputError, StudyInput};

/// Largest number of studies of a scenario.
pub const MAX_STUDIES: usize = 3;

/// Largest size of a scenario file, in bytes.
pub const MAX_BYTES: usize = 64 * 1024;

/// Longest title of a scenario, in characters.
const MAX_TITLE: usize = 80;

/// Studies to compare.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario
{
    /// Name shown to the user.
    pub title: String,
    /// Studies, in the order of the comparison.
    pub study: Vec<StudyInput>,
}

/// Reason to reject a scenario.
#[derive(Clone, Debug, PartialEq)]
pub enum ScenarioError
{
    /// The file exceeds [`MAX_BYTES`].
    TooLarge(usize),
    /// The text is not TOML, or a field is missing, unknown or of the wrong type.
    Syntax(String),
    /// The title is not acceptable.
    Title(InputError),
    /// The scenario has no study, or more than [`MAX_STUDIES`].
    StudyCount(usize),
    /// Two studies have the same name.
    DuplicateName(String),
    /// A study cannot be computed.
    Study
    {
        /// Position in the file, from 1.
        position: usize,
        /// Field and defect.
        error: InputError,
    },
}

impl fmt::Display for ScenarioError
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        match self
        {
            Self::TooLarge(size) => write!(f, "{size} bytes, the limit is {MAX_BYTES}"),
            Self::Syntax(detail) => write!(f, "invalid scenario file: {detail}"),
            Self::Title(error) => write!(f, "{error}"),
            Self::StudyCount(count) =>
            {
                write!(f, "a scenario holds 1 to {MAX_STUDIES} studies, not {count}")
            }
            Self::DuplicateName(name) => write!(f, "two studies have the name {name}"),
            Self::Study { position, error } => write!(f, "study {position}, {error}"),
        }
    }
}

impl Error for ScenarioError {}

impl From<toml::ser::Error> for ScenarioError
{
    fn from(error: toml::ser::Error) -> Self
    {
        Self::Syntax(error.to_string())
    }
}

impl Scenario
{
    /// Validates the title, the number of studies, their names and each study.
    ///
    /// # Errors
    ///
    /// Returns the first defect.
    pub fn check(&self) -> Result<(), ScenarioError>
    {
        input::text("title", &self.title, MAX_TITLE).map_err(ScenarioError::Title)?;
        if !(1..=MAX_STUDIES).contains(&self.study.len())
        {
            return Err(ScenarioError::StudyCount(self.study.len()));
        }
        for (index, study) in self.study.iter().enumerate()
        {
            study
                .check()
                .map_err(|error| ScenarioError::Study { position: index + 1, error })?;
            if self.study.iter().skip(index + 1).any(|other| other.name == study.name)
            {
                return Err(ScenarioError::DuplicateName(study.name.clone()));
            }
        }
        Ok(())
    }
}

/// Parses and validates the text of a scenario file.
///
/// # Errors
///
/// Returns a [`ScenarioError`] that names the first defect.
pub fn parse(text: &str) -> Result<Scenario, ScenarioError>
{
    if text.len() > MAX_BYTES
    {
        return Err(ScenarioError::TooLarge(text.len()));
    }
    let scenario: Scenario =
        toml::from_str(text).map_err(|error| ScenarioError::Syntax(error.to_string()))?;
    scenario.check()?;
    Ok(scenario)
}

/// Validates a scenario and returns the text of its file.
///
/// # Errors
///
/// Rejects a scenario that [`parse`] would reject.
pub fn write(scenario: &Scenario) -> Result<String, ScenarioError>
{
    scenario.check()?;
    Ok(toml::to_string(scenario)?)
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::input::Defect;

    #[test]
    fn keeps_the_reason_of_a_failed_writing()
    {
        let error: toml::ser::Error = serde::ser::Error::custom("unsupported");
        assert_eq!(ScenarioError::from(error), ScenarioError::Syntax("unsupported".to_owned()));
    }

    fn reference() -> Scenario
    {
        presets::reference().unwrap()
    }

    #[test]
    fn rejects_an_unknown_field()
    {
        let text = write(&reference()).unwrap();
        let error = parse(&text.replace("gain_dbi", "gain_dbd")).unwrap_err().to_string();
        assert!(error.starts_with("invalid scenario file: ") && error.contains("gain_dbd"));
        assert!(matches!(parse("title = \"a\""), Err(ScenarioError::Syntax(_))));
    }

    #[test]
    fn integers_and_non_finite_values_are_read_as_numbers()
    {
        let text = write(&reference()).unwrap();
        assert!(text.contains("conducted_w = 1000.0"), "{text}");
        assert_eq!(parse(&text.replace("= 1000.0", "= 1000")), Ok(reference()));
        for value in ["nan", "inf", "1e999"]
        {
            let changed = format!("conducted_w = {value}");
            let error = parse(&text.replace("conducted_w = 1000.0", &changed));
            assert!(error.is_err(), "{value}");
        }
    }

    #[test]
    fn rejects_an_oversized_file()
    {
        let text = write(&reference()).unwrap();
        let padded = |size: usize| format!("{text}{}", " ".repeat(size - text.len()));
        assert_eq!(parse(&padded(65_536)), Ok(reference()));
        let error = parse(&padded(65_537)).unwrap_err();
        assert_eq!(error.to_string(), "65537 bytes, the limit is 65536");
    }

    #[test]
    fn rejects_titles_counts_and_duplicates()
    {
        let mut scenario = reference();
        scenario.title.clear();
        let error = write(&scenario).unwrap_err();
        assert_eq!(
            error.to_string(),
            "title: expected 1 to 80 characters, without control character",
        );
        let with = |count: usize|
        {
            let mut scenario = reference();
            scenario.study = (0..count)
                .map(|index| StudyInput { name: index.to_string(), ..scenario.study[0].clone() })
                .collect();
            scenario.check()
        };
        assert_eq!(with(3), Ok(()));
        assert_eq!(with(0).unwrap_err().to_string(), "a scenario holds 1 to 3 studies, not 0");
        assert_eq!(with(4), Err(ScenarioError::StudyCount(4)));
        let mut twice = reference();
        twice.study.push(twice.study[0].clone());
        let error = twice.check().unwrap_err();
        assert_eq!(error.to_string(), "two studies have the name S1 reference");
    }

    #[test]
    fn a_defect_names_its_study()
    {
        let mut scenario = presets::power().unwrap();
        scenario.study[1].dab.pattern_db.clear();
        let error = scenario.check().unwrap_err();
        let defect = Defect::Count { found: 0, min: 36, max: 36 };
        let field = InputError { field: "dab.pattern_db", defect };
        assert_eq!(error, ScenarioError::Study { position: 2, error: field });
        assert!(error.to_string().starts_with("study 2, dab.pattern_db: 0 entries"));
    }
}
