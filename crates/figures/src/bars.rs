//! Comparison of the distances of several studies.

use physics::{Contour, Protection, Reach, Study};

use crate::entry::{Entry, distance, reach};
use crate::error::FigureError;
use crate::notes::{self, mechanism, number};
use crate::svg::{Anchor, Figure, INK, Item, Key, MUTED, WIDTH};

/// Left end of the bars.
const LEFT: f64 = 250.0;

/// Length of the longest bar.
const LENGTH: f64 = WIDTH - LEFT - 100.0;

/// Thickness of a bar.
const THICKNESS: f64 = 16.0;

/// Colours of a comparison.
#[derive(Clone, Copy, Debug)]
pub enum Palette
{
    /// The studies follow an order, from the lightest to the darkest.
    Ordered,
    /// The studies have no order.
    Distinct,
}

impl Palette
{
    /// Returns the colours, one per study.
    fn colours(self) -> [&'static str; 3]
    {
        match self
        {
            Self::Ordered => ["#84b9f3", "#257de0", "#0e3d7e"],
            Self::Distinct => ["#257de0", "#008a17", "#f47230"],
        }
    }
}

/// Checks that the studies share the inputs that the figure states once.
fn check_common(first: &Study, other: &Study) -> Result<(), FigureError>
{
    let shared =
    [
        (first.criterion == other.criterion, "protection criterion"),
        (first.pocsag == other.pocsag, "POCSAG transmitter"),
        (first.dab.centre == other.dab.centre, "DAB+ centre frequency"),
        (first.dab.bandwidth == other.dab.bandwidth, "DAB+ bandwidth"),
        (first.receiver.gain == other.receiver.gain, "receive antenna"),
        (first.receiver.sensitivity == other.receiver.sensitivity, "receiver sensitivity"),
        (first.propagation == other.propagation, "path loss"),
        (first.separation == other.separation, "distance between the sites"),
        (first.dab.mask == other.dab.mask, "emission mask"),
        (first.dab.axis_attenuation == other.dab.axis_attenuation, "horizontal pattern"),
        (first.dab.vertical_attenuation == other.dab.vertical_attenuation, "vertical pattern"),
    ];
    match shared.into_iter().find(|(same, _)| !same)
    {
        Some((_, input)) => Err(FigureError::MixedStudies(input)),
        None => Ok(()),
    }
}

/// Draws the distances of each study as bars, one group per criterion.
///
/// `varied` names what differs between the studies.
///
/// # Errors
///
/// Rejects an empty list, more than three studies, and studies that differ by
/// more than the DAB+ power and the receiver.
pub fn comparison
(
    title: &str,
    varied: &str,
    entries: &[Entry],
    palette: Palette,
) -> Result<String, FigureError>
{
    let colours = palette.colours();
    let common = entries.first().ok_or(FigureError::StudyCount(0))?;
    if entries.len() > colours.len()
    {
        return Err(FigureError::StudyCount(entries.len()));
    }
    for entry in entries
    {
        check_common(&common.study, &entry.study)?;
    }
    let mut figure = Figure::new(
        title,
        "Distance from the DAB+ transmitter to the point where each criterion starts to hold.",
    );
    let items: Vec<Item> = entries
        .iter()
        .zip(colours)
        .map(|(entry, colour)| (Key::Fill(1.0), colour, entry.name.as_str()))
        .collect();
    figure.legend(&items);

    let ratio = common.study.criterion.ratio.value();
    let edge = common.study.criterion.edge_wanted.value();
    let (ratio, edge) = (number(ratio, 1), number(edge, 1));
    let required = format!("C/I of {ratio} dB");
    let edge_case = format!("hypothetical C = {edge} dBm");
    let groups =
    [
        (required.as_str(), "C computed, POCSAG side"),
        (required.as_str(), "C computed, opposite side"),
        ("Blocking level", "any C, both sides"),
        (required.as_str(), edge_case.as_str()),
    ];
    let protections: Vec<_> = entries.iter().map(|entry| entry.model.protection()).collect();
    let limits = |index: usize| protections.iter().map(move |protection|
    {
        let ratio = protection.interference;
        [ratio.towards, ratio.away, protection.blocking, protection.edge][index]
    });
    let longest = (0..groups.len()).flat_map(limits).filter_map(distance).fold(1.0, f64::max);

    figure.y += 12.0;
    for (index, (criterion, condition)) in groups.iter().enumerate()
    {
        let top = figure.y;
        figure.text(LEFT - 12.0, top + 12.0, Anchor::End, INK, criterion);
        figure.text(LEFT - 12.0, top + 28.0, Anchor::End, MUTED, condition);
        for (limit, colour) in limits(index).zip(colours)
        {
            // A pale bar of full length stands for a distance beyond the range.
            let (length, opacity) = match limit.contour
            {
                Contour::At(x) => (LENGTH * x.value() / longest, 1.0),
                Contour::NoExclusion => (0.0, 1.0),
                Contour::BeyondRange => (LENGTH, 0.3),
            };
            bar(&mut figure, length, colour, opacity);
            let place = (LEFT + length + 6.0, figure.y + 12.0);
            figure.text(place.0, place.1, Anchor::Start, INK, &reach(limit));
            figure.y += THICKNESS + 2.0;
        }
        figure.y = figure.y.max(top + 34.0) + 14.0;
    }
    figure.y -= 10.0;

    let mut assumptions = vec![format!("Only {varied} changes between the studies.")];
    for entry in entries
    {
        let watts = 10.0_f64.powf((entry.study.dab.conducted.value() - 30.0) / 10.0);
        let emissions = entry.model.emissions();
        assumptions.push(format!(
            "{}: {} W conducted, EIRP {} dBm, S = {} dB, blocking level {} dBm. {}.",
            entry.name,
            number(watts, 0),
            number(emissions.eirp.value(), 2),
            number(emissions.rejection.value(), 1),
            number(entry.study.receiver.blocking.level.value(), 1),
            entry.receiver,
        ));
    }
    assumptions.push(format!(
        "C = {edge} dBm is imposed. It describes a pager at the edge of its coverage, not the \
         geometry of the two sites.",
    ));
    assumptions.push(format!(
        "Unwanted emissions at the limit of the mask ({}): relative to the power up to 1 kW, \
         absolute above. S flat over the block, blocking level absolute for any C (assumptions).",
        common.mask,
    ));
    assumptions.push(notes::wanted(common));
    assumptions.push(notes::path(common));
    assumptions.push(notes::line_of_sites(common));
    let mechanisms: Vec<_> = entries
        .iter()
        .zip(&protections)
        .map(|(entry, protection)|
        {
            let limiting = |reach| mechanism(protection.limiting(reach));
            format!(
                "{}: {} on the POCSAG side, {} on the opposite side, {} at C = {edge} dBm.",
                entry.name,
                limiting(Reach::Towards),
                limiting(Reach::Away),
                limiting(Reach::Edge),
            )
        })
        .collect();
    // The heading states the geometry, since the map applies the pattern.
    let dab = &common.study.dab;
    let attenuation = dab.axis_attenuation.value() + dab.vertical_attenuation.value();
    let heading = format!(
        "Limiting mechanism on the line of the two sites, antenna pattern attenuation {} dB",
        number(attenuation, 1),
    );
    figure.notes(&[
        (&heading, &mechanisms),
        ("Assumptions", &assumptions),
        ("Validity", &validity(entries, &protections)),
    ]);
    Ok(figure.finish())
}

/// Describes the flags of the studies, once if they share the same ones.
fn validity(entries: &[Entry], protections: &[Protection]) -> Vec<String>
{
    let mut lines: Vec<Vec<String>> = Vec::with_capacity(entries.len());
    for (entry, protection) in entries.iter().zip(protections)
    {
        let limits =
        [
            ("the POCSAG side distance", protection.interference.towards),
            ("the opposite side distance", protection.interference.away),
            ("the blocking distance", protection.blocking),
            ("the coverage edge distance", protection.edge),
        ];
        lines.push(notes::validity(entry, &limits, None));
    }
    if lines.windows(2).all(|pair| pair[0] == pair[1])
    {
        let first = lines.into_iter().next().unwrap_or_default();
        return first.into_iter().map(|line| format!("All studies. {line}")).collect();
    }
    let named = entries.iter().zip(lines);
    named.map(|(entry, lines)| format!("{}. {}", entry.name, lines.join(" "))).collect()
}

/// Draws a bar with a rounded end at the current ordinate.
fn bar(figure: &mut Figure, length: f64, colour: &str, opacity: f64)
{
    let radius = 4.0_f64.min(length);
    let y = figure.y;
    figure.push(&format!(
        "<path d=\"M{LEFT} {y:.1}h{:.1}a{radius:.1} {radius:.1} 0 0 1 {radius:.1} {radius:.1}\
         v{:.1}a{radius:.1} {radius:.1} 0 0 1 -{radius:.1} {radius:.1}H{LEFT}Z\" \
         fill=\"{colour}\" fill-opacity=\"{opacity}\"/>",
        length - radius,
        THICKNESS - 2.0 * radius,
    ));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use physics::{Db, defaults};

    fn draw(changes: &[fn(&mut Study)]) -> Result<String, FigureError>
    {
        let entries: Vec<_> = changes.iter().map(|change|
        {
            let mut study = defaults::reference().unwrap();
            change(&mut study);
            Entry::new("a", "b", "c", study).unwrap()
        }).collect();
        comparison("t", "v", &entries, Palette::Ordered)
    }

    #[test]
    fn rejects_studies_that_the_labels_would_misname()
    {
        let same: fn(&mut Study) = |_| ();
        let ratio: fn(&mut Study) = |study| study.criterion.ratio = Db::new(12.0).unwrap();
        let error = draw(&[|_| (), ratio]).unwrap_err();
        assert_eq!(error, FigureError::MixedStudies("protection criterion"));
        assert_eq!(draw(&[]).unwrap_err(), FigureError::StudyCount(0));
        assert_eq!(draw(&[same; 4]).unwrap_err(), FigureError::StudyCount(4));
        assert!(draw(&[|_| (), |_| ()]).is_ok());
    }
}
