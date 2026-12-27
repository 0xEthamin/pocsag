//! Default inputs. `docs/ASSUMPTIONS.md` gives the source of each value, or
//! marks it as an assumption.

use crate::error::PhysicsError;
use crate::geo::Geographic;
use crate::mask::EmissionMask;
use crate::pattern::HorizontalPattern;
use crate::propagation::LogDistance;
use crate::selectivity::SelectivityCurve;
use crate::study::{Blocking, Criterion, DabTransmitter, PocsagTransmitter, Receiver, Study};
use crate::units::{Db, Dbi, Dbm, Hertz, Metres};

/// Attenuations of the DAB+ antenna every 10 degrees from north, in dB (slide
/// 7), one row per quadrant.
const PATTERN: [[f64; 9]; 4] =
[
    [0.6, 0.2, 0.0, 0.1, 0.4, 0.8, 1.2, 1.6, 1.8],
    [1.9, 1.8, 1.5, 1.2, 0.8, 0.4, 0.2, 0.1, 0.2],
    [0.6, 1.4, 2.6, 4.0, 5.6, 7.0, 8.1, 8.6, 8.7],
    [8.7, 8.7, 8.5, 7.9, 6.9, 5.4, 3.9, 2.5, 1.4],
];

/// Returns the reference case: block 5A at 1 kW and the EN 300 224-1 receiver.
///
/// # Errors
///
/// None in practice: the constructors accept each default value.
pub fn reference() -> Result<Study, PhysicsError>
{
    let frequency = Hertz::new(173.925e6)?;
    Ok(Study
    {
        dab: DabTransmitter
        {
            centre: Hertz::new(174.928e6)?,
            bandwidth: Hertz::new(1.536e6)?,
            conducted: Dbm::new(60.0)?,
            gain: Dbi::new(9.15)?,
            mask: mask_case_1()?,
            pattern: pattern_of_slide_7()?,
            axis_attenuation: Db::new(0.0)?,
            vertical_attenuation: Db::new(0.0)?,
        },
        pocsag: PocsagTransmitter
        {
            frequency,
            bandwidth: Hertz::new(25e3)?,
            power: Dbm::from_watts(20.0)?,
            gain: Dbi::new(2.15)?,
        },
        receiver: Receiver
        {
            sensitivity: Dbm::new(-111.0)?,
            gain: Dbi::new(0.0)?,
            selectivity: SelectivityCurve::flat(Db::new(70.0)?)?,
            blocking: en_300_224_blocking()?,
        },
        propagation: LogDistance::new(frequency, Metres::new(100.0)?, 4.0)?,
        criterion: Criterion
        {
            ratio: Db::new(8.0)?,
            edge_wanted: Dbm::new(-107.0)?,
            noise: None,
        },
        separation: Metres::new(4200.0)?,
    })
}

/// Returns the blocking limit of the second receiver (EN 300 113 clause 8.9.3),
/// tested from 1 MHz to 10 MHz (clause 8.9.2).
///
/// # Errors
///
/// None in practice: the constructors accept the values.
pub fn en_300_113_blocking() -> Result<Blocking, PhysicsError>
{
    let (nearest, farthest) = (Hertz::new(1e6)?, Hertz::new(10e6)?);
    Ok(Blocking { level: Dbm::new(-23.0)?, nearest, farthest })
}

/// Returns the position of the DAB+ transmitter in Metz.
///
/// # Errors
///
/// None in practice: the constructor accepts the values.
pub fn dab_site() -> Result<Geographic, PhysicsError>
{
    Geographic::new(49.1214, 6.1293)
}

/// Returns the position of the POCSAG transmitter in Metz.
///
/// # Errors
///
/// None in practice: the constructor accepts the values.
pub fn pocsag_site() -> Result<Geographic, PhysicsError>
{
    Geographic::new(49.1133, 6.1862)
}

/// Returns the blocking limit of the baseline receiver (EN 300 224-1 clause
/// 8.2.12.3), tested at 1 MHz within 10 % (clause 8.2.12.2).
fn en_300_224_blocking() -> Result<Blocking, PhysicsError>
{
    let (nearest, farthest) = (Hertz::new(0.9e6)?, Hertz::new(1.1e6)?);
    Ok(Blocking { level: Dbm::new(-37.0)?, nearest, farthest })
}

/// Returns the horizontal pattern of the course case study, slide 7.
fn pattern_of_slide_7() -> Result<HorizontalPattern, PhysicsError>
{
    let mut table = [Db::new(0.0)?; 36];
    for (entry, attenuation) in table.iter_mut().zip(PATTERN.into_iter().flatten())
    {
        *entry = Db::new(attenuation)?;
    }
    HorizontalPattern::new(table)
}

/// Returns case 1 of EN 302 077 clause 4.2.5.2, table 2, in 4 kHz: medium
/// power column in dBc, high power column in dBm.
fn mask_case_1() -> Result<EmissionMask, PhysicsError>
{
    let edge = Hertz::new(0.77e6)?;
    let shoulder = Hertz::new(0.97e6)?;
    let floor = Hertz::new(1.75e6)?;
    let end = Hertz::new(3.0e6)?;
    let relative =
    [
        (edge, Db::new(26.0)?),
        (shoulder, Db::new(71.0)?),
        (floor, Db::new(106.0)?),
        (end, Db::new(106.0)?),
    ];
    let absolute =
    [
        (edge, Dbm::new(34.0)?),
        (shoulder, Dbm::new(-11.0)?),
        (floor, Dbm::new(-46.0)?),
        (end, Dbm::new(-46.0)?),
    ];
    EmissionMask::new(Hertz::new(4e3)?, &relative, Some(&absolute))
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn both_columns_of_the_mask_agree_at_1_kw()
    {
        let mask = mask_case_1().unwrap();
        let medium = Dbm::new(60.0).unwrap();
        let high = Dbm::new(60.001).unwrap();
        for offset in [0.77e6, 0.97e6, 1.75e6, 3.0e6].map(|offset| Hertz::new(offset).unwrap())
        {
            assert_eq!(mask.level(offset, medium), mask.level(offset, high));
        }
    }

    #[test]
    fn the_second_receiver_blocks_14_db_higher()
    {
        let baseline = reference().unwrap().receiver.blocking.level;
        assert_eq!(en_300_113_blocking().unwrap().level - baseline, Db::new(14.0).unwrap());
    }
}
