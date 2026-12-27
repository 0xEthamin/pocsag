//! Path loss.

use std::f64::consts::PI;

use crate::error::{PhysicsError, check};
use crate::units::{Db, Hertz, Metres};

/// Speed of light in vacuum, in m/s (exact by definition of the metre).
const SPEED_OF_LIGHT: f64 = 299_792_458.0;

/// Path loss exponent of free space.
const FREE_SPACE: f64 = 2.0;

/// Log-distance model: free space up to a reference distance, then a constant
/// slope of `10 * exponent` dB per decade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogDistance
{
    frequency: Hertz,
    reference: Metres,
    exponent: f64,
}

impl LogDistance
{
    /// Builds the model from the carrier frequency, the reference distance d0
    /// and the path loss exponent gamma.
    ///
    /// # Errors
    ///
    /// Rejects an exponent outside 1 to 10.
    pub fn new(frequency: Hertz, reference: Metres, exponent: f64) -> Result<Self, PhysicsError>
    {
        let exponent = check("path loss exponent", exponent, 1.0, 10.0)?;
        Ok(Self { frequency, reference, exponent })
    }

    /// Returns the model with the exponent of free space.
    #[must_use]
    pub fn free_space(self) -> Self
    {
        Self { exponent: FREE_SPACE, ..self }
    }

    /// Returns the frequency of the path loss.
    pub(crate) fn frequency(self) -> Hertz
    {
        self.frequency
    }

    /// Returns the reference distance d0.
    #[must_use]
    pub fn reference(self) -> Metres
    {
        self.reference
    }

    /// Returns the path loss exponent gamma.
    #[must_use]
    pub fn exponent(self) -> f64
    {
        self.exponent
    }

    /// Returns the wavelength in metres.
    #[must_use]
    pub fn wavelength(self) -> f64
    {
        SPEED_OF_LIGHT / self.frequency.value()
    }

    /// Returns the path loss. Below d0, the value extends the slope. It can
    /// be negative close to the antenna.
    #[must_use]
    pub fn loss(self, distance: Metres) -> Db
    {
        let reference = self.reference.value();
        let at_reference = 20.0 * (4.0 * PI * reference / self.wavelength()).log10();
        let slope = 10.0 * self.exponent * (distance.value() / reference).log10();
        Db::from_db(at_reference + slope)
    }

    /// Tells whether the model is valid at this distance: d0 or more.
    #[must_use]
    pub fn covers(self, distance: Metres) -> bool
    {
        distance >= self.reference
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Builds the model of the case study with another exponent.
    fn model(exponent: f64) -> LogDistance
    {
        let frequency = Hertz::new(173.925e6).unwrap();
        LogDistance::new(frequency, Metres::new(100.0).unwrap(), exponent).unwrap()
    }

    /// Returns the loss at `distance` metres.
    fn loss(model: LogDistance, distance: f64) -> f64
    {
        model.loss(Metres::new(distance).unwrap()).value()
    }

    #[test]
    fn the_loss_matches_the_case_study()
    {
        assert!((model(4.0).wavelength() - 1.7237).abs() < 1e-4);
        assert!((loss(model(4.0), 100.0) - 57.2550).abs() < 1e-4);
        assert!((loss(model(4.0), 1000.0) - 97.2550).abs() < 1e-4);
        assert!((loss(model(4.0).free_space(), 1000.0) - 77.2550).abs() < 1e-4);
    }

    #[test]
    fn the_loss_grows_with_distance_and_exponent()
    {
        for exponent in [2.0, 3.7, 4.0, 6.5]
        {
            let steps: Vec<f64> = (0..400).map(|i| 1.02_f64.powi(i)).collect();
            for (near, far) in steps.iter().zip(steps.iter().skip(1))
            {
                assert!(loss(model(exponent), *near) < loss(model(exponent), *far));
            }
        }
        assert!(loss(model(3.7), 500.0) < loss(model(4.0), 500.0));
    }

    #[test]
    fn the_domain_starts_at_the_reference_distance()
    {
        assert!(model(4.0).covers(Metres::new(100.0).unwrap()));
        assert!(!model(4.0).covers(Metres::new(99.9).unwrap()));
    }

    #[test]
    fn returns_its_parameters()
    {
        assert_eq!(model(3.7).reference(), Metres::new(100.0).unwrap());
        assert!((model(3.7).exponent() - 3.7).abs() < 1e-12);
    }

    #[test]
    fn rejects_an_exponent_outside_the_accepted_range()
    {
        let reference = Metres::new(100.0).unwrap();
        for exponent in [0.9, 10.1, f64::NAN]
        {
            assert!(LogDistance::new(Hertz::new(1e8).unwrap(), reference, exponent).is_err());
        }
    }
}
