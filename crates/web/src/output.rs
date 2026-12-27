//! Results: budget, figures, map and comparison.

use figures::{Basemap, Entry, ExclusionMap, METZ, case_study, levels, ratios, spectrum};
use leptos::prelude::*;
use physics::Case;
use scenarios::cases;

use crate::state::{Ready, Workspace, ready};
use crate::{budget, compare, files};

/// Background of the maps. The page serves the image of the report.
const BACKGROUND: Basemap = Basemap { href: "assets/basemap/plan.jpg", ..METZ };

/// View of the results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab
{
    Budget,
    Spectrum,
    Levels,
    Ratio,
    Map,
    Comparison,
    CaseStudy,
}

/// Views with their titles.
const TABS: [(Tab, &str); 7] =
[
    (Tab::Budget, "Link budget"),
    (Tab::Spectrum, "Mask and receiver"),
    (Tab::Levels, "Levels"),
    (Tab::Ratio, "C/I or I/N"),
    (Tab::Map, "Exclusion map"),
    (Tab::Comparison, "Comparison"),
    (Tab::CaseStudy, "Course check"),
];

/// Shows a figure, with a download button if `name` gives a file name.
///
/// `figures` escapes each text that it writes, so the markup is safe.
pub(crate) fn figure(svg: Result<String, String>, name: Option<&'static str>) -> AnyView
{
    match svg
    {
        Ok(svg) =>
        {
            let button = name.map(|name|
            {
                let copy = svg.clone();
                let click = move |_| files::download(name, &copy);
                view! { <button on:click=click>"Download the figure (SVG)"</button> }
            });
            view! { <div class="figure" inner_html=svg></div>{button} }.into_any()
        }
        Err(error) => view! { <p class="error">"No figure: " {error}</p> }.into_any(),
    }
}

/// Draws the exclusion map of a study.
pub(crate) fn exclusion_map(ready: &Ready, case: Case) -> AnyView
{
    let (dab, pocsag) = (ready.checked.dab, ready.checked.pocsag);
    let map = ExclusionMap::new(&ready.entry, case, dab, pocsag, BACKGROUND)
        .map_err(|error| error.to_string())
        .and_then(|map| map.draw().map_err(|error| error.to_string()));
    figure(map, None)
}

/// Builds the map with the choice of the wanted level.
fn map(ready: &Ready, edge: RwSignal<bool>) -> AnyView
{
    if ready.entry.model().noise().is_some()
    {
        return exclusion_map(ready, Case::Geometry);
    }
    let case = if edge.get() { Case::Edge } else { Case::Geometry };
    view!
    {
        <label class="check">
            <input type="checkbox" prop:checked=move || edge.get()
                on:change=move |event| edge.set(event_target_checked(&event))/>
            "Hypothetical pager at the edge of coverage: maximum permissible unwanted power"
        </label>
        {exclusion_map(ready, case)}
    }
    .into_any()
}

/// Draws the course case study, whatever the inputs.
fn course() -> AnyView
{
    let svg = cases::case_study()
        .and_then(|named| Entry::new(named.name, named.receiver, named.mask, named.study))
        .map_err(|error| error.to_string())
        .and_then(|entry| case_study(&entry).map_err(|error| error.to_string()));
    view!
    {
        <p>
            "Fixed inputs of the course. The tool finds 371 m where slide 13 reads 370 m. Both \
             count the unwanted emissions alone. The figure states the distances with the \
             selectivity part."
        </p>
        {figure(svg, Some("case_study.svg"))}
    }
    .into_any()
}

/// Builds the results.
pub(crate) fn view(workspace: Workspace) -> impl IntoView
{
    let tab = RwSignal::new(Tab::Budget);
    let edge = RwSignal::new(false);
    let buttons = TABS.map(|(value, title)|
    {
        let chosen = move || (tab.get() == value).to_string();
        view! { <button aria-pressed=chosen on:click=move |_| tab.set(value)>{title}</button> }
    });
    let content = move ||
    {
        let tab = tab.get();
        let shown = match tab
        {
            Tab::CaseStudy => return course(),
            Tab::Comparison => workspace.valid_scenario().map(|all| compare::view(&all)),
            _ => workspace.valid().and_then(|input| ready(&input)).map(|ready| match tab
            {
                Tab::Spectrum => figure(
                    spectrum(&ready.entry).map_err(|error| error.to_string()),
                    Some("spectrum.svg"),
                ),
                Tab::Levels => figure(
                    levels(&ready.entry).map_err(|error| error.to_string()),
                    Some("levels.svg"),
                ),
                Tab::Ratio => figure(
                    ratios(&ready.entry).map_err(|error| error.to_string()),
                    Some("ratio.svg"),
                ),
                Tab::Map => map(&ready, edge),
                _ => budget::view(&ready),
            }),
        };
        shown.unwrap_or_else(|error| view!
        {
            <p class="error" role="alert">"No result. " {error}</p>
        }.into_any())
    };
    view!
    {
        <div class="group" role="group" aria-label="View">{buttons.collect_view()}</div>
        <div class="content">{content}</div>
    }
}
