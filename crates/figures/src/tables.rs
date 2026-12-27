//! CSV tables. A column has the name and the rounding of its counterpart in
//! the output of `tools/oracle/case_study.py`.

use physics::{Assessment, Case, Contour, Dbm, Limit, Metres, PhysicsError, Position, Reach};
use physics::Side;

use crate::entry::{Entry, distance, reach};
use crate::map::ExclusionMap;
use crate::notes::{Rule, joined, mechanism, point_flags, study_flags};

/// Points of a curve table: the distances of the oracle.
const CURVE_POINTS: u16 = 161;

/// Value of a cell.
enum Cell
{
    /// Number, left empty when the quantity does not exist.
    Number(Option<f64>),
    /// Distance of a contour, or the reason why it does not exist.
    Distance(Limit),
    /// Text.
    Text(&'static str),
}

/// Quotes a field that holds a separator.
fn field(text: &str) -> String
{
    if text.contains([',', '"', '\n'])
    {
        format!("\"{}\"", text.replace('"', "\"\""))
    }
    else
    {
        text.to_owned()
    }
}

/// Returns the name of a study. An apostrophe keeps a spreadsheet from running
/// a name that looks like a formula.
fn label(name: &str) -> String
{
    let formula = name.trim_start().starts_with(['=', '+', '-', '@']);
    if formula { format!("'{name}") } else { name.to_owned() }
}

/// Appends a line to a table.
fn push_row<'a>(fields: impl IntoIterator<Item = &'a str>, out: &mut String)
{
    let fields: Vec<_> = fields.into_iter().map(field).collect();
    out.push_str(&fields.join(","));
    out.push('\n');
}

