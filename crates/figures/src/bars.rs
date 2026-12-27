//! Comparison of the distances of several studies.

use physics::{Contour, Limit, Protection, Reach, Study};

use crate::entry::{Entry, distance, reach};
use crate::error::FigureError;
use crate::notes::{self, Rule, mechanism, number};
use crate::svg::{Anchor, BLUE, Figure, GREY, INK, Item, Key, MUTED, RED, WIDTH};

/// Left end of the bars.
const LEFT: f64 = 250.0;

/// Length of the longest bar.
const LENGTH: f64 = WIDTH - LEFT - 100.0;

/// Thickness of a bar.
const THICKNESS: f64 = 16.0;

/// Shades of the legend, from the lightest to the darkest.
const GREYS: [&str; 3] = ["#bdbdbd", GREY, "#333333"];

/// Shades of the interference.
const REDS: [&str; 3] = ["#eb8a96", RED, "#75010f"];

/// Shades of blocking.
const BLUES: [&str; 3] = ["#a4c7f0", BLUE, "#1f4f8a"];

/// Shades of a comparison. The colour gives the criterion, the shade the study.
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
    /// Picks one shade per study.
    fn pick(self, shades: [&'static str; 3]) -> [&'static str; 3]
    {
        let [light, middle, dark] = shades;
        match self
        {
            Self::Ordered => [light, middle, dark],
            Self::Distinct => [middle, dark, light],
        }
    }
}

/// Group of bars: criterion, condition, shades and distance.
type Group<'a> = (&'a str, &'a str, [&'static str; 3], fn(&Protection) -> Limit);

/// Inputs that a list of assumptions states for each study.
const STATED: [&str; 3] = ["conducted power", "selectivity", "blocking level"];

/// Names the inputs that change between studies.
fn differences(entries: &[Entry]) -> Vec<&'static str>
{
    let mut inputs = Vec::new();
    for pair in entries.windows(2)
    {
        let [first, other] = pair else { continue };
        for input in changes(&first.study, &other.study)
        {
            if !inputs.contains(&input)
            {
                inputs.push(input);
            }
        }
    }
    inputs
}

