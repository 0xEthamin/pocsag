//! Emission mask of the DAB+ transmitter (EN 302 077 clause 4.2.5.2).

use crate::error::PhysicsError;
use crate::units::{Db, Dbm, Hertz, power_sum};

/// Highest conducted power of the low power class, in W (EN 302 077 clause 3.1).
const LOW_POWER_MAX: f64 = 25.0;

/// Highest conducted power of the medium power class, in W (same clause).
const MEDIUM_POWER_MAX: f64 = 1000.0;

/// Rounding accepted at the limit of a power class, in dB. A power computed
/// from an EIRP and a gain can exceed 60 dBm by the last digit of `f64`.
const ROUNDING: f64 = 1e-9;

/// Slices of the channel in [`EmissionMask::integrated_level`].
const SLICES: u16 = 1000;

/// Broken line through points of rising abscissa.
#[derive(Clone, Debug, PartialEq)]
struct Curve(Vec<(f64, f64)>);

impl Curve
{
    /// Builds the curve from two points or more.
    fn new(points: Vec<(f64, f64)>) -> Result<Self, PhysicsError>
    {
        let rising = points.iter().zip(points.iter().skip(1)).all(|(a, b)| a.0 < b.0);
        if points.len() < 2 || !rising
        {
            return Err(PhysicsError::MaskPoints);
        }
        Ok(Self(points))
    }

    /// Interpolates at `x`. Returns `None` outside the points.
    fn at(&self, x: f64) -> Option<f64>
    {
        self.0.iter().zip(self.0.iter().skip(1)).find(|(a, b)| (a.0..=b.0).contains(&x)).map(
            |(a, b)| a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0),
        )
    }
}

/// Highest unwanted emission level against the offset from the block centre.
///
/// The medium power class has relative limits, the high power class absolute
/// ones. Low power transmitters, up to 25 W, have no level here.
#[derive(Clone, Debug, PartialEq)]
pub struct EmissionMask
{
    reference: Hertz,
    relative: Curve,
    absolute: Option<Curve>,
}

impl EmissionMask
{
    /// Builds a mask whose levels hold in the bandwidth `reference`.
    ///
    /// `relative` gives attenuations below the conducted power, for more than
    /// 25 W and up to 1 kW. `absolute` gives levels at the antenna port, above
    /// 1 kW.
    ///
    /// # Errors
    ///
    /// Rejects a negative attenuation, fewer than two points and offsets that
    /// do not increase.
    pub fn new
    (
        reference: Hertz,
        relative: &[(Hertz, Db)],
        absolute: Option<&[(Hertz, Dbm)]>,
    ) -> Result<Self, PhysicsError>
    {
        let mut attenuations = Vec::with_capacity(relative.len());
        for (x, y) in relative
        {
            attenuations.push((x.value(), y.attenuation("mask attenuation (dB)")?.value()));
        }
        let absolute = absolute
            .map(|points| Curve::new(points.iter().map(|(x, y)| (x.value(), y.value())).collect()))
            .transpose()?;
        Ok(Self { reference, relative: Curve::new(attenuations)?, absolute })
    }

    /// Returns the bandwidth in which the levels hold.
    #[must_use]
    pub fn reference(&self) -> Hertz
    {
        self.reference
    }

    /// Returns the level at the antenna port in the reference bandwidth.
    ///
    /// # Errors
    ///
    /// Rejects an offset outside the points and a power without mask column.
    pub fn level(&self, offset: Hertz, conducted: Dbm) -> Result<Dbm, PhysicsError>
    {
        self.level_at(offset.value(), conducted)
    }

    /// Returns the power in a channel centred at `offset`, integrated over it.
    ///
    /// The model reads the mask at the channel centre. This value measures the
    /// error of that reading.
    ///
    /// # Errors
    ///
    /// Same as [`EmissionMask::level`], for each point of the channel.
    pub fn integrated_level
    (
        &self,
        offset: Hertz,
        bandwidth: Hertz,
        conducted: Dbm,
    ) -> Result<Dbm, PhysicsError>
    {
        let width = bandwidth.value() / f64::from(SLICES);
        let first = offset.value() - bandwidth.value() / 2.0 + width / 2.0;
        let slice = |index: u16| self.level_at(first + width * f64::from(index), conducted);
        let mut others = Vec::with_capacity(usize::from(SLICES));
        for index in 1..SLICES
        {
            others.push(slice(index)?);
        }
        let total = power_sum(slice(0)?, others);
        Ok(total + Db::from_linear(width / self.reference.value()))
    }

