//! Link budget at the inspected receiver, protection distances and flags.

use figures::{mechanism, number, point_flags, reach, study_flags};
use leptos::prelude::*;
use physics::{Assessment, Case, Height, Limit, LocalFrame, Metres, Model, PhysicsError};
use physics::{Reach, Side, Sight};
use scenarios::input::{Checked, Inspected, Placement};

use crate::fields::{decimal, help, label, segments};
use crate::state::{Ready, Workspace};

/// Places of the inspected receiver.
const PLACEMENTS: [(Placement, &str); 3] =
[
    (Placement::Away, "Behind the DAB+ tower"),
    (Placement::Towards, "Towards the POCSAG site"),
    (Placement::Coordinates, "On the map"),
];

/// Line of a budget: term, value and unit.
type Line = (String, f64, &'static str);

/// Receiver position with the lengths of its two links.
struct Place
{
    /// Description for the user.
    text: String,
    /// Results with C from the POCSAG transmitter.
    computed: Assessment,
    /// Results with C at the edge of coverage.
    edge: Assessment,
    /// Ground distance to the DAB+ transmitter.
    to_dab: Metres,
    /// Ground distance to the POCSAG transmitter, unless it exceeds
    /// [`Metres::MAX`].
    to_pocsag: Option<Metres>,
}

/// Evaluates the inspected receiver.
fn place(checked: &Checked, model: &Model) -> Result<Place, PhysicsError>
{
    match checked.receiver
    {
        Inspected::OnAxis(side, distance) =>
        {
            let along = match side
            {
                Side::Towards => distance.value(),
                Side::Away => -distance.value(),
            };
            let gap = (checked.study.separation.value() - along).abs();
            let to_pocsag = Metres::new(gap.max(Metres::MIN.value())).ok();
            let side_name = match side
            {
                Side::Towards => "towards the POCSAG site",
                Side::Away => "behind the DAB+ tower",
            };
            Ok(Place
            {
                text: format!(
                    "{} m from the DAB+ tower, {side_name}, on the line of the two sites",
                    number(distance.value(), 0),
                ),
                computed: model.on_axis(side, distance, Case::Geometry),
                edge: model.on_axis(side, distance, Case::Edge),
                to_dab: distance,
                to_pocsag,
            })
        }
        Inspected::OnMap(point) =>
        {
            let frame = LocalFrame::new(checked.dab);
            let (receiver, pocsag) = (frame.position(point)?, frame.position(checked.pocsag)?);
            Ok(Place
            {
                text: format!(
                    "{:.5}, {:.5} on the map, {} m from the DAB+ tower at azimuth {} deg",
                    point.latitude(),
                    point.longitude(),
                    number(receiver.range().value(), 0),
                    number(receiver.azimuth().rem_euclid(360.0), 0),
                ),
                computed: model.on_map(receiver, pocsag, Case::Geometry),
                edge: model.on_map(receiver, pocsag, Case::Edge),
                to_dab: receiver.range(),
                to_pocsag: Some(receiver.distance(pocsag)),
            })
        }
    }
}

/// Builds a table of terms.
fn table(caption: &'static str, tip: Option<&'static str>, lines: Vec<Line>) -> impl IntoView
{
    let rows = lines.into_iter().map(|(term, value, unit)| view!
    {
        <tr><th scope="row">{term}</th><td>{format!("{value:.2}")}</td><td>{unit}</td></tr>
    });
    view!
    {
        <table class="budget">
            <caption>{caption}{tip.map(|tip| help(caption, tip))}</caption>
            <tbody>{rows.collect_view()}</tbody>
        </table>
    }
}

/// Lists the radiated terms.
fn radiated(ready: &Ready) -> Vec<Line>
{
    let (study, terms) = (ready.entry.study(), ready.entry.model().emissions());
    let line = |term: &str, value: f64, unit| (term.to_owned(), value, unit);
    vec![
        line("Conducted power", study.dab.conducted.value(), "dBm"),
        line("+ net antenna gain", study.dab.gain.value(), "dBi"),
        line("= EIRP of the block", terms.eirp.value(), "dBm"),
        line("Offset between the centres", terms.offset.value() / 1e6, "MHz"),
        line("Mask level at the antenna port", terms.mask_level.value(), "dBm"),
        line("+ reference bandwidth to channel", terms.bandwidth_correction.value(), "dB"),
        line("+ net antenna gain", study.dab.gain.value(), "dBi"),
        line("= EIRP of the unwanted emissions", terms.unwanted.value(), "dBm"),
        line("Filter rejection S over the block", terms.rejection.value(), "dB"),
        line("EIRP - S: selectivity part", terms.selectivity.value(), "dBm"),
        line("Power sum of both parts", terms.interference.value(), "dBm"),
        line("ACLR of the transmitter", terms.aclr.value(), "dB"),
        line("ACIR of the pair", terms.acir.value(), "dB"),
    ]
}

/// Lists the received terms.
fn received(ready: &Ready, place: &Place) -> Vec<Line>
{
    let (study, model, point) = (ready.entry.study(), ready.entry.model(), &place.computed);
    let line = |term: &str, value: f64, unit| (term.to_owned(), value, unit);
    let mut lines = vec![
        line("DAB+ path loss (subtracted)", point.dab_loss.value(), "dB"),
        line("DAB+ antenna pattern (subtracted)", point.attenuation.value(), "dB"),
        line("Receive antenna gain (added)", study.receiver.gain.value(), "dBi"),
        line("Received DAB+ power", point.dab.value(), "dBm"),
        line("Received unwanted emissions", point.unwanted.value(), "dBm"),
        line("Received selectivity part", point.selectivity.value(), "dBm"),
        line("Total interference I", point.interference.value(), "dBm"),
        line("POCSAG EIRP", model.wanted_eirp().value(), "dBm"),
    ];
    let loss = point.wanted_loss;
    lines.extend(loss.map(|loss| line("POCSAG path loss (subtracted)", loss.value(), "dB")));
    lines.push(line("Wanted signal C", point.wanted.value(), "dBm"));
    lines
}

/// Lists the criteria: name, value, limit, margin in dB.
fn criteria(ready: &Ready, place: &Place) -> Vec<(String, String, String, f64)>
{
    let (study, model, point) = (ready.entry.study(), ready.entry.model(), &place.computed);
    let edge = number(study.criterion.edge_wanted.value(), 2);
    let blocking = study.receiver.blocking.level.value();
    let mut lines = Vec::with_capacity(3);
    match (point.noise_ratio, study.criterion.noise)
    {
        (Some(ratio), Some(limit)) =>
        {
            lines.push((
                "I/N, any C".to_owned(),
                format!("{:.2} dB", ratio.value()),
                format!("at most {} dB", number(limit.ratio.value(), 2)),
                point.interference_margin.value(),
            ));
            lines.push((
                "Maximum permissible unwanted power, from I/N".to_owned(),
                format!("{:.2} dBm", point.interference.value()),
                format!("at most {:.2} dBm", model.edge_limit().value()),
                point.interference_margin.value(),
            ));
        }
        _ =>
        {
            lines.push((
                "C/I, C computed here".to_owned(),
                format!("{:.2} dB", point.ratio.value()),
                format!("at least {} dB", number(study.criterion.ratio.value(), 2)),
                point.interference_margin.value(),
            ));
            lines.push((
                format!("Maximum permissible unwanted power, hypothetical pager at C = {edge} dBm"),
                format!("{:.2} dBm", place.edge.interference.value()),
                format!("at most {:.2} dBm", model.edge_limit().value()),
                place.edge.interference_margin.value(),
            ));
        }
    }
    lines.push((
        "Blocking, received DAB+ power".to_owned(),
        format!("{:.2} dBm", point.dab.value()),
        format!("at most {} dBm", number(blocking, 2)),
        point.blocking_margin.value(),
    ));
    lines
}

/// Builds the table of criteria.
fn criteria_table(ready: &Ready, place: &Place) -> impl IntoView
{
    let rows = criteria(ready, place).into_iter().map(|(name, value, limit, margin)|
    {
        let holds = margin >= 0.0;
        let verdict = if holds { "holds" } else { "fails" };
        view!
        {
            <tr class:fails=!holds>
                <th scope="row">{name}</th>
                <td>{value}</td><td>{limit}</td>
                <td>{format!("{margin:.2} dB, {verdict}")}</td>
            </tr>
        }
    });
    view!
    {
        <table class="criteria">
            <caption>"Criteria at the inspected receiver"</caption>
            <thead><tr>
                <th scope="col">"Criterion"</th><th scope="col">"Value"</th>
                <th scope="col">"Limit"</th><th scope="col">"Margin"</th>
            </tr></thead>
            <tbody>{rows.collect_view()}</tbody>
        </table>
    }
}

/// Joins flags for a cell.
fn flags(limit: Limit) -> String
{
    let flags = point_flags(limit.domain);
    if flags.is_empty() { "none".to_owned() } else { flags.join(", ") }
}

/// Builds the table of protection distances.
fn distances(ready: &Ready) -> impl IntoView
{
    let (study, model) = (ready.entry.study(), ready.entry.model());
    let protection = model.protection();
    let rule = if model.noise().is_some() { "I/N" } else { "C/I" };
    let edge = number(study.criterion.edge_wanted.value(), 2);
    let mut rows = vec![
        (format!("{rule}, unwanted emissions alone, POCSAG side"), protection.unwanted.towards),
        (format!("{rule}, unwanted emissions alone, opposite side"), protection.unwanted.away),
        (format!("{rule}, selectivity part alone, POCSAG side"), protection.selectivity.towards),
        (format!("{rule}, selectivity part alone, opposite side"), protection.selectivity.away),
        (format!("{rule}, total interference, POCSAG side"), protection.interference.towards),
        (format!("{rule}, total interference, opposite side"), protection.interference.away),
        ("Blocking, both sides".to_owned(), protection.blocking),
    ];
    if model.noise().is_none()
    {
        rows.push((format!("C/I, hypothetical pager at C = {edge} dBm"), protection.edge));
    }
    let rows = rows.into_iter().map(|(name, limit)| view!
    {
        <tr><th scope="row">{name}</th><td>{reach(limit)}</td><td>{flags(limit)}</td></tr>
    });
    let limiting = |reach| mechanism(protection.limiting(reach));
    let attenuation = study.dab.axis_attenuation.value() + study.dab.vertical_attenuation.value();
    let conclusion = format!(
        "Limiting mechanism on the line of the two sites, {} km apart, antenna pattern attenuation \
         {} dB: {} on the POCSAG side, {} on the opposite side.",
        number(study.separation.value() / 1e3, 3),
        number(attenuation, 2),
        limiting(Reach::Towards),
        limiting(Reach::Away),
    );
    view!
    {
        <table>
            <caption>"Protection distances from the DAB+ tower"</caption>
            <thead><tr>
                <th scope="col">"Criterion"</th><th scope="col">"Distance"</th>
                <th scope="col">"Validity flags at this distance"</th>
            </tr></thead>
            <tbody>{rows.collect_view()}</tbody>
        </table>
        <p>{conclusion}</p>
    }
}

/// Lists the flags of the study and of the inspected receiver.
fn validity(ready: &Ready, place: &Place) -> impl IntoView
{
    let study = study_flags(ready.entry.model().emissions());
    let point = point_flags(place.computed.domain);
    let raised = !(study.is_empty() && point.is_empty());
    let items = |flags: Vec<&'static str>| match flags.is_empty()
    {
        true => view! { <p>"None."</p> }.into_any(),
        false =>
        {
            let items = flags.into_iter().map(|flag| view! { <li>{flag}</li> });
            view! { <ul>{items.collect_view()}</ul> }.into_any()
        }
    };
    view!
    {
        <section class="validity" class:raised=raised aria-label="Validity flags">
            <h3>"Validity flags"</h3>
            <h4>"Whole study"</h4>
            {items(study)}
            <h4>"Inspected receiver"</h4>
            {items(point)}
        </section>
    }
}

/// Describes the elevation of the antennas whose heights are known.
fn elevation(ready: &Ready, place: &Place) -> Option<impl IntoView + use<>>
{
    let heights = ready.checked.heights;
    let propagation = ready.entry.study().propagation;
    let line = |name: &str, antenna: Option<Height>, ground: Option<Metres>|
    {
        let (antenna, receiver) = (antenna?, heights.receiver?);
        let Some(ground) = ground
        else
        {
            return Some(format!("{name}: too long for an elevation."));
        };
        let sight = Sight::new(antenna, receiver, ground, propagation);
        Some(format!(
            "{name}: elevation {:.1} deg from the receiver, {:.0} m between the antennas. This \
             length would add {:.2} dB of loss, not applied.",
            sight.elevation,
            sight.length,
            sight.unapplied_loss.value(),
        ))
    };
    if [heights.dab, heights.pocsag, heights.receiver].iter().all(Option::is_none)
    {
        return None;
    }
    let lines =
    [
        line("DAB+ link", heights.dab, Some(place.to_dab)),
        line("POCSAG link", heights.pocsag, place.to_pocsag),
    ];
    let mut lines: Vec<_> = lines.into_iter().flatten().collect();
    if lines.is_empty()
    {
        let missing = "An elevation needs the height of a transmitter and of the receiver.";
        lines.push(missing.to_owned());
    }
    let items = lines.into_iter().map(|line| view! { <li>{line}</li> });
    Some(view!
    {
        <section class="elevation">
            <h3>
                "Antenna heights, for information"
                {help("Antenna heights", "Heights above flat ground. They change no level, no \
                    distance and no map: the path loss model has no height term, and a higher mast \
                    may extend the real area at risk.")}
            </h3>
            <ul>{items.collect_view()}</ul>
        </section>
    })
}

/// Builds the fields that place the receiver.
pub(crate) fn receiver(w: Workspace) -> impl IntoView
{
    let on_map = Memo::new(move |_|
    {
        w.read(|study| study.geometry.placement == Placement::Coordinates)
    });
    let fields = move || match on_map.get()
    {
        true => view!
        {
            {decimal(w, label("geometry.receiver.latitude", "Latitude", "deg")
                .help("The receiver has a marker on the Map tab. Drag it to move the receiver."),
                |s| s.geometry.receiver[0], |s, x| s.geometry.receiver[0] = x)}
            {decimal(w, label("geometry.receiver.longitude", "Longitude", "deg"),
                |s| s.geometry.receiver[1], |s, x| s.geometry.receiver[1] = x)}
        }
        .into_any(),
        false => decimal(w, label("geometry.receiver_m", "Distance to the DAB+ tower", "m"),
            |s| s.geometry.receiver_m, |s, x| s.geometry.receiver_m = x).into_any(),
    };
    view!
    {
        <div class="where">
            <span>"Receiver"</span>
            {segments("Place of the receiver", PLACEMENTS,
                move |place| w.read(|study| study.geometry.placement == place), |_| false,
                move |place|
                {
                    w.edit(|study| study.geometry.placement = place);
                    w.forget(&["geometry.receiver"]);
                })}
            {fields}
        </div>
    }
}

/// Help of the radiated terms.
const TERMS: &str = "S is the rejection of the DAB+ block by the receiver filter: the selectivity \
                     plus the required C/I. ACLR is the DAB+ power over its unwanted emissions in \
                     the paging channel. ACIR is the DAB+ power over the total interference, with \
                     the selectivity part.";

/// Builds the results of a study.
pub(crate) fn view(ready: &Ready) -> AnyView
{
    let place = match place(&ready.checked, ready.entry.model())
    {
        Ok(place) => place,
        Err(error) => return view! { <p class="pad">{error.to_string()}</p> }.into_any(),
    };
    let verdict = match place.computed.exclusion()
    {
        None => "At this receiver, both criteria hold.".to_owned(),
        Some(found) => format!(
            "At this receiver, a pager may miss an alert. Lowest margin: {}.",
            mechanism(Some(found)),
        ),
    };
    let excluded = place.computed.exclusion().is_some();
    view!
    {
        <p>{place.text.clone()}</p>
        <p class="verdict" class:fails=excluded>{verdict}</p>
        {validity(ready, &place)}
        {criteria_table(ready, &place)}
        {distances(ready)}
        <div class="columns">
            {table("Radiated terms", Some(TERMS), radiated(ready))}
            {table("Received terms at this receiver", None, received(ready, &place))}
        </div>
        {elevation(ready, &place)}
    }
    .into_any()
}
