//! Scenarios: the studies of the report, and scenario files in TOML.

#![deny(clippy::pedantic, clippy::as_conversions, clippy::indexing_slicing)]

pub mod cases;

use std::error::Error;
use std::fmt;

use serde::Deserialize;

/// A configuration of the study.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Scenario
{
    /// Name shown to the user.
    pub title: String,
}

/// Reason to reject a scenario file.
#[derive(Clone, Debug, PartialEq)]
pub enum ScenarioError
{
    /// The text is not TOML, or a field is missing, unknown or of the wrong type.
    Syntax(String),
    /// The title is empty.
    EmptyTitle,
}

impl fmt::Display for ScenarioError
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        match self
        {
            Self::Syntax(detail) => write!(f, "invalid scenario file: {detail}"),
            Self::EmptyTitle => write!(f, "the scenario has no title"),
        }
    }
}

impl Error for ScenarioError {}

/// Parses and validates the text of a scenario file.
///
/// # Errors
///
/// Returns a [`ScenarioError`] that names the first defect.
pub fn parse(text: &str) -> Result<Scenario, ScenarioError>
{
    let scenario: Scenario =
        toml::from_str(text).map_err(|error| ScenarioError::Syntax(error.to_string()))?;
    if scenario.title.trim().is_empty()
    {
        return Err(ScenarioError::EmptyTitle);
    }
    Ok(scenario)
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn reads_a_scenario()
    {
        assert_eq!(parse("title = \"Reference\""), Ok(Scenario { title: "Reference".to_owned() }));
    }

    #[test]
    fn rejects_an_unknown_field()
    {
        let error = parse("title = \"Reference\"\npower = 1").unwrap_err();
        assert!(error.to_string().starts_with("invalid scenario file: "));
        assert!(error.to_string().contains("power"));
    }

    #[test]
    fn rejects_an_empty_title()
    {
        let error = parse("title = \" \"").unwrap_err();
        assert_eq!(error, ScenarioError::EmptyTitle);
        assert_eq!(error.to_string(), "the scenario has no title");
    }
}
