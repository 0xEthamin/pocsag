//! Levels and C/I against distance, on the line of the two sites.

use physics::{Assessment, Case, Metres, Side};

use crate::entry::{Entry, distance, reach};
use crate::error::FigureError;
use crate::notes::{self, Rule};
use crate::plot::{Axis, Plot};
use crate::svg::{AQUA, BLUE, Figure, INK, Item, Key, MUTED, ORANGE, Style, VIOLET};

/// Points of a curve.
const POINTS: u16 = 240;

/// Label of the distance axis.
const DISTANCE: &str = "Distance from the DAB+ transmitter (m)";

/// Solid line in a legend.
const SOLID: Key = Key::Line { dashed: false };

/// Dashed line in a legend.
const DASHED: Key = Key::Line { dashed: true };

/// Returns the range of the curves: from d0 to d0 before the POCSAG transmitter.
fn range(entry: &Entry) -> Result<(f64, f64), FigureError>
{
    let nearest = entry.study.propagation.reference().value();
    let farthest = entry.study.separation.value() - nearest;
    if farthest < 2.0 * nearest
    {
        return Err(FigureError::SitesTooClose);
    }
    Ok((nearest, farthest))
}

/// Evaluates one side of the DAB+ transmitter, case A, over [`range`].
fn sweep(entry: &Entry, side: Side) -> Result<Vec<(f64, Assessment)>, FigureError>
{
    let (first, last) = range(entry)?;
    let mut points = Vec::with_capacity(usize::from(POINTS) + 1);
    for index in 0..=POINTS
    {
        let x = first * (last / first).powf(f64::from(index) / f64::from(POINTS));
        points.push((x, entry.model.on_axis(side, Metres::new(x)?, Case::Geometry)));
    }
    Ok(points)
}

/// Returns a curve from evaluated points.
fn curve(points: &[(f64, Assessment)], value: impl Fn(&Assessment) -> f64) -> Vec<(f64, f64)>
{
    points.iter().map(|(x, point)| (*x, value(point))).collect()
}

/// Returns a linear axis that covers curves and thresholds.
fn axis<'a>(label: &'a str, curves: &[&[(f64, f64)]], thresholds: &[f64], step: f64) -> Axis<'a>
{
    let values = || curves.iter().flat_map(|curve| curve.iter().map(|(_, y)| *y));
    let values = || values().chain(thresholds.iter().copied());
    let min = values().fold(f64::INFINITY, f64::min);
    let max = values().fold(f64::NEG_INFINITY, f64::max);
    Axis::linear(label, min, max, step)
}

/// Draws the received levels between the two sites, with the thresholds.
///
/// # Errors
///
/// Rejects sites closer than three times d0.
pub fn levels(entry: &Entry, style: Style) -> Result<String, FigureError>
{
    let points = sweep(entry, Side::Towards)?;
    let rule = Rule::new(entry);
    let noise = entry.model.noise().map(|noise| noise.limit.value());
    let required = entry.study.criterion.ratio.value();
    let blocking = entry.study.receiver.blocking.level.value();
    let sensitivity = entry.study.receiver.sensitivity.value();
    let dab = curve(&points, |point| point.dab.value());
    let wanted = curve(&points, |point| point.wanted.value());
    let allowed = curve(&points, |point|
    {
        noise.unwrap_or(point.wanted.value() - required)
    });
    let interference = curve(&points, |point| point.interference.value());
    let selectivity = curve(&points, |point| point.selectivity.value());

    let allowed_name = match noise
    {
        Some(limit) => format!("{} dBm", notes::number(limit, 2)),
        None => format!("C - {} dB", rule.limit),
    };
    let mut figure = Figure::styled_for(
        style,
        &format!("{}: received levels between the two sites", entry.name),
        &format!(
            "The {} criterion fails where the total interference exceeds {allowed_name}. \
             Blocking fails where the DAB+ power exceeds its threshold.",
            rule.ratio,
        ),
    );
    let items: [Item; 6] =
    [
        (SOLID, BLUE, "Received DAB+ power"),
        (SOLID, ORANGE, "Total interference I"),
        (SOLID, AQUA, "Selectivity part of I"),
        (SOLID, INK, "Wanted signal C"),
        (DASHED, INK, &allowed_name),
        (DASHED, MUTED, "Receiver thresholds"),
    ];
    figure.legend(&items);
    let (first, last) = range(entry)?;
    let curves: [&[_]; 5] = [&dab, &wanted, &allowed, &interference, &selectivity];
    let y = axis("Level (dBm)", &curves, &[blocking, sensitivity], 20.0);
    let mut plot = Plot::new(&mut figure, Axis::distance(DISTANCE, first, last), y);
    plot.threshold(&mut figure, blocking, &format!("Blocking {} dBm", notes::number(blocking, 2)));
    let name = format!("Sensitivity {} dBm", notes::number(sensitivity, 2));
    plot.threshold(&mut figure, sensitivity, &name);
    plot.curve(&mut figure, &selectivity, AQUA, false, "Selectivity part of I");
    plot.curve(&mut figure, &interference, ORANGE, false, "Total I");
    plot.curve(&mut figure, &allowed, INK, true, &allowed_name);
    plot.curve(&mut figure, &wanted, INK, false, "Wanted signal C");
    plot.curve(&mut figure, &dab, BLUE, false, "DAB+ power");

    let protection = entry.model.protection();
    let near = protection.interference.towards;
    let shown = |x: &f64| (first..=last).contains(x);
    if let Some(x) = distance(near).filter(shown)
    {
        let level = entry.model.on_axis(Side::Towards, Metres::new(x)?, Case::Geometry);
        let text = format!("{}: {}, POCSAG side", rule.equality(), reach(near));
        let at = (x, level.interference.value());
        plot.mark(&mut figure, at, ORANGE, (10.0, -52.0), &text);
    }
    if let Some(x) = distance(protection.blocking).filter(shown)
    {
        let text = format!("blocking: {}", reach(protection.blocking));
        plot.mark(&mut figure, (x, blocking), BLUE, (8.0, -8.0), &text);
    }
    plot.finish(&mut figure);
    let mut assumptions = assumptions(entry);
    assumptions.push(format!(
        "On the opposite side, not drawn, the {} criterion holds from {}.",
        rule.ratio,
        reach(protection.interference.away),
    ));
    let [near_name, far_name] = ["POCSAG side", "opposite side"]
        .map(|side| format!("the {} distance, {side}", rule.ratio));
    let limits =
    [
        (near_name.as_str(), near),
        (far_name.as_str(), protection.interference.away),
        ("the blocking distance", protection.blocking),
    ];
    figure.notes(&[
        ("Assumptions", &assumptions),
        ("Validity", &notes::validity(entry, &limits, Some(range(entry)?))),
    ]);
    Ok(figure.finish())
}