/// Returns the columns of a study, in the order of the table. `noise` adds those
/// of the I/N criterion.
fn columns(entry: &Entry, noise: bool) -> Result<Vec<(&'static str, Cell)>, PhysicsError>
{
    let Entry { study, model, .. } = entry;
    let terms = model.emissions();
    let protection = model.protection();
    let (near, far) = (protection.interference.towards, protection.interference.away);
    let edge = distance(protection.edge);
    let one_km = model.on_axis(Side::Away, Metres::new(1e3)?, Case::Geometry);
    // The radiated terms include the pattern attenuation of the line of sites.
    let attenuation = study.dab.axis_attenuation + study.dab.vertical_attenuation;
    let radiated = |eirp: Dbm| Cell::Number(Some((eirp - attenuation).value()));
    let known = |value: f64| Cell::Number(Some(value));
    let wanted = |side, distance: Option<f64>| -> Result<Cell, PhysicsError>
    {
        let distance = distance.map(Metres::new).transpose()?;
        let point = distance.map(|x| model.on_axis(side, x, Case::Geometry).wanted.value());
        Ok(Cell::Number(point))
    };
    let tower = Position::new(0.0, 0.0)?;
    let pocsag = Position::new(study.separation.value(), 0.0)?;
    let extent = |limit: Limit| match limit.contour
    {
        Contour::NoExclusion => Metres::MIN.value(),
        Contour::At(distance) => distance.value(),
        Contour::BeyondRange => Metres::MAX.value(),
    };
    let farthest = extent(far).max(extent(protection.blocking));
    let last = model.on_axis(Side::Away, Metres::new(farthest)?, Case::Geometry);
    let mut columns = vec![
        ("p_cond_dbm", known(study.dab.conducted.value())),
        ("eirp_dbm", radiated(terms.eirp)),
        ("blk_dbm", known(study.receiver.blocking.level.value())),
        ("s_db", known(terms.rejection.value())),
        ("gamma", known(study.propagation.exponent())),
        ("ratio_db", known(study.criterion.ratio.value())),
        ("oob_eirp_dbm", radiated(terms.unwanted)),
        ("sel_eirp_dbm", radiated(terms.selectivity)),
        ("tot_eirp_dbm", radiated(terms.interference)),
        ("oob_minus_sel_db", known((terms.unwanted - terms.selectivity).value())),
        ("acir_db", known(terms.acir.value())),
        ("i_oob_1km_dbm", known(one_km.unwanted.value())),
        ("i_sel_1km_dbm", known(one_km.selectivity.value())),
        ("p_dab_1km_dbm", known(one_km.dab.value())),
        ("oob_near_m", Cell::Distance(protection.unwanted.towards)),
        ("oob_far_m", Cell::Distance(protection.unwanted.away)),
        ("ci_near_m", Cell::Distance(near)),
        ("ci_far_m", Cell::Distance(far)),
        ("blk_m", Cell::Distance(protection.blocking)),
        ("edge_ci_m", Cell::Distance(protection.edge)),
        ("c_cross_dbm", Cell::Number(model.crossover().map(Dbm::value))),
        ("limit_near", Cell::Text(mechanism(protection.limiting(Reach::Towards)))),
        ("limit_far", Cell::Text(mechanism(protection.limiting(Reach::Away)))),
        ("limit_edge_c", Cell::Text(mechanism(protection.limiting(Reach::Edge)))),
        ("c_near_dbm", wanted(Side::Towards, distance(near))?),
        ("c_far_dbm", wanted(Side::Away, distance(far))?),
        ("c_at_tower_dbm", known(model.on_map(tower, pocsag, Case::Geometry).wanted.value())),
        ("c_min_within_edge_dbm", wanted(Side::Away, edge)?),
        ("coverage", Cell::Text(match last.domain.below_sensitivity
        {
            true => "wanted signal below sensitivity",
            false => "yes",
        })),
    ];
    if noise
    {
        let limit = model.noise();
        columns.extend([
            ("criterion", Cell::Text(Rule::new(entry).ratio)),
            ("noise_dbm", Cell::Number(limit.map(|noise| noise.level.value()))),
            ("i_limit_dbm", Cell::Number(limit.map(|noise| noise.limit.value()))),
        ]);
    }
    Ok(columns)
}

/// Returns one line per study: link budget, distances and limiting mechanisms.
///
/// A distance without crossing holds the reason, as text. If a study uses the I/N
/// criterion, three more columns name the criterion of each study. The `ci_`
/// and `edge_` distances then follow it.
///
/// # Errors
///
/// Rejects a separation that the map does not accept.
pub fn studies(entries: &[Entry]) -> Result<String, PhysicsError>
{
    let mut out = String::new();
    let noise = entries.iter().any(|entry| entry.model.noise().is_some());
    for (index, entry) in entries.iter().enumerate()
    {
        let columns = columns(entry, noise)?;
        if index == 0
        {
            push_row(["case"].into_iter().chain(columns.iter().map(|(name, _)| *name)), &mut out);
        }
        let values: Vec<_> = columns.iter().map(|(_, cell)| match cell
        {
            Cell::Number(Some(value)) => format!("{value:.2}"),
            Cell::Number(None) => String::new(),
            Cell::Distance(limit) => match distance(*limit)
            {
                Some(value) => format!("{value:.2}"),
                None => reach(*limit),
            },
            Cell::Text(text) => (*text).to_owned(),
        }).collect();
        let values = values.iter().map(String::as_str);
        push_row([label(&entry.name).as_str()].into_iter().chain(values), &mut out);
    }
    Ok(out)
}

/// Returns the validity flags of each study and of each of its distances. If a
/// study uses the I/N criterion, one more column names the criterion.
#[must_use]
pub fn validity(entries: &[Entry]) -> String
{
    let noise = entries.iter().any(|entry| entry.model.noise().is_some());
    let mut out = String::new();
    push_row(["case", "scope", "flags"].into_iter().chain(noise.then_some("criterion")), &mut out);
    for entry in entries
    {
        let protection = entry.model.protection();
        let limits =
        [
            ("oob_near_m", protection.unwanted.towards),
            ("oob_far_m", protection.unwanted.away),
            ("ci_near_m", protection.interference.towards),
            ("ci_far_m", protection.interference.away),
            ("blk_m", protection.blocking),
            ("edge_ci_m", protection.edge),
        ];
        let study = joined(&study_flags(entry.model.emissions()));
        let rule = noise.then_some(Rule::new(entry).ratio);
        let name = label(&entry.name);
        let row = [name.as_str(), "whole study", &study];
        push_row(row.into_iter().chain(rule), &mut out);
        for (scope, limit) in limits
        {
            let flags = match distance(limit)
            {
                Some(_) => joined(&point_flags(limit.domain)),
                None => reach(limit),
            };
            let row = [name.as_str(), scope, &flags];
            push_row(row.into_iter().chain(rule), &mut out);
        }
    }
    out
}

/// Returns the levels between the two sites, from 100 m to 4 km, 100 points a
/// decade. The table stops 100 m before the POCSAG transmitter.
///
/// # Errors
///
/// None in practice: the distances stay in the accepted range.
pub fn curve(entry: &Entry) -> Result<String, PhysicsError>
{
    let last = entry.study.separation.value() - 100.0;
    let mut out = String::from("x_m,c_dbm,i_oob_dbm,i_sel_dbm,p_dab_dbm,ci_db\n");
    let distances = (0..CURVE_POINTS).map(|index| 100.0 * 10.0_f64.powf(f64::from(index) / 100.0));
    for x in distances.take_while(|x| *x <= last)
    {
        let point: Assessment =
            entry.model.on_axis(Side::Towards, Metres::new(x)?, Case::Geometry);
        let values =
        [
            x,
            point.wanted.value(),
            point.unwanted.value(),
            point.selectivity.value(),
            point.dab.value(),
            point.ratio.value(),
        ]
        .map(|value| format!("{value:.2}"));
        push_row(values.iter().map(String::as_str), &mut out);
    }
    Ok(out)
}

/// Returns the values that check the tool against the course case study.
///
/// `slides` holds the inputs of the case study and `mask_case_4` the reference
/// case with the other mask.
///
/// # Errors
///
/// Rejects a channel that leaves the mask.
pub fn reference
(
    reference: &Entry,
    slides: &Entry,
    mask_case_4: &Entry,
) -> Result<String, PhysicsError>
{
    let Entry { study, model, .. } = reference;
    let terms = model.emissions();
    let contour = slides.model.protection().unwanted;
    let d0 = Metres::new(100.0)?;
    let point = slides.model.on_axis(Side::Towards, d0, Case::Geometry);
    let conducted = study.dab.conducted;
    let in_channel =
        study.dab.mask.integrated_level(terms.offset, study.pocsag.bandwidth, conducted)?;
    let sensitivity = slides
        .model
        .level_contour(slides.model.emissions().unwanted, study.receiver.sensitivity);
    let sensitivity = match sensitivity
    {
        Contour::At(distance) => Some(distance.value()),
        Contour::NoExclusion | Contour::BeyondRange => None,
    };
    let one_km = Metres::new(1e3)?;
    let loss = study.propagation;
    let mask = terms.mask_level - conducted;
    let other_mask = mask_case_4.model.emissions().mask_level - mask_case_4.study.dab.conducted;
    let rows =
    [
        ("wavelength at 173.925 MHz", Some(loss.wavelength()), "m"),
        ("loss at 100 m", Some(loss.loss(d0).value()), "dB"),
        (
            "slide 11 in-band EIRP recomputed",
            Some(slides.model.emissions().unwanted.value()),
            "dBm",
        ),
        ("in-band EIRP, unrounded mask", Some(terms.unwanted.value()), "dBm"),
        ("ACLR in 25 kHz, centre value", Some(terms.aclr.value()), "dB"),
        ("ACLR in 25 kHz, integrated", Some((conducted - in_channel).value()), "dB"),
        ("I at 100 m", Some(point.unwanted.value()), "dBm"),
        ("C at x = 100 m", Some(point.wanted.value()), "dBm"),
        ("C/I = 0 dB near side", distance(contour.towards), "m"),
        ("C/I = 0 dB far side", distance(contour.away), "m"),
        ("I = -111 dBm", sensitivity, "m"),
        ("free space loss at 1 km", Some(loss.free_space().loss(one_km).value()), "dB"),
        ("log-distance loss at 1 km", Some(loss.loss(one_km).value()), "dB"),
        ("mask case 4 at offset", Some(other_mask.value()), "dBc"),
        ("mask case 1 at offset", Some(mask.value()), "dBc"),
        ("mask case 4 below case 1 at offset", Some((mask - other_mask).value()), "dB"),
    ];
    let mut out = String::from("quantity,value,unit\n");
    for (quantity, value, unit) in rows
    {
        let value = value.map(|value| format!("{value:.4}")).unwrap_or_default();
        push_row([quantity, &value, unit], &mut out);
    }
    Ok(out)
}

/// Returns the exclusion areas of maps, in square kilometres.
///
/// The place of the grid moves the second decimal of an area, so the table
/// keeps one.
///
/// The cells stay empty for an area that the map cuts. If a study uses the I/N
/// criterion, one more column names the criterion that `ci_fails_km2` follows.
#[must_use]
pub fn areas(maps: &[ExclusionMap]) -> String
{
    let noise = maps.iter().any(ExclusionMap::uses_noise);
    let header =
    [
        "case", "wanted", "excluded_km2", "blocking_limits_km2", "emissions_limit_km2",
        "blocking_fails_km2", "ci_fails_km2", "selectivity_limits_km2",
    ];
    let mut out = String::new();
    push_row(header.into_iter().chain(noise.then_some("criterion")), &mut out);
    for map in maps
    {
        let areas = map.areas();
        let values =
        [
            areas.excluded, areas.blocking_limits, areas.emissions_limit, areas.blocking_fails,
            areas.interference_fails, areas.selectivity_limits,
        ]
        .map(|area| if map.is_cut() { String::new() } else { format!("{area:.1}") });
        let rule = if map.uses_noise() { "I/N" } else { "C/I" };
        let wanted = match map.case()
        {
            _ if map.uses_noise() => "any",
            Case::Geometry => "A",
            Case::Edge => "B",
        };
        let cells = values.iter().map(String::as_str);
        let name = label(map.name());
        let row = [name.as_str(), wanted].into_iter().chain(cells);
        push_row(row.chain(noise.then_some(rule)), &mut out);
    }
    out
}

#[cfg(test)]
mod tests
{
    use super::*;
    use physics::{Db, NoiseLimit, defaults};

    #[test]
    fn a_name_is_never_a_formula()
    {
        assert_eq!(label("=HYPERLINK(1)"), "'=HYPERLINK(1)");
        assert_eq!(label(" @x"), "' @x");
        assert_eq!(label("S1 = reference"), "S1 = reference");
    }

    #[test]
    fn a_noise_limit_adds_its_columns()
    {
        let mut study = defaults::reference().unwrap();
        let plain = Entry::new("a", "b", "c", study.clone()).unwrap();
        let (figure, ratio) = (Db::new(9.0).unwrap(), Db::new(-6.0).unwrap());
        study.criterion.noise = Some(NoiseLimit { figure, ratio });
        let limited = Entry::new("n", "b", "c", study).unwrap();
        let (dab, pocsag) = (defaults::dab_site().unwrap(), defaults::pocsag_site().unwrap());
        let map = ExclusionMap::new(&limited, Case::Edge, dab, pocsag, crate::METZ).unwrap();
        let areas = areas(&[map]);
        assert!(areas.lines().next().unwrap().ends_with(",criterion"));
        assert!(areas.lines().nth(1).unwrap().starts_with("n,any,"), "{areas}");
        assert!(areas.ends_with(",I/N\n"));
        let flags = validity(&[plain.clone(), limited.clone()]);
        assert!(flags.starts_with("case,scope,flags,criterion\n"));
        assert_eq!(flags.lines().filter(|line| line.ends_with(",C/I")).count(), 7);
        assert_eq!(flags.lines().filter(|line| line.ends_with(",I/N")).count(), 7);
        let without = studies(std::slice::from_ref(&plain)).unwrap();
        assert!(!without.contains("noise"));
        let table = studies(&[plain, limited]).unwrap();
        let lines: Vec<_> = table.lines().collect();
        assert!(lines[0].ends_with(",coverage,criterion,noise_dbm,i_limit_dbm"));
        assert!(lines[1].ends_with(",yes,C/I,,"));
        assert!(lines[2].ends_with(",I/N,-121.02,-127.02"), "{}", lines[2]);
    }

    #[test]
    fn quotes_a_field_with_a_separator()
    {
        let mut out = String::new();
        push_row(["a", "b, c", "d \"e\""], &mut out);
        assert_eq!(out, "a,\"b, c\",\"d \"\"e\"\"\"\n");
    }
}
