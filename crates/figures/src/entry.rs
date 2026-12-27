//! Study to present, with its texts.

use physics::{Contour, Limit, Model, PhysicsError, Study};

/// Validated study with the texts that present it.
#[derive(Clone, Debug)]
pub struct Entry
{
    /// Name in tables and legends.
    pub(crate) name: String,
    /// Origin of the receiver figures.
    pub(crate) receiver: String,
    /// Origin of the emission mask.
    pub(crate) mask: String,
    /// Inputs.
    pub(crate) study: Study,
    /// Results.
    pub(crate) model: Model,
}

impl Entry
{
    /// Validates `study`. `receiver` and `mask` tell where the receiver
    /// figures and the emission mask come from.
    ///
    /// # Errors
    ///
    /// Same as [`Model::new`].
    pub fn new
    (
        name: &str,
        receiver: &str,
        mask: &str,
        study: Study,
    ) -> Result<Self, PhysicsError>
    {
        let model = Model::new(&study)?;
        let [name, receiver, mask] = [name, receiver, mask].map(str::to_owned);
        Ok(Self { name, receiver, mask, study, model })
    }

    /// Returns the name of the study.
    #[must_use]
    pub fn name(&self) -> &str
    {
        &self.name
    }

    /// Returns the inputs.
    #[must_use]
    pub fn study(&self) -> &Study
    {
        &self.study
    }

    /// Returns the results.
    #[must_use]
    pub fn model(&self) -> &Model
    {
        &self.model
    }
}

/// Returns the distance of a contour in metres, or `None` without crossing.
pub(crate) fn distance(limit: Limit) -> Option<f64>
{
    match limit.contour
    {
        Contour::At(distance) => Some(distance.value()),
        Contour::NoExclusion | Contour::BeyondRange => None,
    }
}

/// Returns a contour as text, rounded to the metre.
#[must_use]
pub fn reach(limit: Limit) -> String
{
    match limit.contour
    {
        Contour::At(distance) => format!("{:.0} m", distance.value()),
        Contour::NoExclusion => "no exclusion".to_owned(),
        Contour::BeyondRange => "beyond the search range".to_owned(),
    }
}
