//! Emission mask and receiver response against frequency.

use physics::{Hertz, PhysicsError};

use crate::entry::Entry;
use crate::notes::{self, number};
use crate::plot::{Axis, Plot};
use crate::svg::{AQUA, Anchor, BLUE, Figure, INK, Key, ORANGE, Style};

/// Smallest half width of the figure around the block centre, in Hz.
const HALF_SPAN: f64 = 2.5e6;

/// Room beyond the POCSAG channel, in Hz.
const ROOM: f64 = 0.5e6;

/// Distance between two readings of the mask, in Hz.
const STEP: f64 = 5e3;

/// Draws the DAB+ mask over the response of the POCSAG receiver.
///
/// # Errors
///
/// Rejects frequencies out of range.
pub fn spectrum(entry: &Entry, style: Style) -> Result<String, PhysicsError>
{
    let (dab, pocsag) = (&entry.study.dab, &entry.study.pocsag);
    let terms = entry.model.emissions();
    let centre = dab.centre.value();
    let half_span = HALF_SPAN.max(terms.offset.value() + ROOM);
    let mask = readings(entry, half_span)?;
    let reading = (terms.mask_level - dab.conducted).value();
    let rejection = terms.rejection.value();
    let selectivity = &entry.study.receiver.selectivity;
    let flat = selectivity.points().count() == 1;
    let strongest = selectivity.points().map(|(_, value)| value).fold(0.0, f64::max);
    let ratio = entry.study.criterion.ratio.value();
    let reference = number(dab.mask.reference().value() / 1e3, 1);

    let mut figure = Figure::styled_for(
        style,
        &format!("{}: DAB+ emission mask and response of the receiver", entry.name),
        "The mask crosses the channel, where no receiver filter can act. The block itself \
         reaches the receiver through its finite rejection.",
    );
    figure.legend(&[
        (Key::Line { dashed: false }, ORANGE, "DAB+ emission mask"),
        (Key::Line { dashed: false }, AQUA, "Receiver response"),
        (Key::Fill(0.15), BLUE, "Occupied DAB+ block"),
    ]);
    let mhz = |hertz: f64| hertz / 1e6;
    let (low, high) = (mhz(centre - half_span), mhz(centre + half_span));
    let ticks = Axis::linear("", low, high, 0.5).ticks;
    let x = Axis
    {
        label: "Frequency (MHz)",
        min: low,
        max: high,
        ticks: ticks.into_iter().filter(|tick| (low..=high).contains(tick)).collect(),
        logarithmic: false,
    };
    let deepest = mask.iter().map(|(_, y)| *y).fold(-(strongest + ratio), f64::min);
    let label = format!("Mask (dBc in {reference} kHz) and receiver response (dB)");
    let mut plot = Plot::new(&mut figure, x, Axis::linear(&label, deepest, 0.0, 20.0));

    let half = dab.bandwidth.value() / 2.0;
    let left = plot.horizontal(mhz(centre - half));
    let width = plot.horizontal(mhz(centre + half)) - left;
    let (top, height) = plot.extent();
    figure.rectangle(left, top, (width, height), BLUE, 0.15);
    let middle = left + width / 2.0;
    let narrow = style == Style::HalfScreen;
    let block = match narrow
    {
        true => "DAB+ block".to_owned(),
        false => format!("DAB+ block, {} MHz", number(mhz(dab.bandwidth.value()), 3)),
    };
    figure.text(middle, top + 20.0, Anchor::Middle, INK, &block);

    let channel = pocsag.frequency.value();
    let response = response(entry, (centre - half_span, centre + half_span));
    let name = match flat
    {
        true => format!("S = {} dB", number(rejection, 2)),
        false => format!("S, {} dB on the block", number(rejection, 2)),
    };
    plot.curve(&mut figure, &response, AQUA, false, &name);
    let (below, above): (Vec<_>, Vec<_>) = mask.iter().partition(|(x, _)| *x < mhz(centre));
    plot.curve(&mut figure, &below, ORANGE, false, "");
    plot.curve(&mut figure, &above, ORANGE, false, "DAB+ mask");
    let text = format!("{} dBc", number(reading, 2));
    plot.mark(&mut figure, (mhz(channel), reading), ORANGE, (-10.0, -8.0), &text);
    let at = (plot.horizontal(mhz(channel)) - 8.0, plot.vertical(0.0) + 20.0);
    let text = match narrow
    {
        true => "POCSAG".to_owned(),
        false => format!("POCSAG, {} MHz", number(mhz(channel), 3)),
    };
    figure.text(at.0, at.1, Anchor::End, INK, &text);
    plot.finish(&mut figure);
    let rejection_text = match selectivity.points().last()
    {
        Some((offset, _)) if flat && offset != 25e3 => format!(
            "S = selectivity {} dB, given at {} kHz, + required C/I {} dB. The same value holds \
             at any offset (assumption).",
            number(strongest, 2),
            number(offset / 1e3, 1),
            number(ratio, 2),
        ),
        Some((last, _)) if !flat => format!(
            "S = selectivity curve + required C/I {} dB. It gives {} dB over the block for a \
             constant power density (assumption). The end values of the curve hold outside its \
             points, the last one at {} kHz.",
            number(ratio, 2),
            number(rejection, 2),
            number(last / 1e3, 1),
        ),
        _ => format!(
            "S = selectivity {} dB + required C/I {} dB. The standard tests the \
             adjacent channel at 25 kHz only, S is flat beyond (assumption).",
            number(strongest, 2),
            number(ratio, 2),
        ),
    };
    let assumptions =
    [
        format!(
            "Mask: {}, limit in {reference} kHz relative to the conducted power, for {} dBm. \
             It gives no level inside the block.",
            entry.mask,
            number(dab.conducted.value(), 2),
        ),
        format!(
            "Receiver: {}. Channel of {} kHz. {rejection_text}",
            entry.receiver,
            number(pocsag.bandwidth.value() / 1e3, 1),
        ),
        "The transition between the channel and S is drawn vertical, no source gives its shape."
            .to_owned(),
    ];
    let validity = [notes::study_validity(entry)];
    figure.notes(&[("Assumptions", &assumptions), ("Validity", &validity)]);
    Ok(figure.finish())
}