/// Draws C/I on both sides of the DAB+ transmitter, with the required ratio. If
/// the study has an I/N limit, draws I/N instead.
///
/// # Errors
///
/// Rejects sites closer than three times d0.
pub fn ratios(entry: &Entry, style: Style) -> Result<String, FigureError>
{
    if let Some(limit) = entry.study.criterion.noise
    {
        return noise_ratio(entry, limit.ratio.value(), style);
    }
    let required = entry.study.criterion.ratio.value();
    let ratio = notes::number(required, 1);
    let (towards, away) = (sweep(entry, Side::Towards)?, sweep(entry, Side::Away)?);
    let towards = curve(&towards, |point| point.ratio.value());
    let away = curve(&away, |point| point.ratio.value());
    let limits = entry.model.protection().interference;

    let mut figure = Figure::styled_for(
        style,
        &format!("{}: C/I on both sides of the DAB+ transmitter", entry.name),
        "I is the total interference: unwanted emissions plus the selectivity part. \
         Blocking is a separate criterion and is not shown.",
    );
    figure.legend(&[
        (SOLID, INK, "Towards the POCSAG transmitter"),
        (SOLID, VIOLET, "Opposite side"),
        (DASHED, MUTED, "Required C/I"),
    ]);
    let (first, last) = range(entry)?;
    let y = axis("C/I (dB)", &[&towards, &away], &[required], 20.0);
    let mut plot = Plot::new(&mut figure, Axis::distance(DISTANCE, first, last), y);
    plot.threshold(&mut figure, required, &format!("Required C/I {ratio} dB"));
    plot.curve(&mut figure, &away, VIOLET, false, "Opposite side");
    plot.curve(&mut figure, &towards, INK, false, "Towards POCSAG");
    let marks =
    [
        (limits.towards, INK, (-10.0, -8.0), "POCSAG side"),
        (limits.away, VIOLET, (8.0, 18.0), "opposite side"),
    ];
    for (limit, colour, shift, side) in marks
    {
        if let Some(x) = distance(limit).filter(|x| (first..=last).contains(x))
        {
            let text = format!("{}, {side}", reach(limit));
            plot.mark(&mut figure, (x, required), colour, shift, &text);
        }
    }
    plot.finish(&mut figure);
    let limits =
    [
        ("the POCSAG side distance", limits.towards),
        ("the opposite side distance", limits.away),
    ];
    figure.notes(&[
        ("Assumptions", &assumptions(entry)),
        ("Validity", &notes::validity(entry, &limits, Some(range(entry)?))),
    ]);
    Ok(figure.finish())
}

