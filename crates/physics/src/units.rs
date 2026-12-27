//! Physical quantities. A power in dBm and a ratio in dB are distinct types.
//!
//! Constructors reject NaN, infinity and values outside a wide range. Sums can
//! leave this range, so [`crate::Model::new`] checks its inputs again.

use std::iter;
use std::ops::{Add, Sub};

use crate::error::{PhysicsError, check};

/// Largest magnitude of a level, a gain or a ratio, in dB.
const MAX_DB: f64 = 1000.0;

/// Thermal noise in 1 Hz at 290 K, in dBm, rounded as in the usual formula.
const NOISE_DENSITY: f64 = -174.0;

/// Ratio of two powers, in dB. Attenuations are positive.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Db(f64);

impl Db
{
    /// Builds a ratio from its value in dB.
    ///
    /// # Errors
    ///
    /// Rejects NaN and magnitudes above 1000 dB.
    pub fn new(value: f64) -> Result<Self, PhysicsError>
    {
        check("ratio (dB)", value, -MAX_DB, MAX_DB).map(Self)
    }

    /// Returns the value in dB.
    #[must_use]
    pub fn value(self) -> f64
    {
        self.0
    }

    /// Converts a linear power ratio, which must be positive and finite.
    pub(crate) fn from_linear(ratio: f64) -> Self
    {
        Self(10.0 * ratio.log10())
    }

    /// Wraps a finite value in dB.
    pub(crate) fn from_db(value: f64) -> Self
    {
        Self(value)
    }

    /// Returns the attenuation if it is zero or positive.
    pub(crate) fn attenuation(self, quantity: &'static str) -> Result<Self, PhysicsError>
    {
        check(quantity, self.0, 0.0, MAX_DB).map(Self)
    }
}

impl Add for Db
{
    type Output = Self;

    fn add(self, other: Self) -> Self
    {
        Self(self.0 + other.0)
    }
}

impl Sub for Db
{
    type Output = Self;

    fn sub(self, other: Self) -> Self
    {
        Self(self.0 - other.0)
    }
}

/// Antenna gain relative to an isotropic antenna, in dBi.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Dbi(f64);

impl Dbi
{
    /// Builds a gain from its value in dBi.
    ///
    /// # Errors
    ///
    /// Rejects NaN and magnitudes above 1000 dBi.
    pub fn new(value: f64) -> Result<Self, PhysicsError>
    {
        check("gain (dBi)", value, -MAX_DB, MAX_DB).map(Self)
    }

    /// Returns the value in dBi.
    #[must_use]
    pub fn value(self) -> f64
    {
        self.0
    }
}

/// Power relative to one milliwatt, in dBm.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Dbm(f64);

impl Dbm
{
    /// Builds a power from its value in dBm.
    ///
    /// # Errors
    ///
    /// Rejects NaN and magnitudes above 1000 dBm.
    pub fn new(value: f64) -> Result<Self, PhysicsError>
    {
        check("power (dBm)", value, -MAX_DB, MAX_DB).map(Self)
    }

    /// Converts a power in watts.
    ///
    /// # Errors
    ///
    /// Rejects NaN and powers outside 1 pW to 1 GW.
    pub fn from_watts(watts: f64) -> Result<Self, PhysicsError>
    {
        let watts = check("power (W)", watts, 1e-12, 1e9)?;
        Ok(Self::from_milliwatts(watts * 1e3))
    }

    /// Returns the value in dBm.
    #[must_use]
    pub fn value(self) -> f64
    {
        self.0
    }

    /// Returns the thermal noise power in `bandwidth` at 290 K.
    pub(crate) fn thermal_noise(bandwidth: Hertz) -> Self
    {
        Self(NOISE_DENSITY + 10.0 * bandwidth.0.log10())
    }

    /// Checks the range again after additions.
    pub(crate) fn checked(self) -> Result<Self, PhysicsError>
    {
        Self::new(self.0)
    }

    /// Converts a power in milliwatts, which must be positive and finite.
    fn from_milliwatts(milliwatts: f64) -> Self
    {
        Self(10.0 * milliwatts.log10())
    }

    /// Returns the power in milliwatts.
    fn milliwatts(self) -> f64
    {
        10.0_f64.powf(self.0 / 10.0)
    }
}

impl Add<Dbi> for Dbm
{
    type Output = Self;

    fn add(self, gain: Dbi) -> Self
    {
        Self(self.0 + gain.0)
    }
}

impl Add<Db> for Dbm
{
    type Output = Self;

    fn add(self, ratio: Db) -> Self
    {
        Self(self.0 + ratio.0)
    }
}

impl Sub<Db> for Dbm
{
    type Output = Self;

    fn sub(self, attenuation: Db) -> Self
    {
        Self(self.0 - attenuation.0)
    }
}

impl Sub for Dbm
{
    type Output = Db;

    fn sub(self, other: Self) -> Db
    {
        Db(self.0 - other.0)
    }
}

/// Adds powers in linear units: `first` and each of `others`.
pub(crate) fn power_sum(first: Dbm, others: impl IntoIterator<Item = Dbm>) -> Dbm
{
    Dbm::from_milliwatts(iter::once(first).chain(others).map(Dbm::milliwatts).sum())
}

/// Frequency, frequency offset or bandwidth, in Hz.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Hertz(f64);

impl Hertz
{
    /// Builds a frequency from its value in Hz.
    ///
    /// # Errors
    ///
    /// Rejects NaN and values outside 1 Hz to 1 THz.
    pub fn new(value: f64) -> Result<Self, PhysicsError>
    {
        check("frequency (Hz)", value, 1.0, 1e12).map(Self)
    }

