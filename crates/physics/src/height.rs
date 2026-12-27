//! Elevation of an antenna. The path loss has no height term, so these values
//! describe a link and change no result.

use crate::error::{PhysicsError, check};
use crate::propagation::LogDistance;
use crate::units::{Db, Metres};

/// Largest height of an antenna, in metres.
const MAX_HEIGHT: f64 = 1000.0;

/// Height of an antenna above flat ground, in metres.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Height(f64);

impl Height
{
    /// Builds a height from its value in metres.
    ///
    /// # Errors
    ///
    /// Rejects NaN and values outside 0 to 1000 m.
    pub fn new(value: f64) -> Result<Self, PhysicsError>
    {
        check("antenna height (m)", value, 0.0, MAX_HEIGHT).map(Self)
    }

    /// Returns the value in metres.
    #[must_use]
    pub fn value(self) -> f64
    {
        self.0
    }
}

/// Straight line between two antennas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight
{
    /// Angle of the transmitter above the horizon of the receiver, in degrees.
    /// The receiver lies at the same angle below the horizon of the transmitter.
    pub elevation: f64,
    /// Length of the line, in metres.
    pub length: f64,
    /// Loss that the length would add to the ground distance in the path loss
    /// model. [`crate::Model`] does not apply it.
    pub unapplied_loss: Db,
}

impl Sight
{
    /// Describes the line between two antennas `ground` apart.
    #[must_use]
    pub fn new
    (
        transmitter: Height,
        receiver: Height,
        ground: Metres,
        propagation: LogDistance,
    ) -> Self
    {
        let rise = transmitter.0 - receiver.0;
        let length = ground.value().hypot(rise);
        Self
        {
            elevation: rise.atan2(ground.value()).to_degrees(),
            length,
            unapplied_loss: propagation.loss(Metres::at_least_min(length))
                - propagation.loss(ground),
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::defaults;

    fn sight(transmitter: f64, receiver: f64, ground: f64) -> Sight
    {
        let [transmitter, receiver] = [transmitter, receiver].map(|h| Height::new(h).unwrap());
        let propagation = defaults::reference().unwrap().propagation;
        Sight::new(transmitter, receiver, Metres::new(ground).unwrap(), propagation)
    }

    fn close(got: f64, want: f64)
    {
        assert!((got - want).abs() < 1e-9, "got {got}, want {want}");
    }

    #[test]
    fn an_antenna_as_high_as_far_stands_at_45_degrees()
    {
        let sight = sight(101.5, 1.5, 100.0);
        close(sight.elevation, 45.0);
        close(sight.length, 100.0 * 2.0_f64.sqrt());
        close(sight.unapplied_loss.value(), 20.0 * 2.0_f64.log10());
    }

    #[test]
    fn equal_heights_add_nothing()
    {
        let sight = sight(30.0, 30.0, 1.0);
        close(sight.elevation, 0.0);
        close(sight.length, 1.0);
        close(sight.unapplied_loss.value(), 0.0);
    }

    #[test]
    fn a_lower_transmitter_has_a_negative_elevation()
    {
        close(sight(0.0, 300.0, 400.0).elevation, -(0.75_f64.atan().to_degrees()));
        close(sight(0.0, 300.0, 400.0).length, 500.0);
    }

    #[test]
    fn the_elevation_falls_with_distance()
    {
        let near_to_far: Vec<_> =
            (1..200_i32).map(|step| sight(200.0, 1.5, 50.0 * f64::from(step))).collect();
        for (near, far) in near_to_far.iter().zip(near_to_far.iter().skip(1))
        {
            assert!(near.elevation > far.elevation && near.unapplied_loss > far.unapplied_loss);
        }
    }

    #[test]
    fn heights_have_bounds()
    {
        assert_eq!(Height::new(0.0).map(Height::value), Ok(0.0));
        assert_eq!(Height::new(1000.0).map(Height::value), Ok(1000.0));
        for value in [-0.1, 1000.1, f64::NAN, f64::INFINITY]
        {
            assert!(Height::new(value).is_err());
        }
    }
}
