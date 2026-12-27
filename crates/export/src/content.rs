//! Content of the exported files.

use figures::{Entry, ExclusionMap, FigureError, METZ, Palette, Style, tables};
use physics::{Case, PhysicsError, defaults};
use scenarios::cases::{self, NamedStudy};

/// Image that the maps refer to.
pub(crate) const BACKGROUND: &[u8] = include_bytes!("../../web/assets/basemap/plan.jpg");

/// Name and text of a file.
type File = (&'static str, String);

/// Prepares a study for the figures.
fn entry(named: NamedStudy) -> Result<Entry, PhysicsError>
{
    Entry::new(named.name, named.receiver, named.mask, named.study)
}

/// Prepares several studies for the figures.
fn entries(named: impl IntoIterator<Item = NamedStudy>) -> Result<Vec<Entry>, PhysicsError>
{
    named.into_iter().map(entry).collect()
}

/// Evaluates a study on the map of Metz.
fn map(entry: &Entry, case: Case) -> Result<ExclusionMap<'_>, FigureError>
{
    ExclusionMap::new(entry, case, defaults::dab_site()?, defaults::pocsag_site()?, METZ)
}

/// Returns the tables.
pub(crate) fn tables() -> Result<Vec<File>, FigureError>
{
    let named = [cases::reference()?].into_iter().chain(cases::powers()?);
    let scenarios = entries(named.chain(cases::receivers()?))?;
    let sensitivity = entries(cases::sensitivity()?)?;
    let mitigations = entries(cases::mitigations()?)?;
    let reference = entry(cases::reference()?)?;
    let mut maps = Vec::with_capacity(2 * scenarios.len());
    for entry in &scenarios
    {
        for case in [Case::Geometry, Case::Edge]
        {
            // The area of 4 kW at the edge of coverage leaves the image.
            maps.push(map(entry, case)?.widened()?);
        }
    }
    let slides = entry(cases::case_study()?)?;
    let mask_case_4 = entry(cases::mask_case_4()?)?;
    Ok(vec![
        ("scenarios.csv", tables::studies(&scenarios)?),
        ("scenarios_validity.csv", tables::validity(&scenarios)),
        ("sensitivity.csv", tables::studies(&sensitivity)?),
        ("sensitivity_validity.csv", tables::validity(&sensitivity)),
        ("mitigations.csv", tables::studies(&mitigations)?),
        ("mitigations_validity.csv", tables::validity(&mitigations)),
        ("s1_curves.csv", tables::curve(&reference)?),
        ("reference.csv", tables::reference(&reference, &slides, &mask_case_4)?),
        ("map.csv", tables::areas(&maps)),
    ])
}

/// Returns the figures.
pub(crate) fn figures() -> Result<Vec<File>, FigureError>
{
    let reference = entry(cases::reference()?)?;
    let slides = entry(cases::case_study()?)?;
    let powers = entries(cases::powers()?)?;
    let [baseline, second] = cases::receivers()?;
    let second = entry(second)?;
    let receivers = [entry(baseline)?, second.clone()];
    Ok(vec![
        ("case_study.svg", figures::case_study(&slides)?),
        ("s1_spectrum.svg", figures::spectrum(&reference, Style::Report)?),
        ("s1_levels.svg", figures::levels(&reference, Style::Report)?),
        ("s1_ratio.svg", figures::ratios(&reference, Style::Report)?),
        ("s1_map.svg", map(&reference, Case::Geometry)?.draw()?),
        ("s1_map_edge.svg", map(&reference, Case::Edge)?.draw()?),
        (
            "s2_powers.svg",
            figures::comparison(
                "S2: protection distances for three DAB+ powers",
                Some("the conducted DAB+ power"),
                &powers,
                Palette::Ordered,
            )?,
        ),
        (
            "s3_receivers.svg",
            figures::comparison(
                "S3: protection distances for two receiver blocking levels",
                Some("the blocking level (-37 dBm, then -23 dBm)"),
                &receivers,
                Palette::Distinct,
            )?,
        ),
        ("s3_map.svg", map(&second, Case::Geometry)?.draw()?),
    ])
}
