//! Selectivity of the receiver against the frequency offset.

use std::f64::consts::LN_10;

use crate::error::PhysicsError;
use crate::units::{Db, Hertz};

/// Channel spacing of the adjacent channel selectivity test, in Hz
/// (EN 300 224-1 clause 8.2.6.3, table 9).
const TEST_SPACING: f64 = 25e3;

/// Selectivity through points of rising offset from the channel centre, the
/// same on both sides of the channel.
///
/// Between two points, the curve is linear in dB. The first and the last value
/// hold outside the points.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectivityCurve
{
    first: (f64, f64),
    /// Points after the first one.
    others: Vec<(f64, f64)>,
}

impl SelectivityCurve
{
    /// Builds the curve from offsets and selectivities. A selectivity is the
    /// ratio of the unwanted level to the wanted level in the ETSI test.
    ///
    /// # Errors
    ///
    /// Rejects an empty list, offsets that do not increase and a negative
    /// selectivity.
    pub fn new(points: &[(Hertz, Db)]) -> Result<Self, PhysicsError>
    {
        let mut converted = Vec::with_capacity(points.len());
        for (offset, value) in points
        {
            converted.push((offset.value(), value.attenuation("selectivity (dB)")?.value()));
        }
        let rising = converted.iter().zip(converted.iter().skip(1)).all(|(a, b)| a.0 < b.0);
        match converted.split_first()
        {
            Some((first, others)) if rising => Ok(Self { first: *first, others: others.to_vec() }),
            _ => Err(PhysicsError::SelectivityPoints),
        }
    }

    /// Builds a flat curve from one value, given at the 25 kHz spacing of the
    /// ETSI test.
    ///
    /// # Errors
    ///
    /// Rejects a negative selectivity.
    pub fn flat(value: Db) -> Result<Self, PhysicsError>
    {
        Self::new(&[(Hertz::new(TEST_SPACING)?, value)])
    }

    /// Returns the points: offsets in Hz and selectivities in dB.
    pub fn points(&self) -> impl Iterator<Item = (f64, f64)>
    {
        [self.first].into_iter().chain(self.others.iter().copied())
    }

    /// Returns the selectivity at an offset in Hz, of either sign.
    #[must_use]
    pub fn at(&self, offset: f64) -> Db
    {
        let offset = offset.abs();
        let mut value = self.first.1;
        for (from, to) in self.points().zip(self.others.iter().copied())
        {
            let share = ((offset - from.0) / (to.0 - from.0)).clamp(0.0, 1.0);
            value += share * (to.1 - from.1);
        }
        Db::from_db(value)
    }

    /// Returns the offset of the first point, in Hz.
    pub(crate) fn nearest(&self) -> f64
    {
        self.first.0
    }

    /// Returns the selectivity against a block of constant power density,
    /// `bandwidth` wide and centred at `offset`.
    ///
    /// The leaked powers add up in linear units over the block.
    pub(crate) fn over_block(&self, offset: Hertz, bandwidth: Hertz) -> Db
    {
        let low = offset.value() - bandwidth.value() / 2.0;
        let high = offset.value() + bandwidth.value() / 2.0;
        let lowest = self.points().map(|(_, value)| value).fold(f64::INFINITY, f64::min);
        let leak = |low, high| self.leak(low, high, lowest);
        // The curve is even: a block across the channel folds onto itself.
        let leaked = leak(low.max(0.0), high) + leak(0.0, -low);
        Db::from_db(lowest) - Db::from_linear(leaked / (high - low))
    }

    /// Integrates the leaked power density from `low` to `high`, in Hz. A
    /// density of 1 stands for a selectivity of `unit`, in dB.
    fn leak(&self, low: f64, high: f64, unit: f64) -> f64
    {
        let last = self.others.last().unwrap_or(&self.first);
        // The end values hold down to `low` and up to `high`.
        let head = ((low.min(self.first.0), self.first.1), self.first);
        let tail = (*last, (high.max(last.0), last.1));
        let mut total = 0.0;
        let inner = self.points().zip(self.others.iter().copied());
        for (from, to) in [head, tail].into_iter().chain(inner)
        {
            let (start, end) = (from.0.max(low), to.0.min(high));
            if start < end
            {
                let slope = (to.1 - from.1) / (to.0 - from.0);
                let at_start = from.1 + slope * (start - from.0);
                let density = 10.0_f64.powf((unit - at_start) / 10.0);
                total += density * (end - start) * mean_decay(slope * (end - start));
            }
        }
        total
    }
}

