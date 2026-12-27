//! Course case study (Y. Ziade, slides 6 to 13), tolerance 0.1 dB and 1 m.
//!
//! `docs/VERIFICATION.md` gives the reference values and explains the error of
//! slide 11: the in-band EIRP is +4.61 dBm, the value that slide 13 plots.

// `clippy.toml` accepts `unwrap` in test functions, not in their helpers.
#![allow(clippy::unwrap_used, clippy::panic)]

use physics::defaults;
use physics::{Case, Contour, Criterion, Db, Dbm, EmissionMask, Hertz, Metres, Model, Side, Study};

/// Asserts that `got` lies within `tolerance` of `want`.
fn close(got: f64, want: f64, tolerance: f64)
{
    assert!((got - want).abs() <= tolerance, "got {got}, want {want}");
}

/// Returns the distance of a contour that exists.
fn distance(contour: Contour) -> f64
{
    match contour
    {
        Contour::At(distance) => distance.value(),
        other => panic!("no crossing: {other:?}"),
    }
}

/// Default inputs with the criterion of slide 13, C/I = 0 dB.
fn slide_13() -> Study
{
    let study = defaults::reference().unwrap();
    Study
    {
        criterion: Criterion { ratio: Db::new(0.0).unwrap(), ..study.criterion },
        ..study
    }
}

/// Inputs of slide 11: the mask level at the POCSAG offset, rounded to 72.5 dB.
fn slide_11() -> Study
{
    let mut study = slide_13();
    let level = Db::new(72.5).unwrap();
    let points = [0.77e6, 3.0e6].map(|offset| (Hertz::new(offset).unwrap(), level));
    study.dab.mask = EmissionMask::new(Hertz::new(4e3).unwrap(), &points, None).unwrap();
    study
}

/// Returns the distance where the unwanted emissions reach the sensitivity.
fn sensitivity_distance(study: &Study) -> f64
{
    let model = Model::new(study).unwrap();
    distance(model.level_contour(model.emissions().unwanted, study.receiver.sensitivity))
}

#[test]
fn the_link_budget_matches_slides_11_to_13()
{
    for study in [slide_11(), slide_13()]
    {
        let model = Model::new(&study).unwrap();
        close(study.propagation.wavelength(), 1.7237, 1e-4);
        close(study.propagation.loss(Metres::new(100.0).unwrap()).value(), 57.26, 0.1);
        close(model.wanted_eirp().value(), 45.15, 0.1);
        close(model.emissions().eirp.value(), 69.15, 1e-9);
        close(model.emissions().unwanted.value(), 4.61, 0.1);

        let point = model.on_axis(Side::Towards, Metres::new(100.0).unwrap(), Case::Geometry);
        close(point.unwanted.value(), -52.6, 0.1);
        close(point.wanted.value(), -76.6, 0.1);

        let one_km = model.on_axis(Side::Towards, Metres::new(1000.0).unwrap(), Case::Geometry);
        close(one_km.dab.value(), -28.11, 0.1);
    }
}

#[test]
fn the_ratio_crosses_0_db_at_371_m()
{
    for study in [slide_11(), slide_13()]
    {
        let protection = Model::new(&study).unwrap().protection();
        close(distance(protection.unwanted.towards.contour), 371.0, 1.0);
    }
}

#[test]
fn the_unwanted_emissions_reach_the_sensitivity_at_2876_m()
{
    assert_eq!(slide_11().receiver.sensitivity, Dbm::new(-111.0).unwrap());
    close(sensitivity_distance(&slide_11()), 2876.4, 1.0);
}

#[test]
fn the_unrounded_mask_moves_the_sensitivity_distance_by_3_m()
{
    // 0.02 dB of mask level at gamma = 4, see `docs/VERIFICATION.md`.
    close(sensitivity_distance(&slide_13()) - sensitivity_distance(&slide_11()), 3.2, 0.1);
}
