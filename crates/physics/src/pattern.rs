//! Receiver positions and horizontal antenna pattern.

use crate::error::{PhysicsError, check};
use crate::units::{Db, Metres};

/// Azimuth step of the pattern table, in degrees.
const STEP: f64 = 10.0;

/// Largest coordinate of a position, in metres. Two positions stay closer than
/// [`Metres::MAX`].
const MAX_COORDINATE: f64 = 3e5;

/// Position on a flat map, in metres from the DAB+ transmitter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position
{
    east: f64,
    north: f64,
}

impl Position
{
    /// Builds a position from its coordinates in metres.
    ///
    /// # Errors
    ///
    /// Rejects NaN and coordinates beyond 300 km.
    pub fn new(east: f64, north: f64) -> Result<Self, PhysicsError>
    {
        let coordinate = |value| check("coordinate (m)", value, -MAX_COORDINATE, MAX_COORDINATE);
        Ok(Self { east: coordinate(east)?, north: coordinate(north)? })
    }

    /// Returns the distance to the east of the DAB+ transmitter, in metres.
    #[must_use]
    pub fn east(self) -> f64
    {
        self.east
    }

    /// Returns the distance to the north of the DAB+ transmitter, in metres.
    #[must_use]
    pub fn north(self) -> f64
    {
        self.north
    }

    /// Returns the distance to the DAB+ transmitter, [`Metres::MIN`] or more.
    #[must_use]
    pub fn range(self) -> Metres
    {
        Metres::at_least_min(self.east.hypot(self.north))
    }

    /// Returns the distance to another position, [`Metres::MIN`] or more.
    #[must_use]
    pub fn distance(self, other: Self) -> Metres
    {
        Metres::at_least_min((self.east - other.east).hypot(self.north - other.north))
    }

    /// Returns the azimuth from the DAB+ transmitter, in degrees clockwise
    /// from north, between -180 and 180.
    #[must_use]
    pub fn azimuth(self) -> f64
    {
        self.east.atan2(self.north).to_degrees()
    }
}

/// Horizontal pattern: one attenuation every 10 degrees, clockwise from north.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HorizontalPattern([Db; 36]);

impl HorizontalPattern
{
    /// Builds a pattern from the attenuations at 0, 10 ... 350 degrees.
    ///
    /// # Errors
    ///
    /// Rejects a negative attenuation.
    pub fn new(attenuations: [Db; 36]) -> Result<Self, PhysicsError>
    {
        for attenuation in attenuations
        {
            attenuation.attenuation("pattern attenuation (dB)")?;
        }
        Ok(Self(attenuations))
    }

    /// Returns the attenuation towards a position, interpolated linearly in dB
    /// between the two nearest azimuths of the table.
    #[must_use]
    pub fn towards(&self, position: Position) -> Db
    {
        let azimuth = position.azimuth();
        // Each entry weighs 1 at its azimuth and 0 one step away.
        let weighted = (0_u16..).zip(self.0).map(|(index, attenuation)|
        {
            let gap = (azimuth - STEP * f64::from(index)).rem_euclid(360.0);
            let gap = gap.min(360.0 - gap);
            attenuation.value() * (1.0 - gap / STEP).max(0.0)
        });
        Db::from_db(weighted.sum())
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::defaults;

    /// Returns the position 1 km away at an azimuth in degrees.
    fn at(azimuth: f64) -> Position
    {
        let (east, north) = azimuth.to_radians().sin_cos();
        Position::new(1000.0 * east, 1000.0 * north).unwrap()
    }

    /// Returns the attenuation of the slide 7 table towards an azimuth.
    fn attenuation(azimuth: f64) -> f64
    {
        defaults::reference().unwrap().dab.pattern.towards(at(azimuth)).value()
    }

    fn close(got: f64, want: f64)
    {
        assert!((got - want).abs() < 1e-9, "got {got}, want {want}");
    }

    #[test]
    fn the_pattern_passes_through_the_table()
    {
        // `docs/ASSUMPTIONS.md`, one row per quadrant.
        let table =
        [
            [0.6, 0.2, 0.0, 0.1, 0.4, 0.8, 1.2, 1.6, 1.8],
            [1.9, 1.8, 1.5, 1.2, 0.8, 0.4, 0.2, 0.1, 0.2],
            [0.6, 1.4, 2.6, 4.0, 5.6, 7.0, 8.1, 8.6, 8.7],
            [8.7, 8.7, 8.5, 7.9, 6.9, 5.4, 3.9, 2.5, 1.4],
        ];
        for (index, want) in (0_u16..).zip(table.concat())
        {
            close(attenuation(10.0 * f64::from(index)), want);
        }
    }

    #[test]
    fn the_pattern_interpolates_between_azimuths_and_across_north()
    {
        close(attenuation(200.0 + 2.5), 2.6 + 0.25 * 1.4);
        close(attenuation(355.0), 1.0);
        close(attenuation(-5.0), 1.0);
        close(attenuation(359.0), 0.9 * 0.6 + 0.1 * 1.4);
    }

    #[test]
    fn rejects_a_negative_attenuation()
    {
        let mut table = [Db::new(0.0).unwrap(); 36];
        assert!(HorizontalPattern::new(table).is_ok());
        table[35] = Db::new(-0.1).unwrap();
        assert!(HorizontalPattern::new(table).is_err());
    }

    #[test]
    fn positions_have_a_range_and_an_azimuth()
    {
        let position = Position::new(300.0, -400.0).unwrap();
        close(position.east(), 300.0);
        close(position.north(), -400.0);
        close(position.range().value(), 500.0);
        close(position.distance(Position::new(-300.0, 400.0).unwrap()).value(), 1000.0);
        close(position.azimuth(), 90.0 + (4.0_f64 / 3.0).atan().to_degrees());
        close(Position::new(-1.0, 0.0).unwrap().azimuth(), -90.0);
    }

    #[test]
    fn the_transmitter_position_stays_finite()
    {
        let origin = Position::new(0.0, 0.0).unwrap();
        assert_eq!(origin.range(), Metres::MIN);
        assert_eq!(origin.distance(origin), Metres::MIN);
        close(defaults::reference().unwrap().dab.pattern.towards(origin).value(), 0.6);
    }

    #[test]
    fn coordinates_have_bounds()
    {
        let corner = Position::new(-3e5, -3e5).unwrap();
        let opposite = Position::new(3e5, 3e5).unwrap();
        assert!(corner.distance(opposite) < Metres::MAX);
        for (east, north) in [(3.1e5, 0.0), (0.0, -3.1e5), (f64::NAN, 0.0), (0.0, f64::NAN)]
        {
            assert!(Position::new(east, north).is_err());
        }
    }
}
