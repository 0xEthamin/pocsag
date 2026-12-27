//! Reasons not to draw a figure.

use std::error::Error;
use std::fmt;

use physics::PhysicsError;

/// Reason not to draw a figure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FigureError
{
    /// A value is outside the ranges of the model.
    Physics(PhysicsError),
    /// A transmitter lies outside the background image.
    SiteOutsideImage(&'static str),
    /// The two sites are too close for a curve that starts and ends at d0.
    SitesTooClose,
    /// A comparison has no study, or more studies than colours.
    StudyCount(usize),
    /// The study does not have the inputs of the course case study.
    NotTheCaseStudy,
    /// The studies differ by an input that the figure states once for all.
    MixedStudies(&'static str),
}

impl fmt::Display for FigureError
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        match self
        {
            Self::Physics(error) => write!(f, "{error}"),
            Self::SiteOutsideImage(site) => write!(f, "the {site} lies outside the map image"),
            Self::SitesTooClose =>
            {
                write!(f, "the two sites are closer than three times the distance d0")
            }
            Self::StudyCount(count) => write!(f, "a comparison cannot show {count} studies"),
            Self::NotTheCaseStudy => write!(f, "the study is not the course case study"),
            Self::MixedStudies(input) =>
            {
                write!(f, "the compared studies have different values of: {input}")
            }
        }
    }
}

impl Error for FigureError {}

impl From<PhysicsError> for FigureError
{
    fn from(error: PhysicsError) -> Self
    {
        Self::Physics(error)
    }
}
