//! Studies of the report. `docs/ASSUMPTIONS.md` gives the source of each value.

use physics::{Db, Dbm, EmissionMask, Hertz, LogDistance, Metres, PhysicsError};
use physics::{SelectivityCurve, Study};
use physics::defaults;

/// Receiver of the first two scenarios.
const BASELINE: &str =
    "EN 300 224 pager selectivity, base station blocking applied to a pager (assumption)";

/// Second receiver of the third scenario.
const LAND_MOBILE: &str =
    "EN 300 224 pager selectivity, EN 300 113 land mobile blocking applied to a pager (assumption)";

/// Receiver of the sensitivity variants that change its figures.
const VARIANT: &str = "sensitivity variant, sources in docs/ASSUMPTIONS.md";

/// Emission mask of the reference case.
const MASK_1: &str = "EN 302 077 case 1";

/// Emission mask of the filtered transmitter.
const MASK_4: &str = "EN 302 077 case 4";

/// Points of `MASK_4` (clause 4.2.5.2, table 5, medium power column).
const POINTS_4: [(f64, f64); 4] = [(0.77e6, 26.0), (0.97e6, 78.0), (2.2e6, 126.0), (3e6, 126.0)];

/// Study with the texts that present it.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedStudy
{
    /// Name in the tables. The oracle uses the same one.
    pub name: &'static str,
    /// Origin of the receiver figures.
    pub receiver: &'static str,
    /// Origin of the emission mask.
    pub mask: &'static str,
    /// Inputs.
    pub study: Study,
}

/// Changes the reference study and names the result.
fn named
(
    name: &'static str,
    receiver: &'static str,
    change: impl FnOnce(&mut Study) -> Result<(), PhysicsError>,
) -> Result<NamedStudy, PhysicsError>
{
    let mut study = defaults::reference()?;
    change(&mut study)?;
    Ok(NamedStudy { name, receiver, mask: MASK_1, study })
}

