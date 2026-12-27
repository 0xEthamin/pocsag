//! Reasons to reject an input.

use std::error::Error;
use std::fmt;

/// Reason to reject an input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PhysicsError
{
    /// A value is not finite or lies outside its accepted range.
    OutOfRange
    {
        /// Name of the quantity.
        quantity: &'static str,
        /// Rejected value.
        value: f64,
        /// Lowest accepted value.
        min: f64,
        /// Highest accepted value.
        max: f64,
    },
    /// The mask has fewer than two points, or its offsets do not increase.
    MaskPoints,
    /// The selectivity curve has no point, or its offsets do not increase.
    SelectivityPoints,
    /// The mask gives no level at this offset, in Hz.
    OffsetOutsideMask(f64),
    /// The mask has no column for this conducted power, in dBm.
    PowerOutsideMask(f64),
    /// The path loss uses another frequency than the POCSAG channel.
    FrequencyMismatch,
    /// The grid is empty or has too many cells.
    GridSize(usize),
}

impl fmt::Display for PhysicsError
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        match self
        {
            Self::OutOfRange { quantity, value, min, max } =>
            {
                write!(f, "{quantity}: {value} is outside {min} to {max}")
            }
            Self::MaskPoints => write!(f, "the mask needs two points or more, by rising offset"),
            Self::SelectivityPoints =>
            {
                write!(f, "the selectivity needs one point or more, by rising offset")
            }
            Self::OffsetOutsideMask(offset) =>
            {
                write!(f, "the mask gives no level at an offset of {offset} Hz")
            }
            Self::PowerOutsideMask(power) =>
            {
                write!(f, "the mask gives no level for a conducted power of {power} dBm")
            }
            Self::FrequencyMismatch =>
            {
                write!(f, "the path loss and the POCSAG channel have different frequencies")
            }
            Self::GridSize(count) => write!(f, "a grid cannot hold {count} cells"),
        }
    }
}

impl Error for PhysicsError {}

/// Returns `value` if it lies between `min` and `max`. NaN lies outside.
pub(crate) fn check
(
    quantity: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, PhysicsError>
{
    if (min..=max).contains(&value)
    {
        Ok(value)
    }
    else
    {
        Err(PhysicsError::OutOfRange { quantity, value, min, max })
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn accepts_the_bounds_and_rejects_the_rest()
    {
        assert_eq!(check("x", 1.0, 1.0, 2.0), Ok(1.0));
        assert_eq!(check("x", 2.0, 1.0, 2.0), Ok(2.0));
        for value in [0.9, 2.1, f64::INFINITY, f64::NEG_INFINITY, f64::NAN]
        {
            assert!(check("x", value, 1.0, 2.0).is_err(), "{value}");
        }
    }

    #[test]
    fn names_the_defect()
    {
        let cases =
        [
            (check("gain", 3.0, 1.0, 2.0).unwrap_err(), "gain: 3 is outside 1 to 2"),
            (PhysicsError::MaskPoints, "the mask needs two points or more, by rising offset"),
            (
                PhysicsError::SelectivityPoints,
                "the selectivity needs one point or more, by rising offset",
            ),
            (
                PhysicsError::OffsetOutsideMask(5.0),
                "the mask gives no level at an offset of 5 Hz",
            ),
            (
                PhysicsError::PowerOutsideMask(40.0),
                "the mask gives no level for a conducted power of 40 dBm",
            ),
            (
                PhysicsError::FrequencyMismatch,
                "the path loss and the POCSAG channel have different frequencies",
            ),
            (PhysicsError::GridSize(0), "a grid cannot hold 0 cells"),
        ];
        for (error, text) in cases
        {
            assert_eq!(error.to_string(), text);
        }
    }
}
