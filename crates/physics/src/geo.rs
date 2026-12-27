//! Conversion between geographic coordinates and the flat map.

use crate::error::{PhysicsError, check};
use crate::pattern::Position;

/// Semi-major axis of the WGS 84 ellipsoid, in metres (EPSG:4326).
const SEMI_MAJOR: f64 = 6_378_137.0;

/// Flattening of the WGS 84 ellipsoid (EPSG:4326).
const FLATTENING: f64 = 1.0 / 298.257_223_563;

/// Largest latitude, in degrees. The scale of a longitude vanishes at the poles.
const MAX_LATITUDE: f64 = 85.0;

/// Point on the WGS 84 ellipsoid, in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geographic
{
    latitude: f64,
    longitude: f64,
}

impl Geographic
{
    /// Builds a point from its latitude and longitude in degrees.
    ///
    /// # Errors
    ///
    /// Rejects NaN, latitudes beyond 85 degrees and longitudes beyond 180.
    pub fn new(latitude: f64, longitude: f64) -> Result<Self, PhysicsError>
    {
        Ok(Self
        {
            latitude: check("latitude (deg)", latitude, -MAX_LATITUDE, MAX_LATITUDE)?,
            longitude: check("longitude (deg)", longitude, -180.0, 180.0)?,
        })
    }

    /// Returns the latitude in degrees, positive to the north.
    #[must_use]
    pub fn latitude(self) -> f64
    {
        self.latitude
    }

    /// Returns the longitude in degrees, positive to the east.
    #[must_use]
    pub fn longitude(self) -> f64
    {
        self.longitude
    }
}

/// Flat map tangent to the ellipsoid at the DAB+ transmitter.
///
/// The scales of the origin apply to the whole map. At the latitude of Metz,
/// 10 km to the north, the east coordinate is 0.2 % too long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalFrame
{
    origin: Geographic,
    /// Metres per degree of longitude.
    east_scale: f64,
    /// Metres per degree of latitude.
    north_scale: f64,
}

impl LocalFrame
{
    /// Builds the map around the DAB+ transmitter.
    #[must_use]
    pub fn new(origin: Geographic) -> Self
    {
        let (sine, cosine) = origin.latitude.to_radians().sin_cos();
        let eccentricity = FLATTENING * (2.0 - FLATTENING);
        let flat = 1.0 - eccentricity * sine * sine;
        let prime_vertical = SEMI_MAJOR / flat.sqrt();
        let meridian = prime_vertical * (1.0 - eccentricity) / flat;
        Self
        {
            origin,
            east_scale: (prime_vertical * cosine).to_radians(),
            north_scale: meridian.to_radians(),
        }
    }

    /// Returns the position of a point on the map.
    ///
    /// # Errors
    ///
    /// Rejects a point outside the coordinates that [`Position`] accepts.
    pub fn position(&self, point: Geographic) -> Result<Position, PhysicsError>
    {
        Position::new(
            (point.longitude - self.origin.longitude) * self.east_scale,
            (point.latitude - self.origin.latitude) * self.north_scale,
        )
    }

    /// Returns the geographic coordinates of a position on the map.
    ///
    /// # Errors
    ///
    /// Rejects a position outside the coordinates that [`Geographic`] accepts.
    pub fn point(&self, position: Position) -> Result<Geographic, PhysicsError>
    {
        Geographic::new(
            self.origin.latitude + position.north() / self.north_scale,
            self.origin.longitude + position.east() / self.east_scale,
        )
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::defaults;

    fn point(latitude: f64, longitude: f64) -> Geographic
    {
        Geographic::new(latitude, longitude).unwrap()
    }

    fn close(got: f64, want: f64, tolerance: f64)
    {
        assert!((got - want).abs() < tolerance, "got {got}, want {want}");
    }

    /// Checks the scales against closed forms: `a (1 - e2)` for the meridian
    /// radius at the equator, `a / sqrt(1 - e2 / 2)` for the other at 45 degrees.
    #[test]
    fn scales_follow_the_ellipsoid()
    {
        let equator = LocalFrame::new(point(0.0, 0.0)).position(point(1.0, 1.0)).unwrap();
        close(equator.east(), 111_319.49, 0.01);
        close(equator.north(), 110_574.28, 0.01);
        let middle = LocalFrame::new(point(45.0, 7.0)).position(point(46.0, 8.0)).unwrap();
        close(middle.east(), 78_846.84, 0.01);
        close(middle.north(), 111_131.78, 0.01);
    }

    #[test]
    fn the_axes_point_east_and_north()
    {
        let frame = LocalFrame::new(point(49.0, 6.0));
        let south_west = frame.position(point(48.9, 5.9)).unwrap();
        assert!(south_west.east() < 0.0 && south_west.north() < 0.0);
        let origin = frame.position(point(49.0, 6.0)).unwrap();
        assert_eq!((origin.east(), origin.north()), (0.0, 0.0));
    }

    #[test]
    fn both_conversions_are_inverse()
    {
        let frame = LocalFrame::new(point(49.0, 6.0));
        let back = frame.point(frame.position(point(49.1, 6.3)).unwrap()).unwrap();
        close(back.latitude(), 49.1, 1e-12);
        close(back.longitude(), 6.3, 1e-12);
    }

    /// The distance comes from the Vincenty formula on the same ellipsoid.
    #[test]
    fn the_two_sites_of_metz_are_4250_m_apart()
    {
        let frame = LocalFrame::new(defaults::dab_site().unwrap());
        let pocsag = frame.position(defaults::pocsag_site().unwrap()).unwrap();
        close(pocsag.range().value(), 4250.2, 1.0);
        close(pocsag.azimuth(), 102.21, 0.05);
    }

    #[test]
    fn rejects_points_outside_the_ranges()
    {
        for (latitude, longitude) in [(85.1, 0.0), (-85.1, 0.0), (0.0, 180.1), (f64::NAN, 0.0)]
        {
            assert!(Geographic::new(latitude, longitude).is_err(), "{latitude}, {longitude}");
        }
        let frame = LocalFrame::new(point(84.99, 0.0));
        assert!(frame.position(point(0.0, 0.0)).is_err());
        assert!(frame.point(Position::new(0.0, 2e4).unwrap()).is_err());
    }
}