/// Returns the mean of a density that falls by `drop` dB, linearly in dB, over
/// its value at the start.
fn mean_decay(drop: f64) -> f64
{
    let exponent = drop * LN_10 / 10.0;
    if exponent == 0.0 { 1.0 } else { -(-exponent).exp_m1() / exponent }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn db(value: f64) -> Db
    {
        Db::new(value).unwrap()
    }

    fn khz(value: f64) -> Hertz
    {
        Hertz::new(value * 1e3).unwrap()
    }

    /// Builds a curve from offsets in kHz and selectivities in dB.
    fn curve(points: &[(f64, f64)]) -> Result<SelectivityCurve, PhysicsError>
    {
        let points: Vec<_> = points.iter().map(|(x, y)| (khz(*x), db(*y))).collect();
        SelectivityCurve::new(&points)
    }

    /// Returns the selectivity over a block given in kHz.
    fn over(points: &[(f64, f64)], offset: f64, bandwidth: f64) -> f64
    {
        curve(points).unwrap().over_block(khz(offset), khz(bandwidth)).value()
    }

    /// Adds up the leaked power by slices, with its own reading of the curve.
    fn slices(points: &[(f64, f64)], offset: f64, bandwidth: f64) -> f64
    {
        let at = |x: f64|
        {
            let inside = points.windows(2).find(|pair| (pair[0].0..pair[1].0).contains(&x));
            match inside
            {
                Some(pair) =>
                {
                    let share = (x - pair[0].0) / (pair[1].0 - pair[0].0);
                    pair[0].1 * (1.0 - share) + pair[1].1 * share
                }
                None if x < points[0].0 => points[0].1,
                None => points[points.len() - 1].1,
            }
        };
        let count = 200_000;
        let mean = (0..count)
            .map(|index| offset + bandwidth * ((f64::from(index) + 0.5) / f64::from(count) - 0.5))
            .map(|x| 10.0_f64.powf(-at(x.abs()) / 10.0))
            .sum::<f64>()
            / f64::from(count);
        -10.0 * mean.log10()
    }

    #[test]
    fn a_flat_curve_keeps_its_value_to_the_last_bit()
    {
        let flat = SelectivityCurve::flat(db(70.0)).unwrap();
        assert_eq!(flat, curve(&[(25.0, 70.0)]).unwrap());
        for (offset, bandwidth) in [(1003.0, 1536.0), (2715.0, 1536.0), (30.0, 40.0)]
        {
            assert_eq!(flat.over_block(khz(offset), khz(bandwidth)), db(70.0));
        }
        assert!((over(&[(25.0, 70.0)], 1.0, 50.0) - 70.0).abs() < 1e-9);
        assert!((over(&[(25.0, 70.0), (900.0, 70.0)], 1003.0, 1536.0) - 70.0).abs() < 1e-9);
    }

    #[test]
    fn the_integral_matches_a_sum_of_slices()
    {
        let rising = [(25.0, 70.0), (400.0, 80.0), (1000.0, 84.0)];
        let dip = [(25.0, 70.0), (900.0, 85.0), (1000.0, 60.0), (1100.0, 90.0)];
        let steep = [(10.0, 0.0), (240.0, 1.0), (260.0, 95.0)];
        for points in [&rising[..], &dip, &steep, &rising[1..], &[(3000.0, 40.0), (4000.0, 50.0)]]
        {
            // The second block ends before the last point, the third spans the channel.
            for (offset, bandwidth) in [(1003.0, 1536.0), (500.0, 700.0), (100.0, 900.0)]
            {
                let got = over(points, offset, bandwidth);
                let want = slices(points, offset, bandwidth);
                assert!((got - want).abs() < 1e-3, "{points:?} at {offset}: {got}, {want}");
            }
        }
    }

    #[test]
    fn one_segment_has_a_closed_form()
    {
        // From 60 dB to 80 dB over the block, the mean density is 0.99 / (2 ln 10)
        // of the density at 60 dB.
        let want = 60.0 - 10.0 * (0.99 / (2.0 * LN_10)).log10();
        assert!((over(&[(100.0, 60.0), (300.0, 80.0)], 200.0, 200.0) - want).abs() < 1e-9);
        assert!((over(&[(100.0, 80.0), (300.0, 60.0)], 200.0, 200.0) - want).abs() < 1e-9);
    }

    #[test]
    fn the_selectivity_over_a_block_stays_between_its_extremes()
    {
        for step in 0..60_i32
        {
            let far = 70.0 + f64::from(step);
            let (low, next) = (over(&[(25.0, 70.0), (1500.0, far)], 1003.0, 1536.0),
                over(&[(25.0, 70.0), (1500.0, far + 1.0)], 1003.0, 1536.0));
            assert!((70.0..=far).contains(&low));
            assert!(low < next);
        }
    }

    #[test]
    fn rejects_malformed_points()
    {
        for points in [&[][..], &[(25.0, 70.0), (25.0, 80.0)], &[(50.0, 70.0), (25.0, 80.0)]]
        {
            assert_eq!(curve(points), Err(PhysicsError::SelectivityPoints));
        }
        assert!(curve(&[(25.0, -1.0)]).is_err());
        assert!(SelectivityCurve::flat(db(-1.0)).is_err());
    }

    #[test]
    fn reads_the_curve_on_both_sides_of_the_channel()
    {
        let curve = curve(&[(25.0, 70.0), (425.0, 80.0), (525.0, 60.0)]).unwrap();
        let cases =
        [
            (0.0, 70.0), (25.0, 70.0), (225.0, 75.0), (425.0, 80.0), (475.0, 70.0),
            (525.0, 60.0), (3000.0, 60.0),
        ];
        for (offset, want) in cases
        {
            for sign in [-1.0, 1.0]
            {
                assert!((curve.at(sign * offset * 1e3).value() - want).abs() < 1e-9, "{offset}");
            }
        }
    }

    #[test]
    fn returns_its_points()
    {
        let curve = curve(&[(25.0, 70.0), (400.0, 80.0)]).unwrap();
        assert!(curve.points().eq([(25e3, 70.0), (400e3, 80.0)]));
        assert!((curve.nearest() - 25e3).abs() < 1e-9);
    }
}
