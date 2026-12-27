//! Search of the distance where a margin turns positive.

use std::cmp::Ordering;

use crate::units::{Db, Metres};

/// Halvings of the search interval. From 1000 km, the last one is shorter than
/// 1e-12 m.
const HALVINGS: u32 = 64;

/// Limit of an exclusion area on one side of the DAB+ transmitter. The search
/// ends at the POCSAG transmitter on its side, at [`Metres::MAX`] elsewhere.
///
/// The order follows the size of the area.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Contour
{
    /// The criterion holds over the whole search range.
    NoExclusion,
    /// The criterion fails below this distance and holds from there to the end
    /// of the search range.
    At(Metres),
    /// The criterion fails up to the end of the search range.
    BeyondRange,
}

impl Contour
{
    /// Returns the larger of two contours.
    pub(crate) fn larger(self, other: Self) -> Self
    {
        match self.partial_cmp(&other)
        {
            Some(Ordering::Less) => other,
            _ => self,
        }
    }
}

/// Returns the shortest distance where `margin` is zero or positive.
///
/// `margin` must not decrease with distance from `nearest` to `farthest`, and
/// `nearest` must be the shorter distance.
pub(crate) fn first_compliant
(
    margin: &dyn Fn(Metres) -> Db,
    nearest: Metres,
    farthest: Metres,
) -> Contour
{
    let holds = |distance: Metres| margin(distance).value() >= 0.0;
    if holds(nearest)
    {
        return Contour::NoExclusion;
    }
    if !holds(farthest)
    {
        return Contour::BeyondRange;
    }
    let (mut failing, mut compliant) = (nearest.value(), farthest.value());
    for _ in 0..HALVINGS
    {
        let middle = f64::midpoint(failing, compliant);
        if holds(Metres::at_least_min(middle))
        {
            compliant = middle;
        }
        else
        {
            failing = middle;
        }
    }
    Contour::At(Metres::at_least_min(compliant))
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Solves over 1 m to 1000 m a margin given in raw values.
    fn solve(margin: impl Fn(f64) -> f64) -> Contour
    {
        let margin = |distance: Metres| Db::new(margin(distance.value())).unwrap();
        first_compliant(&margin, Metres::MIN, Metres::new(1000.0).unwrap())
    }

    /// Asserts that the solution lies at `want` metres.
    fn at(contour: Contour, want: f64)
    {
        let Contour::At(distance) = contour else { panic!("no crossing: {contour:?}") };
        assert!((distance.value() - want).abs() < 1e-9, "got {distance:?}, want {want}");
    }

    #[test]
    fn finds_the_crossing()
    {
        at(solve(|x| x / 10.0 - 12.3), 123.0);
        at(solve(|x| if x < 3.0 { -1.0 } else { f64::from(x > 5.0) }), 3.0);
    }

    #[test]
    fn a_zero_margin_complies()
    {
        assert_eq!(solve(|x| x / 10.0 - 0.1), Contour::NoExclusion);
        at(solve(|x| if x < 1000.0 { -1.0 } else { 0.0 }), 1000.0);
    }

    #[test]
    fn reports_the_absence_of_crossing()
    {
        assert_eq!(solve(|_| 1.0), Contour::NoExclusion);
        assert_eq!(solve(|_| -1.0), Contour::BeyondRange);
    }

    #[test]
    fn contours_sort_by_size()
    {
        let near = Contour::At(Metres::MIN);
        assert!(Contour::NoExclusion < near);
        assert!(near < Contour::At(Metres::MAX));
        assert!(Contour::At(Metres::MAX) < Contour::BeyondRange);
        assert_eq!(near.larger(Contour::NoExclusion), near);
        assert_eq!(near.larger(Contour::BeyondRange), Contour::BeyondRange);
    }
}