/// Draws I/N against distance, the same on both sides, with its limit.
fn noise_ratio(entry: &Entry, highest: f64, style: Style) -> Result<String, FigureError>
{
    let points = sweep(entry, Side::Away)?;
    let level = entry.model.noise().map_or(0.0, |noise| noise.level.value());
    let ratio = curve(&points, |point| point.interference.value() - level);
    let limit = entry.model.protection().interference.away;
    let mut figure = Figure::styled_for(
        style,
        &format!("{}: I/N against distance", entry.name),
        "I is the total interference: unwanted emissions plus the selectivity part. It does not \
         depend on C. Blocking is a separate criterion and is not shown.",
    );
    figure.legend(&[(SOLID, ORANGE, "I/N, both sides"), (DASHED, MUTED, "Highest I/N")]);
    let (first, last) = range(entry)?;
    let y = axis("I/N (dB)", &[&ratio], &[highest], 20.0);
    let mut plot = Plot::new(&mut figure, Axis::distance(DISTANCE, first, last), y);
    plot.threshold(&mut figure, highest, &format!("Highest I/N {} dB", notes::number(highest, 2)));
    plot.curve(&mut figure, &ratio, ORANGE, false, "I/N");
    if let Some(x) = distance(limit).filter(|x| (first..=last).contains(x))
    {
        plot.mark(&mut figure, (x, highest), ORANGE, (8.0, -8.0), &reach(limit));
    }
    plot.finish(&mut figure);
    let limits = [("the I/N distance", limit)];
    figure.notes(&[
        ("Assumptions", &assumptions(entry)),
        ("Validity", &notes::validity(entry, &limits, Some(range(entry)?))),
    ]);
    Ok(figure.finish())
}

/// Draws the curves of the course case study: unwanted emissions alone.
///
/// # Errors
///
/// Rejects a study whose inputs are not the ones that the texts describe.
pub fn case_study(entry: &Entry) -> Result<String, FigureError>
{
    let level = entry.model.emissions().mask_level - entry.study.dab.conducted;
    let rounded = (level.value() + 72.5).abs() < 1e-6;
    let flat = entry.study.receiver.selectivity.points().count() == 1;
    let eirp = (entry.model.emissions().eirp.value() - 69.15).abs() < 1e-6;
    let ratio = entry.study.criterion.ratio.value().abs() < 1e-6;
    let reference = (entry.study.dab.mask.reference().value() - 4e3).abs() < 1e-6;
    let unwanted = (entry.model.emissions().unwanted.value() - 4.61).abs() < 0.01;
    let wanted = (entry.model.wanted_eirp().value() - 45.16).abs() < 0.01;
    let path = entry.study.propagation;
    let distances = [path.reference().value() - 100.0, entry.study.separation.value() - 4200.0];
    let geometry = distances.iter().all(|gap| gap.abs() < 1e-6);
    let slope = (path.exponent() - 4.0).abs() < 1e-6;
    let radiated = rounded && reference && eirp && unwanted && wanted;
    let inputs = radiated && flat && ratio && geometry && slope;
    if entry.model.noise().is_some() || !inputs
    {
        return Err(FigureError::NotTheCaseStudy);
    }
    let points = sweep(entry, Side::Towards)?;
    let ratio = notes::number(entry.study.criterion.ratio.value(), 1);
    let sensitivity = entry.study.receiver.sensitivity.value();
    let wanted = curve(&points, |point| point.wanted.value());
    let unwanted = curve(&points, |point| point.unwanted.value());
    let limit = entry.model.protection().unwanted.towards;
    let total = entry.model.protection().interference;

    let mut figure = Figure::new(
        "Course case study: unwanted emissions alone",
        "Reproduces slide 13. The interference holds neither the selectivity part nor blocking, \
         so the distance is not the protection distance of this study.",
    );
    figure.legend(&[
        (SOLID, INK, "Wanted signal C"),
        (SOLID, ORANGE, "Unwanted emissions in the channel"),
        (DASHED, MUTED, "Receiver sensitivity"),
    ]);
    let (first, last) = range(entry)?;
    let y = axis("Level (dBm)", &[&wanted, &unwanted], &[sensitivity], 20.0);
    let mut plot = Plot::new(&mut figure, Axis::distance(DISTANCE, first, last), y);
    let name = format!("Sensitivity {} dBm", notes::number(sensitivity, 2));
    plot.threshold(&mut figure, sensitivity, &name);
    plot.curve(&mut figure, &unwanted, ORANGE, false, "Unwanted emissions");
    plot.curve(&mut figure, &wanted, INK, false, "Wanted signal C");
    if let Some(x) = distance(limit).filter(|x| (first..=last).contains(x))
    {
        let level = entry.model.on_axis(Side::Towards, Metres::new(x)?, Case::Geometry);
        let text = format!("C/I = {ratio} dB: {}", reach(limit));
        plot.mark(&mut figure, (x, level.unwanted.value()), ORANGE, (8.0, -10.0), &text);
    }
    plot.finish(&mut figure);
    let marked =
    [
        ("the C/I distance", limit),
        ("the POCSAG side distance with the selectivity part", total.towards),
        ("the opposite side distance with the selectivity part", total.away),
    ];
    let emissions = entry.model.emissions();
    let assumptions =
    [
        format!(
            "Mask level {} dBc in 4 kHz, as rounded on slide 11. In-band EIRP {} dBm \
             (slide 11 prints -3.35 dBm, an arithmetic error).",
            notes::number(level.value(), 2),
            notes::number(emissions.unwanted.value(), 2),
        ),
        format!(
            "Criterion: C/I of {ratio} dB, POCSAG side. With the selectivity part (S = {} dB, flat \
             over the block, assumption), it holds from {} on the POCSAG side and {} on the \
             opposite side.",
            notes::number(entry.model.emissions().rejection.value(), 1),
            reach(total.towards),
            reach(total.away),
        ),
        notes::wanted(entry),
        notes::path(entry),
        notes::line_of_sites(entry),
    ];
    figure.notes(&[
        ("Assumptions", &assumptions),
        ("Validity", &notes::limit_validity(&marked, Some(range(entry)?))),
    ]);
    Ok(figure.finish())
}

