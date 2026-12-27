//! Texts that state the assumptions and the validity flags of a figure.

use physics::{Domain, Emissions, Limit, Mechanism};

use crate::entry::{Entry, distance, reach};

/// Formats a number with at most `digits` decimals and no trailing zero.
#[must_use]
pub fn number(value: f64, digits: usize) -> String
{
    let text = format!("{value:.digits$}");
    let text = match text.contains('.')
    {
        true => text.trim_end_matches('0').trim_end_matches('.'),
        false => &text,
    };
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

/// Returns the name of a mechanism.
#[must_use]
pub fn mechanism(mechanism: Option<Mechanism>) -> &'static str
{
    match mechanism
    {
        Some(Mechanism::Blocking) => "blocking",
        Some(Mechanism::UnwantedEmissions) => "unwanted emissions",
        Some(Mechanism::Selectivity) => "selectivity",
        None => "none",
    }
}

/// Texts of the criterion on the interference.
pub(crate) struct Rule
{
    /// Ratio that the criterion limits: `C/I` or `I/N`.
    pub(crate) ratio: &'static str,
    /// Value of the limit in dB, as text.
    pub(crate) limit: String,
}

impl Rule
{
    /// Reads the selected criterion of a study.
    pub(crate) fn new(entry: &Entry) -> Self
    {
        let criterion = entry.study.criterion;
        let (ratio, limit) = match criterion.noise
        {
            Some(noise) => ("I/N", noise.ratio),
            None => ("C/I", criterion.ratio),
        };
        Self { ratio, limit: number(limit.value(), 2) }
    }

    /// Returns the limit as an equality.
    pub(crate) fn equality(&self) -> String
    {
        format!("{} = {} dB", self.ratio, self.limit)
    }
}

/// Describes the I/N criterion, if the study uses it.
pub(crate) fn noise(entry: &Entry) -> Option<String>
{
    let limit = entry.study.criterion.noise?;
    let noise = entry.model.noise()?;
    Some(format!(
        "Criterion: I/N of {} dB or less, for any C. Noise {} dBm in {} kHz, with a noise figure \
         of {} dB. The user gave both values, no source supports them.",
        number(limit.ratio.value(), 2),
        number(noise.level.value(), 2),
        number(entry.study.pocsag.bandwidth.value() / 1e3, 1),
        number(limit.figure.value(), 2),
    ))
}

/// Describes the filter rejection.
pub(crate) fn rejection(entry: &Entry) -> String
{
    let rejection = number(entry.model.emissions().rejection.value(), 2);
    let curve = &entry.study.receiver.selectivity;
    let last = curve.points().last().map_or(0.0, |(offset, _)| offset);
    match curve.points().count()
    {
        1 => format!("S = {rejection} dB, flat over the block (assumption)"),
        count => format!(
            "S = {rejection} dB over the block, from a curve of {count} points whose last value \
             holds beyond {} kHz (assumption)",
            number(last / 1e3, 1),
        ),
    }
}

/// Describes the DAB+ transmitter.
pub(crate) fn transmitter(entry: &Entry) -> String
{
    let watts = 10.0_f64.powf((entry.study.dab.conducted.value() - 30.0) / 10.0);
    format!(
        "DAB+ transmitter: {} W conducted, net gain {} dBi, EIRP {} dBm. \
         Unwanted emissions at the limit of the mask ({}), not measured.",
        number(watts, 3),
        number(entry.study.dab.gain.value(), 2),
        number(entry.model.emissions().eirp.value(), 2),
        entry.mask,
    )
}

/// Describes the POCSAG transmitter and the receive antenna.
pub(crate) fn wanted(entry: &Entry) -> String
{
    let pocsag = &entry.study.pocsag;
    let watts = 10.0_f64.powf((pocsag.power.value() - 30.0) / 10.0);
    let gain = entry.study.receiver.gain.value();
    format!(
        "POCSAG transmitter: {} W, gain {} dBi, EIRP {} dBm. Receive antenna {} dBi, {}.",
        number(watts, 1),
        number(pocsag.gain.value(), 2),
        number(entry.model.wanted_eirp().value(), 2),
        number(gain, 2),
        if gain == 0.0 { "no loss (assumption)" } else { "losses included" },
    )
}

/// Describes the receiver.
pub(crate) fn receiver(entry: &Entry) -> String
{
    format!(
        "Receiver: {}. Filter rejection {}. \
         Blocking level {} dBm, absolute for any wanted level (assumption).",
        entry.receiver,
        rejection(entry),
        number(entry.study.receiver.blocking.level.value(), 2),
    )
}

/// Describes the frequencies and the sensitivity.
pub(crate) fn channels(entry: &Entry) -> String
{
    let (dab, pocsag) = (&entry.study.dab, &entry.study.pocsag);
    format!(
        "DAB+ block of {} MHz at {} MHz. POCSAG channel of {} kHz at {} MHz. Sensitivity {} dBm.",
        number(dab.bandwidth.value() / 1e6, 4),
        number(dab.centre.value() / 1e6, 4),
        number(pocsag.bandwidth.value() / 1e3, 2),
        number(pocsag.frequency.value() / 1e6, 4),
        number(entry.study.receiver.sensitivity.value(), 2),
    )
}

/// Describes the path loss.
pub(crate) fn path(entry: &Entry) -> String
{
    let propagation = entry.study.propagation;
    format!(
        "Path loss: log-distance, d0 = {} m, gamma = {}, for both links. \
         No terrain, no fading.",
        number(propagation.reference().value(), 0),
        number(propagation.exponent(), 2),
    )
}

/// Describes the geometry of the distance curves.
pub(crate) fn line_of_sites(entry: &Entry) -> String
{
    let study = &entry.study;
    let attenuation =
        study.dab.axis_attenuation.value() + study.dab.vertical_attenuation.value();
    format!(
        "Geometry: receiver on the line of the two sites, {} km apart. \
         DAB+ antenna pattern attenuation {} dB.",
        number(study.separation.value() / 1e3, 2),
        number(attenuation, 1),
    )
}

/// Returns the flags that concern the whole study.
#[must_use]
pub fn study_flags(emissions: &Emissions) -> Vec<&'static str>
{
    let flags =
    [
        (
            emissions.rejection_extrapolated,
            "block starts before the selectivity curve or inside the channel",
        ),
        (emissions.blocking_extrapolated, "offset outside the blocking test range"),
        (emissions.mask_reading_coarse, "mask read at the channel centre only, error above 0.1 dB"),
    ];
    flags.into_iter().filter(|(raised, _)| *raised).map(|(_, text)| text).collect()
}

/// Returns the flags that concern a point.
#[must_use]
pub fn point_flags(domain: Domain) -> Vec<&'static str>
{
    let flags =
    [
        (domain.dab_too_close, "closer than d0 to the DAB+ transmitter"),
        (domain.pocsag_too_close, "closer than d0 to the POCSAG transmitter"),
        (domain.below_sensitivity, "wanted signal below sensitivity without DAB+"),
    ];
    flags.into_iter().filter(|(raised, _)| *raised).map(|(_, text)| text).collect()
}

/// Joins flags for a table or a note.
pub(crate) fn joined(flags: &[&str]) -> String
{
    if flags.is_empty() { "none".to_owned() } else { flags.join(" + ") }
}

/// Describes the flags of a study and of the limits that a figure shows.
/// `range` holds the distances of the curves, if the figure has some.
pub(crate) fn validity
(
    entry: &Entry,
    limits: &[(&str, Limit)],
    range: Option<(f64, f64)>,
) -> Vec<String>
{
    let mut lines = vec![study_validity(entry)];
    lines.extend(limit_validity(limits, range));
    lines
}

/// Describes the flags of limits, and the limits that have no mark.
pub(crate) fn limit_validity(limits: &[(&str, Limit)], range: Option<(f64, f64)>) -> Vec<String>
{
    let mut lines = Vec::new();
    let mut flagged = false;
    for (label, limit) in limits
    {
        let Some(place) = distance(*limit) else
        {
            lines.push(format!("No value for {label}: {}.", reach(*limit)));
            continue;
        };
        if range.is_some_and(|(first, last)| !(first..=last).contains(&place))
        {
            lines.push(format!("Not drawn, out of the plot: {label}, {}.", reach(*limit)));
        }
        if !limit.domain.is_valid()
        {
            flagged = true;
            lines.push(format!("Flags at {label}: {}.", joined(&point_flags(limit.domain))));
        }
    }
    if !flagged && limits.iter().any(|(_, limit)| distance(*limit).is_some())
    {
        lines.push("Flags at the stated distances: none.".to_owned());
    }
    lines
}

/// Describes the flags that concern the whole study.
pub(crate) fn study_validity(entry: &Entry) -> String
{
    format!(
        "Flags of the whole study (selectivity spacing, blocking test range, mask reading): {}.",
        joined(&study_flags(entry.model.emissions())),
    )
}

#[cfg(test)]
mod tests
{
    use super::*;
    use physics::{Hertz, defaults};

    #[test]
    fn numbers_lose_their_trailing_zeros()
    {
        let cases = [(69.15, 2, "69.15"), (100.0, 0, "100"), (4.0, 2, "4"), (-0.001, 2, "0")];
        for (value, digits, text) in cases
        {
            assert_eq!(number(value, digits), text);
        }
    }

    #[test]
    fn a_raised_flag_reaches_the_text()
    {
        let mut study = defaults::reference().unwrap();
        study.receiver.blocking.nearest = Hertz::new(1.05e6).unwrap();
        let entry = Entry::new("a", "b", "c", study).unwrap();
        assert!(study_validity(&entry).contains("offset outside the blocking test range"));
        let reference = Entry::new("a", "b", "c", defaults::reference().unwrap()).unwrap();
        assert!(study_validity(&reference).ends_with(": none."));
    }

    #[test]
    fn a_limit_out_of_domain_reaches_the_text()
    {
        let mut study = defaults::reference().unwrap();
        study.receiver.blocking.level = physics::Dbm::new(20.0).unwrap();
        let entry = Entry::new("a", "b", "c", study).unwrap();
        let blocking = entry.model.protection().blocking;
        let lines = validity(&entry, &[("the blocking distance", blocking)], None);
        assert!(lines[1].starts_with("Flags at the blocking distance: closer than d0"));
    }

    #[test]
    fn a_missing_limit_has_no_flag()
    {
        let mut study = defaults::reference().unwrap();
        study.pocsag.power = physics::Dbm::new(-30.0).unwrap();
        let entry = Entry::new("a", "b", "c", study).unwrap();
        let away = entry.model.protection().interference.away;
        let lines = limit_validity(&[("the far distance", away)], Some((100.0, 4100.0)));
        assert_eq!(lines, ["No value for the far distance: beyond the search range."]);
    }
}