    /// Returns the level at an offset in Hz.
    fn level_at(&self, offset: f64, conducted: Dbm) -> Result<Dbm, PhysicsError>
    {
        let missing = PhysicsError::OffsetOutsideMask(offset);
        let conducted = conducted.checked()?;
        let above = |watts| Ok((conducted - Dbm::from_watts(watts)?).value() > ROUNDING);
        if !above(LOW_POWER_MAX)?
        {
            return Err(PhysicsError::PowerOutsideMask(conducted.value()));
        }
        if !above(MEDIUM_POWER_MAX)?
        {
            let attenuation = self.relative.at(offset).ok_or(missing)?;
            return Ok(conducted - Db::from_db(attenuation));
        }
        let absolute = self
            .absolute
            .as_ref()
            .ok_or(PhysicsError::PowerOutsideMask(conducted.value()))?;
        Dbm::new(absolute.at(offset).ok_or(missing)?)
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn db(value: f64) -> Db
    {
        Db::new(value).unwrap()
    }

    fn dbm(value: f64) -> Dbm
    {
        Dbm::new(value).unwrap()
    }

    fn mhz(value: f64) -> Hertz
    {
        Hertz::new(value * 1e6).unwrap()
    }

    /// Case 1 of EN 302 077 table 2, medium and high power columns.
    fn case_1() -> EmissionMask
    {
        let offsets = [0.77, 0.97, 1.75, 3.0].map(mhz);
        let relative: Vec<_> =
            offsets.into_iter().zip([26.0, 71.0, 106.0, 106.0].map(db)).collect();
        let absolute: Vec<_> =
            offsets.into_iter().zip([34.0, -11.0, -46.0, -46.0].map(dbm)).collect();
        EmissionMask::new(Hertz::new(4e3).unwrap(), &relative, Some(&absolute)).unwrap()
    }

    /// Returns the level of the case 1 mask.
    fn level(offset: f64, conducted: f64) -> f64
    {
        case_1().level(mhz(offset), dbm(conducted)).unwrap().value()
    }

    fn close(got: f64, want: f64)
    {
        assert!((got - want).abs() < 1e-4, "got {got}, want {want}");
    }

    #[test]
    fn the_medium_class_is_relative_and_the_high_class_absolute()
    {
        close(level(1.003, 60.0), 60.0 - 72.480_77);
        close(level(1.003, 50.0), 50.0 - 72.480_77);
        close(level(1.003, 66.0), 60.0 - 72.480_77);
        close(level(1.003, 60.001), 60.0 - 72.480_77);
    }

    #[test]
    fn the_mask_passes_through_its_points()
    {
        for (offset, attenuation) in [(0.77, 26.0), (0.97, 71.0), (1.75, 106.0), (3.0, 106.0)]
        {
            close(level(offset, 60.0), 60.0 - attenuation);
        }
    }

    #[test]
    fn a_mask_falls_with_the_offset()
    {
        let levels: Vec<f64> =
            (0..98).map(|i| level(0.77 + 0.01 * f64::from(i), 60.0)).collect();
        assert!(levels.iter().zip(levels.iter().skip(1)).all(|(near, far)| near > far));
    }

    #[test]
    fn offsets_outside_the_points_have_no_level()
    {
        for offset in [0.769, 3.001]
        {
            for conducted in [60.0, 66.0]
            {
                let error = case_1().level(mhz(offset), dbm(conducted)).unwrap_err();
                assert_eq!(error, PhysicsError::OffsetOutsideMask(mhz(offset).value()));
            }
        }
    }

    #[test]
    fn powers_without_column_have_no_level()
    {
        let low = Dbm::from_watts(25.0).unwrap();
        let error = PhysicsError::PowerOutsideMask(low.value());
        assert_eq!(case_1().level(mhz(1.0), low), Err(error));
        assert!(case_1().level(mhz(1.0), Dbm::from_watts(25.1).unwrap()).is_ok());

        let points = [(mhz(0.77), db(26.0)), (mhz(3.0), db(106.0))];
        let medium = EmissionMask::new(mhz(0.004), &points, None).unwrap();
        assert!(medium.level(mhz(1.0), dbm(60.0)).is_ok());
        // 69.15 dBm minus 9.15 dBi, rounded up by `f64`.
        assert!(medium.level(mhz(1.0), dbm(69.15 - 9.15)).is_ok());
        assert!(medium.level(mhz(1.0), dbm(60.0 + 1e-8)).is_err());
        let error = PhysicsError::PowerOutsideMask(61.0);
        assert_eq!(medium.level(mhz(1.0), dbm(61.0)), Err(error));
    }

    #[test]
    fn rejects_malformed_points()
    {
        let build = |points: &[(f64, f64)]|
        {
            let points: Vec<_> = points.iter().map(|(x, y)| (mhz(*x), db(*y))).collect();
            EmissionMask::new(mhz(0.004), &points, None)
        };
        assert_eq!(build(&[(1.0, 26.0)]), Err(PhysicsError::MaskPoints));
        assert_eq!(build(&[(1.0, 26.0), (1.0, 71.0)]), Err(PhysicsError::MaskPoints));
        assert_eq!(build(&[(2.0, 26.0), (1.0, 71.0)]), Err(PhysicsError::MaskPoints));
        assert!(build(&[(1.0, -26.0), (2.0, 71.0)]).is_err());
        assert!(build(&[(1.0, 26.0), (2.0, 71.0)]).is_ok());

        let points = [(mhz(1.0), db(26.0)), (mhz(2.0), db(71.0))];
        let absolute = [(mhz(1.0), dbm(34.0))];
        let error = EmissionMask::new(mhz(0.004), &points, Some(&absolute)).unwrap_err();
        assert_eq!(error, PhysicsError::MaskPoints);
    }

    #[test]
    fn integration_over_the_channel_confirms_the_centre_value()
    {
        let mask = case_1();
        assert_eq!(mask.reference(), mhz(0.004));
        let integrated = mask.integrated_level(mhz(1.003), mhz(0.025), dbm(60.0)).unwrap();
        close(60.0 - integrated.value(), 64.5099);
        let centre = level(1.003, 60.0) + 10.0 * (25.0_f64 / 4.0).log10();
        assert!((integrated.value() - centre).abs() < 0.02);
    }

    #[test]
    fn integration_stops_at_the_end_of_the_mask()
    {
        assert!(case_1().integrated_level(mhz(0.77), mhz(0.025), dbm(60.0)).is_err());
        assert!(case_1().integrated_level(mhz(3.0), mhz(0.025), dbm(60.0)).is_err());
    }
}