/// Returns the assumptions of the distances of a study, one per line.
#[must_use]
pub fn assumptions(entry: &Entry) -> Vec<String>
{
    let mut lines = vec![
        notes::transmitter(entry),
        notes::wanted(entry),
        notes::receiver(entry),
        notes::path(entry),
        notes::line_of_sites(entry),
    ];
    lines.extend(notes::noise(entry));
    lines
}

#[cfg(test)]
mod tests
{
    use super::*;
    use physics::{Db, Hertz, NoiseLimit, SelectivityCurve, Study, defaults};

    fn entry(change: impl Fn(&mut Study)) -> Entry
    {
        let mut study = defaults::reference().unwrap();
        change(&mut study);
        Entry::new("a", "b", "c", study).unwrap()
    }

    #[test]
    fn the_figures_name_the_selected_criterion()
    {
        let limited = entry(|study|
        {
            let (figure, ratio) = (Db::new(9.0).unwrap(), Db::new(-6.0).unwrap());
            study.criterion.noise = Some(NoiseLimit { figure, ratio });
        });
        for text in [levels, ratios].map(|draw| draw(&limited, Style::Report).unwrap())
        {
            assert!(text.contains("Criterion: I/N of -6 dB"));
            assert!(!text.contains("C/I"), "{text}");
        }
        assert!(!levels(&entry(|_| ()), Style::Report).unwrap().contains("I/N"));
    }

    #[test]
    fn the_case_study_accepts_its_own_inputs_only()
    {
        assert_eq!(case_study(&entry(|_| ())).unwrap_err(), FigureError::NotTheCaseStudy);
    }

    #[test]
    fn a_selectivity_curve_is_not_called_flat()
    {
        let point = |offset, value| (Hertz::new(offset).unwrap(), Db::new(value).unwrap());
        let curved = entry(|study|
        {
            let points = [point(25e3, 70.0), point(1e6, 90.0)];
            study.receiver.selectivity = SelectivityCurve::new(&points).unwrap();
        });
        for text in
        [
            levels(&curved, Style::Report).unwrap(),
            crate::spectrum(&curved, Style::Report).unwrap(),
        ]
        {
            assert!(!text.contains("flat") && text.contains("curve"));
        }
        assert!(levels(&entry(|_| ()), Style::Report).unwrap().contains("flat over the block"));
    }

    #[test]
    fn the_screen_shows_the_drawing_alone()
    {
        let entry = entry(|_| ());
        let report = levels(&entry, Style::Report).unwrap();
        assert!(report.contains(BLUE) && report.contains("Assumptions"));
        for style in [Style::Screen, Style::HalfScreen]
        {
            let figures = [levels(&entry, style).unwrap(), ratios(&entry, style).unwrap(),
                crate::spectrum(&entry, style).unwrap()];
            for text in figures
            {
                for absent in [BLUE, ORANGE, VIOLET, AQUA, "Assumptions", "Validity"]
                {
                    assert!(!text.contains(absent), "{absent}");
                }
                assert!(text.contains("#d0021b") && text.contains("</svg>"));
            }
        }
        // Both show the same distance.
        let distance = "blocking: 1669 m";
        assert!(report.contains(distance));
        assert!(levels(&entry, Style::HalfScreen).unwrap().contains(distance));
    }
}