/// Names the inputs that two studies do not share.
fn changes(first: &Study, other: &Study) -> impl Iterator<Item = &'static str>
{
    let level = first.receiver.blocking.level == other.receiver.blocking.level;
    let shared =
    [
        (first.dab.conducted == other.dab.conducted, STATED[0]),
        (first.receiver.selectivity == other.receiver.selectivity, STATED[1]),
        (level, STATED[2]),
        // Another level comes with its own test range.
        (!level || first.receiver.blocking == other.receiver.blocking, "blocking test range"),
        (first.dab.gain == other.dab.gain, "DAB+ antenna gain"),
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
    shared.into_iter().filter(|(same, _)| !same).map(|(_, input)| input)
}

/// Draws the distances of each study as bars, one group per criterion.
///
/// `varied` names what differs between the studies. Without it, or if the studies
/// differ by more than the DAB+ power and the receiver, the figure lists the
/// inputs that differ. It then states the inputs of each study.
///
/// # Errors
///
/// Rejects an empty list, more than three studies, and studies with different
/// protection criteria, whose distances do not compare.
pub fn comparison
(
    title: &str,
    varied: Option<&str>,
    entries: &[Entry],
    palette: Palette,
) -> Result<String, FigureError>
{
    let greys = palette.pick(GREYS);
    let common = entries.first().ok_or(FigureError::StudyCount(0))?;
    if entries.len() > greys.len()
    {
        return Err(FigureError::StudyCount(entries.len()));
    }
    if entries.iter().any(|entry| entry.study.criterion != common.study.criterion)
    {
        return Err(FigureError::MixedStudies("protection criterion"));
    }
    let differences = differences(entries);
    let mixed = differences.iter().any(|input| !STATED.contains(input));
    let mut figure = Figure::new(
        title,
        "Distance from the DAB+ transmitter to the point where each criterion starts to hold.",
    );
    let items: Vec<Item> = entries
        .iter()
        .zip(greys)
        .map(|(entry, grey)| (Key::Fill(1.0), grey, entry.name.as_str()))
        .collect();
    figure.legend(&items);

    let rule = Rule::new(common);
    let edge = number(common.study.criterion.edge_wanted.value(), 2);
    let required = format!("{} of {} dB", rule.ratio, rule.limit);
    let edge_case = format!("hypothetical C = {edge} dBm");
    let by_noise = common.study.criterion.noise.is_some();
    let groups: &[Group] = match by_noise
    {
        true => &[
            (&required, "any C, both sides", REDS, |protection| protection.interference.away),
            ("Blocking level", "any C, both sides", BLUES, |protection| protection.blocking),
        ],
        false => &[
            (&required, "C computed, POCSAG side", REDS, |protection|
            {
                protection.interference.towards
            }),
            (&required, "C computed, opposite side", REDS, |protection|
            {
                protection.interference.away
            }),
            ("Blocking level", "any C, both sides", BLUES, |protection| protection.blocking),
            (&required, &edge_case, REDS, |protection| protection.edge),
        ],
    };
    let protections: Vec<_> = entries.iter().map(|entry| entry.model.protection()).collect();
    let longest = groups
        .iter()
        .flat_map(|(_, _, _, limit)| protections.iter().map(limit))
        .filter_map(distance)
        .fold(1.0, f64::max);

    figure.y += 12.0;
    for (criterion, condition, shades, limit) in groups
    {
        let top = figure.y;
        figure.text(LEFT - 12.0, top + 12.0, Anchor::End, INK, criterion);
        figure.text(LEFT - 12.0, top + 28.0, Anchor::End, MUTED, condition);
        for (limit, colour) in protections.iter().map(limit).zip(palette.pick(*shades))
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

    let mut assumptions = Vec::new();
    match varied
    {
        _ if entries.len() == 1 => (),
        Some(varied) if !mixed =>
        {
            assumptions.push(format!("Only {varied} changes between the studies."));
        }
        _ if differences.is_empty() =>
        {
            assumptions.push("The studies have the same inputs for these distances.".to_owned());
        }
        _ => assumptions.push(
            format!("Inputs that differ between the studies: {}.", differences.join(", ")),
        ),
    }
    for entry in entries
    {
        let watts = 10.0_f64.powf((entry.study.dab.conducted.value() - 30.0) / 10.0);
        let emissions = entry.model.emissions();
        assumptions.push(format!(
            "{}: {} W conducted, EIRP {} dBm, S = {} dB, blocking level {} dBm. {}.",
            entry.name,
            number(watts, 3),
            number(emissions.eirp.value(), 2),
            number(emissions.rejection.value(), 2),
            number(entry.study.receiver.blocking.level.value(), 2),
            entry.receiver,
        ));
    }
    if !by_noise
    {
        assumptions.push(format!(
            "C = {edge} dBm is imposed. It describes a pager at the edge of its coverage, not the \
             geometry of the two sites.",
        ));
    }
    let flat = |entry: &Entry| entry.study.receiver.selectivity.points().count() == 1;
    let emissions = |entry: &Entry, flat: bool| format!(
        "Unwanted emissions at the limit of the mask ({}): relative to the power up to 1 kW, \
         absolute above. {}, blocking level absolute for any C (assumptions).",
        entry.mask,
        match flat
        {
            true => "S flat over the block",
            false => "S over the block for a constant power density, last value of a curve held \
                      beyond its points",
        },
    );
    if mixed
    {
        for entry in entries
        {
            let mut lines = vec![
                notes::channels(entry),
                emissions(entry, flat(entry)),
                notes::wanted(entry),
                notes::path(entry),
                notes::line_of_sites(entry),
            ];
            lines.extend(notes::noise(entry));
            assumptions.push(format!("{}: {}", entry.name, lines.join(" ")));
        }
    }
    else
    {
        assumptions.extend([
            emissions(common, entries.iter().all(flat)),
            notes::wanted(common),
            notes::path(common),
            notes::line_of_sites(common),
        ]);
        assumptions.extend(notes::noise(common));
    }
    let mechanisms: Vec<_> = entries
        .iter()
        .zip(&protections)
        .map(|(entry, protection)|
        {
            let limiting = |reach| mechanism(protection.limiting(reach));
            if by_noise
            {
                return format!("{}: {}, any C.", entry.name, limiting(Reach::Away));
            }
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
    let heading = match mixed
    {
        true => "Limiting mechanism on the line of the two sites".to_owned(),
        false => format!(
            "Limiting mechanism on the line of the two sites, antenna pattern attenuation {} dB",
            number(attenuation, 1),
        ),
    };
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
        // The I/N criterion gives one distance for both sides and any C.
        let by_noise = entry.study.criterion.noise.is_some();
        let limits = if by_noise { &limits[1..3] } else { &limits[..] };
        lines.push(notes::validity(entry, limits, None));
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
        comparison("t", Some("v"), &entries, Palette::Ordered)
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

    #[test]
    fn states_the_inputs_of_studies_that_differ_by_more()
    {
        let moved: fn(&mut Study) = |study| study.separation = physics::Metres::new(2e3).unwrap();
        let text = draw(&[|_| (), moved]).unwrap();
        assert!(text.contains("differ between the studies: distance between the sites."));
        assert!(text.contains("4.2 km apart") && text.contains("2 km apart"));
        assert!(!text.contains("Only v changes"));
    }

    #[test]
    fn an_equal_blocking_level_is_not_a_difference()
    {
        let tested: fn(&mut Study) = |study|
        {
            study.receiver.blocking.farthest = physics::Hertz::new(5e6).unwrap();
        };
        let text = draw(&[|_| (), tested]).unwrap();
        assert!(text.contains("differ between the studies: blocking test range."));
    }

    #[test]
    fn the_noise_limit_has_one_distance()
    {
        let limited: fn(&mut Study) = |study|
        {
            let (figure, ratio) = (Db::new(9.0).unwrap(), Db::new(-6.0).unwrap());
            study.criterion.noise = Some(physics::NoiseLimit { figure, ratio });
        };
        let text = draw(&[limited, limited]).unwrap();
        assert!(text.contains("I/N of -6 dB") && !text.contains("C/I of"));
        assert!(!text.contains("hypothetical C"));
        // The noise follows the bandwidth of each study.
        let narrow: fn(&mut Study) = |study|
        {
            let (figure, ratio) = (Db::new(9.0).unwrap(), Db::new(-6.0).unwrap());
            study.criterion.noise = Some(physics::NoiseLimit { figure, ratio });
            study.pocsag.bandwidth = physics::Hertz::new(12.5e3).unwrap();
        };
        let text = draw(&[limited, narrow]).unwrap();
        assert!(text.contains("-121.02 dBm") && text.contains("-124.03 dBm"));
    }
}