/// Returns the response of the receiver over a range in Hz: 0 dB in the channel
/// and -S outside, against the frequency in MHz.
fn response(entry: &Entry, (low, high): (f64, f64)) -> Vec<(f64, f64)>
{
    let pocsag = &entry.study.pocsag;
    let (channel, edge) = (pocsag.frequency.value(), pocsag.bandwidth.value() / 2.0);
    let selectivity = &entry.study.receiver.selectivity;
    let ratio = entry.study.criterion.ratio;
    let at = |offset: f64|
        ((channel + offset) / 1e6, -(selectivity.at(offset) + ratio).value());
    // A flat curve needs no point of its own.
    let bends: Vec<_> = match selectivity.points().count()
    {
        1 => Vec::new(),
        _ => selectivity.points().map(|(offset, _)| offset).filter(|x| *x > edge).collect(),
    };
    let inside = |offset: &f64| (low..=high).contains(&(channel + offset));
    let mut points = vec![(low / 1e6, at(low - channel).1)];
    points.extend(bends.iter().rev().map(|x| -x).filter(inside).map(at));
    points.push(at(-edge));
    points.extend([-edge, edge].map(|offset| (at(offset).0, 0.0)));
    points.push(at(edge));
    points.extend(bends.iter().copied().filter(inside).map(at));
    points.push((high / 1e6, at(high - channel).1));
    points
}

/// Reads the mask on both sides of the block: frequency in MHz, level in dBc.
fn readings(entry: &Entry, half_span: f64) -> Result<Vec<(f64, f64)>, PhysicsError>
{
    let dab = &entry.study.dab;
    let steps = || (1..=1000_u16).map(|index| STEP * f64::from(index));
    let level = |offset: f64| -> Result<Option<f64>, PhysicsError>
    {
        match dab.mask.level(Hertz::new(offset)?, dab.conducted)
        {
            Ok(level) => Ok(Some((level - dab.conducted).value())),
            Err(PhysicsError::OffsetOutsideMask(_)) => Ok(None),
            Err(error) => Err(error),
        }
    };
    let mut half = Vec::new();
    for offset in steps().take_while(|offset| *offset <= half_span)
    {
        if let Some(value) = level(offset)?
        {
            half.push((offset, value));
        }
    }
    let place = |offset: f64| (dab.centre.value() + offset) / 1e6;
    let below = half.iter().rev().map(|(offset, value)| (place(-offset), *value));
    Ok(below.chain(half.iter().map(|(offset, value)| (place(*offset), *value))).collect())
}
