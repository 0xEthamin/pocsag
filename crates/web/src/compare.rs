//! Side by side comparison of the studies of a scenario.

use figures::{Palette, comparison, mechanism, number, point_flags, reach, study_flags, tables};
use leptos::prelude::*;
use physics::{Case, Reach};
use scenarios::Scenario;

use crate::files;
use crate::output::{exclusion_map, figure};
use crate::state::{Ready, ready};

/// Returns the attenuation of the DAB+ antenna on the line of the sites, in dB.
fn attenuation(ready: &Ready) -> f64
{
    let dab = &ready.entry.study().dab;
    dab.axis_attenuation.value() + dab.vertical_attenuation.value()
}

/// Lists the rows of the comparison: name, then one text per study.
fn rows(studies: &[Ready]) -> Vec<(&'static str, Vec<String>)>
{
    let protections: Vec<_> =
        studies.iter().map(|ready| ready.entry.model().protection()).collect();
    let each = |cell: &dyn Fn(&Ready) -> String| studies.iter().map(cell).collect::<Vec<_>>();
    let limit = |pick: fn(&physics::Protection) -> physics::Limit|
    {
        protections.iter().map(|protection|
        {
            let limit = pick(protection);
            let flags = point_flags(limit.domain);
            if flags.is_empty()
            {
                return reach(limit);
            }
            format!("{} (flags: {})", reach(limit), flags.join(", "))
        }).collect::<Vec<_>>()
    };
    let limiting = |reach: Reach|
    {
        protections.iter().map(|p| mechanism(p.limiting(reach)).to_owned()).collect::<Vec<_>>()
    };
    let unit = |value: f64, unit: &str| format!("{value:.2} {unit}");
    vec![
        ("DAB+ centre frequency", each(&|r|
        {
            format!("{} MHz", number(r.entry.study().dab.centre.value() / 1e6, 4))
        })),
        ("Conducted power", each(&|r| unit(r.entry.study().dab.conducted.value(), "dBm"))),
        ("Antenna pattern attenuation on the line", each(&|r| unit(attenuation(r), "dB"))),
        (
            "DAB+ EIRP on the line",
            each(&|r| unit(r.entry.model().emissions().eirp.value() - attenuation(r), "dBm")),
        ),
        (
            "Unwanted emissions in the channel, EIRP on the line",
            each(&|r| unit(r.entry.model().emissions().unwanted.value() - attenuation(r), "dBm")),
        ),
        (
            "Filter rejection S",
            each(&|r| unit(r.entry.model().emissions().rejection.value(), "dB")),
        ),
        (
            "Blocking level",
            each(&|r| unit(r.entry.study().receiver.blocking.level.value(), "dBm")),
        ),
        ("Path loss exponent", each(&|r| unit(r.entry.study().propagation.exponent(), ""))),
        (
            "Distance between the sites",
            each(&|r| unit(r.entry.study().separation.value() / 1e3, "km")),
        ),
        ("Criterion on the interference", each(&|r| match r.entry.study().criterion.noise
        {
            Some(noise) => format!("I/N, at most {:.2} dB", noise.ratio.value()),
            None => format!("C/I, at least {:.2} dB", r.entry.study().criterion.ratio.value()),
        })),
        ("Interference criterion, POCSAG side", limit(|p| p.interference.towards)),
        ("Interference criterion, opposite side", limit(|p| p.interference.away)),
        ("Blocking, both sides", limit(|p| p.blocking)),
        (
            "Maximum permissible unwanted power",
            each(&|r| unit(r.entry.model().edge_limit().value(), "dBm")),
        ),
        ("Distance for this power", limit(|p| p.edge)),
        ("Limiting mechanism on the line, POCSAG side", limiting(Reach::Towards)),
        ("Limiting mechanism on the line, opposite side", limiting(Reach::Away)),
        ("Validity flags of the study", each(&|r|
        {
            let flags = study_flags(r.entry.model().emissions());
            if flags.is_empty() { "none".to_owned() } else { flags.join(", ") }
        })),
    ]
}

/// Builds the comparison.
pub(crate) fn view(scenario: &Scenario) -> AnyView
{
    let studies: Result<Vec<_>, _> = scenario.study.iter().map(ready).collect();
    let studies = match studies
    {
        Ok(studies) => studies,
        Err(error) => return view! { <p class="error">{error}</p> }.into_any(),
    };
    let entries: Vec<_> = studies.iter().map(|ready| ready.entry.clone()).collect();
    let names = entries.iter().map(|entry| entry.name().to_owned());
    let names = names.map(|name| view! { <th scope="col">{name}</th> }).collect_view();
    let rows = rows(&studies).into_iter().map(|(name, cells)|
    {
        let cells = cells.into_iter().map(|cell| view! { <td>{cell}</td> }).collect_view();
        view! { <tr><th scope="row">{name}</th>{cells}</tr> }
    });
    let bars = comparison(&scenario.title, None, &entries, Palette::Distinct);
    let csv = tables::studies(&entries).map_err(|error| error.to_string());
    let csv_name = files::file_name(&scenario.title, "csv");
    let flags = tables::validity(&entries);
    let flags_name = files::file_name(&format!("{} validity", scenario.title), "csv");
    let export = match csv
    {
        Ok(csv) => view!
        {
            <button on:click=move |_| files::download(&csv_name, &csv)>
                "Download the results (CSV)"
            </button>
        }
        .into_any(),
        Err(error) => view! { <p class="error">{error}</p> }.into_any(),
    };
    let shown = RwSignal::new(false);
    let maps = move || shown.get().then(|| studies
        .iter()
        .map(|ready| exclusion_map(ready, Case::Geometry))
        .collect_view());
    view!
    {
        <table class="comparison">
            <caption>{scenario.title.clone()}</caption>
            <thead><tr><th scope="col">"Quantity"</th>{names}</tr></thead>
            <tbody>{rows.collect_view()}</tbody>
        </table>
        {export}
        <button on:click=move |_| files::download(&flags_name, &flags)>
            "Download the validity flags (CSV)"
        </button>
        {figure(bars.map_err(|error| error.to_string()), Some("comparison.svg"))}
        <label class="check">
            <input type="checkbox" prop:checked=move || shown.get()
                on:change=move |event| shown.set(event_target_checked(&event))/>
            "Draw the exclusion maps side by side"
        </label>
        <div class="maps">{maps}</div>
    }
    .into_any()
}