    /// Returns the value in Hz.
    #[must_use]
    pub fn value(self) -> f64
    {
        self.0
    }

    /// Returns the bandwidth correction from `reference` to `self`, in dB.
    pub(crate) fn over(self, reference: Self) -> Db
    {
        Db::from_linear(self.0 / reference.0)
    }
}

/// Distance in metres.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Metres(f64);

impl Metres
{
    /// Shortest distance the model evaluates.
    pub const MIN: Self = Self(1.0);
    /// Longest distance the model evaluates.
    pub const MAX: Self = Self(1e6);

    /// Builds a distance from its value in metres.
    ///
    /// # Errors
    ///
    /// Rejects NaN and values outside [`Metres::MIN`] to [`Metres::MAX`].
    pub fn new(value: f64) -> Result<Self, PhysicsError>
    {
        check("distance (m)", value, Self::MIN.0, Self::MAX.0).map(Self)
    }

    /// Returns the value in metres.
    #[must_use]
    pub fn value(self) -> f64
    {
        self.0
    }

    /// Raises a finite value to [`Metres::MIN`]. The length of a link can exceed
    /// [`Metres::MAX`], which bounds the inputs.
    pub(crate) fn at_least_min(value: f64) -> Self
    {
        Self(value.max(Self::MIN.0))
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Asserts equality within the rounding of `f64`.
    fn close(got: f64, want: f64)
    {
        assert!((got - want).abs() < 1e-9, "got {got}, want {want}");
    }

    #[test]
    fn constructors_enforce_their_ranges()
    {
        for value in [-1000.0, 1000.0]
        {
            assert_eq!(Db::new(value).map(Db::value), Ok(value));
            assert_eq!(Dbi::new(value).map(Dbi::value), Ok(value));
            assert_eq!(Dbm::new(value).map(Dbm::value), Ok(value));
        }
        for value in [-1000.1, 1000.1, f64::NAN]
        {
            assert!(Db::new(value).is_err());
            assert!(Dbi::new(value).is_err());
            assert!(Dbm::new(value).is_err());
        }
        assert_eq!(Hertz::new(2.0).map(Hertz::value), Ok(2.0));
        assert_eq!(Metres::new(2.0).map(Metres::value), Ok(2.0));
        assert!(Hertz::new(0.0).is_err());
        assert!(Metres::new(0.0).is_err());
        assert!(Dbm::from_watts(0.0).is_err());
    }

    #[test]
    fn an_attenuation_is_not_negative()
    {
        let value = |db| Db::new(db).unwrap().attenuation("a").map(Db::value);
        assert_eq!(value(0.0), Ok(0.0));
        assert_eq!(value(3.0), Ok(3.0));
        assert!(value(-0.1).is_err());
    }

    #[test]
    fn watts_convert_to_dbm()
    {
        close(Dbm::from_watts(1.0).unwrap().value(), 30.0);
        close(Dbm::from_watts(20.0).unwrap().value(), 43.010_299_956_6);
    }

    #[test]
    fn operations_keep_the_sign()
    {
        let (three, one) = (Db::new(3.0).unwrap(), Db::new(1.0).unwrap());
        let power = Dbm::new(10.0).unwrap();
        close((three + one).value(), 4.0);
        close((three - one).value(), 2.0);
        close((power + three).value(), 13.0);
        close((power - three).value(), 7.0);
        close((power + Dbi::new(2.15).unwrap()).value(), 12.15);
        close((power - Dbm::new(4.0).unwrap()).value(), 6.0);
    }

    #[test]
    fn powers_add_in_linear_units()
    {
        let ten = Dbm::new(10.0).unwrap();
        close(power_sum(ten, []).value(), 10.0);
        close(power_sum(ten, [ten]).value(), 13.010_299_956_6);
        close(power_sum(ten, [ten; 9]).value(), 20.0);
        let floor = Dbm::new(-1000.0).unwrap();
        assert!(power_sum(floor, [floor]).value().is_finite());
        let ceiling = Dbm::new(1000.0).unwrap();
        assert!(power_sum(ceiling, [ceiling]).value().is_finite());
    }

    #[test]
    fn thermal_noise_grows_with_the_bandwidth()
    {
        let noise = |hertz| Dbm::thermal_noise(Hertz::new(hertz).unwrap()).value();
        close(noise(1.0), -174.0);
        close(noise(25e3), -130.020_599_913_3);
    }

    #[test]
    fn bandwidths_compare_in_db()
    {
        let ratio = Hertz::new(25e3).unwrap().over(Hertz::new(4e3).unwrap());
        close(ratio.value(), 7.958_800_173_4);
    }

    #[test]
    fn links_have_a_shortest_length()
    {
        assert_eq!(Metres::at_least_min(0.0), Metres::MIN);
        assert_eq!(Metres::at_least_min(5.0), Metres(5.0));
        assert_eq!(Metres::at_least_min(1.5e6), Metres(1.5e6));
    }
}
