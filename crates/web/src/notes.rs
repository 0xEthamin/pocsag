//! Notes: assumptions, sources, check against the course, files and licences.

use figures::{Entry, ExclusionMap, Style, assumptions, case_study, reach};
use leptos::prelude::*;
use physics::Case;
use scenarios::cases;

use crate::files;
use crate::outcome::{BACKGROUND, Line};
use crate::state::{Ready, Tab, Workspace};
use crate::view::{drawing, plot};

/// Returns the validated course case study.
fn course() -> Result<Entry, String>
{
    cases::case_study()
        .and_then(|named| Entry::new(named.name, named.receiver, named.mask, named.study))
        .map_err(|error| error.to_string())
}

/// Draws the map of the report.
fn map(ready: &Ready, case: Case) -> Result<String, String>
{
    let (dab, pocsag) = (ready.checked.dab, ready.checked.pocsag);
    ExclusionMap::new(&ready.entry, case, dab, pocsag, BACKGROUND)
        .map_err(|error| error.to_string())
        .and_then(|map| map.draw().map_err(|error| error.to_string()))
}

/// Builds a button that downloads a figure.
fn figure_file(name: &'static str, text: &'static str, svg: Result<String, String>) -> impl IntoView
{
    svg.ok().map(|svg| view!
    {
        <li><button type="button" class="link" on:click=move |_| files::download(name, &svg)>
            {text}
        </button></li>
    })
}

/// Builds the part that depends on the scenario on screen.
fn scenario(w: Workspace) -> AnyView
{
    let ready = match w.ready()
    {
        Ok(ready) => ready,
        Err(problem) => return view! { <p>"No result. " {problem.text()}</p> }.into_any(),
    };
    let case = if w.is_edge() { Case::Edge } else { Case::Geometry };
    let mut flags = Line::new(&ready.entry, case).flags;
    flags.sort_unstable();
    let flags = match flags.is_empty()
    {
        true => view! { <p>"None: the model covers every distance shown."</p> }.into_any(),
        false =>
        {
            let flags = flags.into_iter().map(|flag| view! { <li>{flag}</li> }).collect_view();
            view! { <ul>{flags}</ul> }.into_any()
        }
    };
    let lines = assumptions(&ready.entry).into_iter().map(|line| view! { <li>{line}</li> });
    let report = |tab| plot(tab, &ready.entry, Style::Report).unwrap_or(Err(String::new()));
    view!
    {
        <h2>{format!("Assumptions of this scenario: {}", ready.entry.name())}</h2>
        <ul>{lines.collect_view()}</ul>
        <h2>"Validity flags"</h2>
        {flags}
        <h2>"Map of the report"</h2>
        {drawing(map(&ready, case))}
        <h2>"Figures of this scenario, as in the report"</h2>
        <ul>
            {figure_file("spectrum.svg", "Spectrum (SVG)", report(Tab::Spectrum))}
            {figure_file("levels.svg", "Levels against distance (SVG)", report(Tab::Levels))}
            {figure_file("ratio.svg", "C/I or I/N against distance (SVG)", report(Tab::Ratio))}
        </ul>
    }
    .into_any()
}

/// Builds the check against the course.
fn check() -> impl IntoView
{
    let entry = course();
    let distance = entry.as_ref().map(|entry| reach(entry.model().protection().unwanted.towards));
    let distance = distance.unwrap_or_else(|_| "no result".to_owned());
    let svg = entry.and_then(|entry| case_study(&entry).map_err(|error| error.to_string()));
    view!
    {
        <h2>"Check against the course case study"</h2>
        <p>
            {format!(
                "With the inputs of the course, the tool finds {distance} where slide 13 reads \
                 370 m. Both count the unwanted emissions alone, with a C/I of 0 dB.",
            )}
        </p>
        <p>
            "Slide 11 prints -3.35 dBm for the DAB+ power in the paging channel, where the \
             arithmetic gives +4.61 dBm. The curves of slide 13 use the right value."
        </p>
        {drawing(svg)}
    }
}

/// Builds the page of notes.
pub(crate) fn view(w: Workspace) -> impl IntoView
{
    view!
    {
        <main class="page">
            <h2>"What the tool computes"</h2>
            <p>
                "It finds where a DAB+ transmitter in block 5A disturbs a POCSAG pager, and why. A \
                 pager is at risk where one of two criteria fails."
            </p>
            <ul>
                <li>
                    <b>"Blocking. "</b>
                    "The received DAB+ power exceeds the blocking level of the receiver."
                </li>
                <li>
                    <b>"Interference. "</b>
                    "The DAB+ energy in the paging channel is too strong for the wanted signal \
                     (C/I) or for the receiver noise (I/N). It adds the unwanted emissions of the \
                     transmitter and the part of the block that the receiver filter lets through."
                </li>
            </ul>
            <p>
                "At risk means that a limit is exceeded. It does not mean that every \
                 message is lost."
            </p>
            <h2>"What the results rest on"</h2>
            <ul>
                <li>
                    "The selectivity is the limit of EN 300 224 for pagers. The blocking levels \
                     are limits for base station receivers (EN 300 224) and land mobile \
                     receivers (EN 300 113). Applying them to a fire service pager is an \
                     assumption."
                </li>
                <li>"The blocking level is the same for any wanted signal (assumption)."</li>
                <li>
                    "The unwanted emissions are at the limit of the emission mask. A real \
                     transmitter can do better."
                </li>
                <li>
                    "The path loss depends on the distance alone, without terrain, buildings or \
                     fading."
                </li>
                <li>
                    "The distances are on the line of the two sites, without the antenna pattern. \
                     The area is on the map, with the antenna pattern."
                </li>
            </ul>
            {move || scenario(w)}
            {check()}
            <h2>"Credits"</h2>
            <ul>
                <li>"Maps: IGN, Licence Ouverte 2.0."</li>
                <li>"Site positions: OpenStreetMap contributors, ODbL."</li>
                <li>"Map display: Leaflet, BSD 2-Clause licence."</li>
                <li>"Font: Arimo, SIL Open Font License 1.1."</li>
            </ul>
        </main>
    }
}