/// Names the reference study at another conducted power, in watts.
fn powered(name: &'static str, watts: f64) -> Result<NamedStudy, PhysicsError>
{
    named(name, BASELINE, |study|
    {
        study.dab.conducted = Dbm::from_watts(watts)?;
        Ok(())
    })
}

/// Names the reference study with another selectivity and blocking level. The
/// level keeps the test range of the standard it comes from.
fn receiver
(
    name: &'static str,
    selectivity: f64,
    blocking: f64,
) -> Result<NamedStudy, PhysicsError>
{
    named(name, VARIANT, |study|
    {
        study.receiver.selectivity = SelectivityCurve::flat(Db::new(selectivity)?)?;
        study.receiver.blocking.level = Dbm::new(blocking)?;
        Ok(())
    })
}

/// Names the study of the second receiver with another selectivity, in dB.
fn land_mobile(name: &'static str, selectivity: f64) -> Result<NamedStudy, PhysicsError>
{
    named(name, VARIANT, |study|
    {
        study.receiver.selectivity = SelectivityCurve::flat(Db::new(selectivity)?)?;
        study.receiver.blocking = defaults::en_300_113_blocking()?;
        Ok(())
    })
}

/// Names the reference study with another path loss exponent.
fn exponent(name: &'static str, gamma: f64) -> Result<NamedStudy, PhysicsError>
{
    named(name, BASELINE, |study|
    {
        let reference = study.propagation.reference();
        study.propagation = LogDistance::new(study.pocsag.frequency, reference, gamma)?;
        Ok(())
    })
}

/// Names the reference study with a pattern attenuation on the distance curves.
fn attenuated(name: &'static str, attenuation: f64) -> Result<NamedStudy, PhysicsError>
{
    named(name, BASELINE, |study|
    {
        study.dab.axis_attenuation = Db::new(attenuation)?;
        Ok(())
    })
}

/// Names the reference study with another required C/I, in dB.
fn required(name: &'static str, ratio: f64) -> Result<NamedStudy, PhysicsError>
{
    named(name, BASELINE, |study|
    {
        study.criterion.ratio = Db::new(ratio)?;
        Ok(())
    })
}

/// Names the reference study with another distance between the sites, in metres.
fn separated(name: &'static str, separation: f64) -> Result<NamedStudy, PhysicsError>
{
    named(name, BASELINE, |study|
    {
        study.separation = Metres::new(separation)?;
        Ok(())
    })
}

/// Names the reference study with another DAB+ centre frequency, in Hz.
fn centred(name: &'static str, centre: f64) -> Result<NamedStudy, PhysicsError>
{
    named(name, BASELINE, |study|
    {
        study.dab.centre = Hertz::new(centre)?;
        Ok(())
    })
}

/// Names the reference study with the blocking of the second receiver.
fn second_receiver(name: &'static str) -> Result<NamedStudy, PhysicsError>
{
    named(name, LAND_MOBILE, |study|
    {
        study.receiver.blocking = defaults::en_300_113_blocking()?;
        Ok(())
    })
}

/// Replaces the mask of a study.
fn masked
(
    named: NamedStudy,
    mask: &'static str,
    points: &[(f64, f64)],
) -> Result<NamedStudy, PhysicsError>
{
    let mut study = named.study;
    study.dab.mask = relative_mask(points)?;
    Ok(NamedStudy { mask, study, ..named })
}

/// Builds a relative mask in 4 kHz from offsets in Hz and attenuations in dB.
fn relative_mask(points: &[(f64, f64)]) -> Result<EmissionMask, PhysicsError>
{
    let mut converted = Vec::with_capacity(points.len());
    for &(offset, attenuation) in points
    {
        converted.push((Hertz::new(offset)?, Db::new(attenuation)?));
    }
    EmissionMask::new(Hertz::new(4e3)?, &converted, None)
}

/// Returns the first scenario: the reference case.
///
/// # Errors
///
/// None in practice: the constructors accept each value.
pub fn reference() -> Result<NamedStudy, PhysicsError>
{
    named("S1 reference", BASELINE, |_| Ok(()))
}

/// Returns the second scenario: three conducted powers with the same antenna.
///
/// # Errors
///
/// None in practice: the constructors accept each value.
pub fn powers() -> Result<[NamedStudy; 3], PhysicsError>
{
    Ok([powered("S2 250 W", 250.0)?, powered("S2 1 kW", 1e3)?, powered("S2 4 kW", 4e3)?])
}

/// Returns the third scenario: two receivers that differ by their blocking.
///
/// # Errors
///
/// None in practice: the constructors accept each value.
pub fn receivers() -> Result<[NamedStudy; 2], PhysicsError>
{
    Ok([
        named("S3 EN 300 224", BASELINE, |_| Ok(()))?,
        second_receiver("S3 EN 300 113 blocking")?,
    ])
}

/// Returns the first scenario followed by its variants.
///
/// # Errors
///
/// None in practice: the constructors accept each value.
pub fn sensitivity() -> Result<Vec<NamedStudy>, PhysicsError>
{
    Ok(vec![
        named("reference", BASELINE, |_| Ok(()))?,
        // The filter rejection S is the selectivity plus the 8 dB of the C/I.
        receiver("S = 78 dB (base station selectivity)", 70.0, -37.0)?,
        receiver("S = 63 dB (extreme conditions)", 55.0, -37.0)?,
        land_mobile("EN 300 113 blocking, S = 78 dB", 70.0)?,
        land_mobile("EN 300 113 blocking, S = 92 dB", 84.0)?,
        exponent("gamma 3.7", 3.7)?,
        exponent("gamma 6.5", 6.5)?,
        mask_case_4()?,
        attenuated("pattern -1.8 dB (azimuth 100)", 1.8)?,
        receiver("TBR 7 blocking (ERMES pager)", 60.0, -38.0)?,
        receiver("blocking derated 13 dB (OFDM peaks)", 60.0, -50.0)?,
        required("required C/I 0 dB", 0.0)?,
    ])
}

/// Returns the reference case with the mask of case 4 of EN 302 077 clause
/// 4.2.5.2, table 5, medium power column.
///
/// # Errors
///
/// None in practice: the constructors accept each value.
pub fn mask_case_4() -> Result<NamedStudy, PhysicsError>
{
    masked(named("mask case 4", BASELINE, |_| Ok(()))?, MASK_4, &POINTS_4)
}

/// Returns the reference case followed by the mitigations, alone then combined.
///
/// # Errors
///
/// None in practice: the constructors accept each value.
pub fn mitigations() -> Result<Vec<NamedStudy>, PhysicsError>
{
    let mut quieter = second_receiver("EN 300 113 blocking, 250 W")?;
    quieter.study.dab.conducted = Dbm::from_watts(250.0)?;
    Ok(vec![
        named("reference", BASELINE, |_| Ok(()))?,
        mask_case_3()?,
        mask_case_4()?,
        second_receiver("EN 300 113 blocking")?,
        separated("POCSAG site at 2.1 km", 2100.0)?,
        powered("DAB+ at 250 W", 250.0)?,
        centred("DAB+ block 5B", 176.64e6)?,
        masked(second_receiver("EN 300 113 blocking, mask case 4")?, MASK_4, &POINTS_4)?,
        quieter,
    ])
}

/// Returns the reference case with the mask of case 3 of EN 302 077 clause
/// 4.2.5.2, table 4, medium power column.
fn mask_case_3() -> Result<NamedStudy, PhysicsError>
{
    let points = [(0.77e6, 26.0), (0.97e6, 71.0), (2.2e6, 126.0), (3e6, 126.0)];
    masked(named("mask case 3", BASELINE, |_| Ok(()))?, "EN 302 077 case 3", &points)
}

/// Returns the inputs of the course case study: a required C/I of 0 dB and the
/// mask level that slide 11 rounds to 72.5 dB at the POCSAG offset.
///
/// # Errors
///
/// None in practice: the constructors accept each value.
pub fn case_study() -> Result<NamedStudy, PhysicsError>
{
    let points = [(0.77e6, 72.5), (3e6, 72.5)];
    masked(required("case study", 0.0)?, "level rounded on slide 11", &points)
}

#[cfg(test)]
mod tests
{
    use physics::Model;

    use super::*;

    #[test]
    fn each_study_names_its_mask()
    {
        assert_eq!(reference().unwrap().mask, "EN 302 077 case 1");
        assert_eq!(mask_case_4().unwrap().mask, "EN 302 077 case 4");
        assert_eq!(case_study().unwrap().mask, "level rounded on slide 11");
        let masks: Vec<_> = mitigations().unwrap().iter().map(|named| named.mask).collect();
        let (one, three, four) = ("EN 302 077 case 1", "EN 302 077 case 3", "EN 302 077 case 4");
        assert_eq!(masks, [one, three, four, one, one, one, one, four, one]);
    }

    #[test]
    fn block_5b_leaves_the_blocking_test_range()
    {
        for NamedStudy { name, study, .. } in mitigations().unwrap()
        {
            let model = Model::new(&study).unwrap();
            let extrapolated = model.emissions().blocking_extrapolated;
            assert_eq!(extrapolated, name == "DAB+ block 5B", "{name}");
        }
    }

    #[test]
    fn the_blocking_level_of_en_300_113_keeps_its_test_range()
    {
        let variants = sensitivity().unwrap();
        let blocking = defaults::en_300_113_blocking().unwrap();
        let named = |name| variants.iter().find(|named| named.name == name).unwrap();
        assert_eq!(named("EN 300 113 blocking, S = 78 dB").study.receiver.blocking, blocking);
        assert_eq!(named("EN 300 113 blocking, S = 92 dB").study.receiver.blocking, blocking);
        assert_eq!(receivers().unwrap()[1].study.receiver.blocking, blocking);
    }
}
