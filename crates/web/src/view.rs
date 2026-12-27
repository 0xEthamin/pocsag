//! Views of the results: map, plots, link budget and comparison.

use figures::{Entry, Style, Zone};
use leptos::ev::KeyboardEvent;
use leptos::html::Div;
use leptos::prelude::*;
use physics::Case;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

use crate::fields::{help, segments};
use crate::readout::{self, Answer};
use crate::state::{Problem, Ready, Tab, Workspace};
use crate::{budget, compare, sites};

/// Views, in the order of the tabs.
const TABS: [Tab; 6] =
    [Tab::Map, Tab::Spectrum, Tab::Levels, Tab::Ratio, Tab::Budget, Tab::Compare];

/// Returns the name of a view. The criterion names one of the plots.
pub(crate) fn name(workspace: Workspace, tab: Tab) -> &'static str
{
    match tab
    {
        Tab::Map => "Map",
        Tab::Spectrum => "Spectrum",
        Tab::Levels => "Levels",
        Tab::Ratio if workspace.has_noise_rule() => "I/N",
        Tab::Ratio => "C/I",
        Tab::Budget => "Link budget",
        Tab::Compare => "Compare",
    }
}

/// Draws the plot of a view, if it is a plot.
pub(crate) fn plot(tab: Tab, entry: &Entry, style: Style) -> Option<Result<String, String>>
{
    let drawn = match tab
    {
        Tab::Spectrum => figures::spectrum(entry, style).map_err(|error| error.to_string()),
        Tab::Levels => figures::levels(entry, style).map_err(|error| error.to_string()),
        Tab::Ratio => figures::ratios(entry, style).map_err(|error| error.to_string()),
        Tab::Map | Tab::Budget | Tab::Compare => return None,
    };
    Some(drawn)
}

/// Shows a drawing. `figures` escapes each text that it writes, so the markup is
/// safe.
pub(crate) fn drawing(svg: Result<String, String>) -> AnyView
{
    match svg
    {
        Ok(svg) => view! { <div class="drawing" inner_html=svg></div> }.into_any(),
        Err(error) => view! { <p class="warning">"No figure: " {error} "."</p> }.into_any(),
    }
}

/// Tells that a view keeps the signal of Metz while the key figures are those of
/// the edge of coverage.
pub(crate) fn metz_only(w: Workspace, tab: Tab) -> Option<impl IntoView>
{
    let is_kept = matches!(tab, Tab::Levels | Tab::Ratio | Tab::Budget);
    (is_kept && w.is_edge()).then(|| view!
    {
        <p class="warning">
            "This view keeps the paging signal computed for the Metz site, not the coverage edge."
        </p>
    })
}

/// Explains the colours of the map.
fn legend(zones: &[Zone]) -> impl IntoView + use<>
{
    let last = zones.len().saturating_sub(1);
    let rows = zones.iter().enumerate().map(|(index, zone)|
    {
        let (class, text) = match zone
        {
            Zone::Blocking => ("z-blocking", "Blocking only"),
            Zone::Interference => ("z-interference", "Interference only"),
            Zone::Both => ("z-both", "Blocking and interference"),
        };
        let tip = (index == last).then(|| help("Colours of the map", "Two separate problems. \
            Blocking: the DAB+ signal is so strong that it overloads the receiver. Interference: \
            DAB+ energy reaches the paging channel and covers the message. Either one is enough to \
            disturb paging. The colour gives the cause."));
        view! { <li><i class=class></i>{text}{tip}</li> }
    }).collect_view();
    view! { <ul class="key">{rows}</ul> }
}

/// Builds the choice of the wanted signal.
fn signal(w: Workspace) -> impl IntoView
{
    view!
    {
        <div class="signal">
            <span>
                "Paging signal"
                {help("Paging signal", "Metz site: the level computed from the POCSAG site. \
                    Coverage edge: a hypothetical pager, not in Metz, that receives the weakest \
                    useful level everywhere (the edge level of the settings). A weak signal is \
                    easier to cover, so interference reaches farther. It has no effect with the \
                    I/N criterion.")}
            </span>
            {segments("Paging signal", [(false, "Metz site"), (true, "Coverage edge")],
                move |edge| w.is_edge() == edge, move |edge| edge && w.has_noise_rule(),
                move |edge| w.set_edge(edge))}
        </div>
    }
}

/// Builds the tabs. The arrow keys move between them.
fn tabs(w: Workspace) -> impl IntoView
{
    let list = NodeRef::<Div>::new();
    let key = move |event: KeyboardEvent|
    {
        let now = TABS.iter().position(|tab| *tab == w.tab.get_untracked()).unwrap_or(0);
        let next = match event.key().as_str()
        {
            "ArrowRight" => (now + 1) % TABS.len(),
            "ArrowLeft" => (now + TABS.len() - 1) % TABS.len(),
            "Home" => 0,
            "End" => TABS.len() - 1,
            _ => return,
        };
        event.prevent_default();
        if let Some(tab) = TABS.get(next)
        {
            w.tab.set(*tab);
        }
        let button = u32::try_from(next).ok()
            .and_then(|next| list.get_untracked()?.children().item(next))
            .and_then(|button| button.dyn_into::<HtmlElement>().ok());
        if let Some(button) = button
        {
            // The tab is on even if the focus stays behind.
            let _ = button.focus();
        }
    };
    let buttons = TABS.map(|tab|
    {
        let is_on = move || w.tab.get() == tab;
        view!
        {
            <button type="button" role="tab" id=format!("tab-{tab:?}") aria-controls="pane"
                aria-selected=move || is_on().to_string()
                tabindex=move || if is_on() { "0" } else { "-1" }
                on:click=move |_| w.tab.set(tab)>
                {move || name(w, tab)}
            </button>
        }
    });
    view!
    {
        <div class="bar">
            <div class="tabs" role="tablist" aria-label="Results" node_ref=list on:keydown=key>
                {buttons.into_iter().collect_view()}
            </div>
            {signal(w)}
        </div>
    }
}

/// Builds a part of a view from the scenario on screen.
fn from_ready(w: Workspace, build: impl Fn(&Ready) -> AnyView) -> AnyView
{
    match w.ready()
    {
        Ok(ready) => build(&ready),
        Err(problem) => view! { <p class="pad">"No result. " {problem.text()}</p> }.into_any(),
    }
}

/// Builds the results.
pub(crate) fn view(w: Workspace) -> impl IntoView
{
    let answer = Memo::new(move |_| -> Result<Answer, Problem>
    {
        let case = if w.is_edge() { Case::Edge } else { Case::Geometry };
        Answer::new(w.valid()?, case)
    });
    let zone = move || answer.with(|answer|
    {
        let area = answer.as_ref().ok().and_then(|answer| answer.area.as_ref().ok());
        area.map(|area| area.drawing.clone()).unwrap_or_default()
    });
    let shown = Memo::new(move |_| compare::shown(w, &[answer]).json());
    let shown = move || shown.get();
    let key = move || answer.with(|answer|
    {
        let area = answer.as_ref().ok()?.area.as_ref().ok()?;
        (!area.zones.is_empty()).then(|| legend(&area.zones))
    });
    let content = move || match w.tab.get()
    {
        Tab::Map => ().into_any(),
        Tab::Compare => compare::view(w, answer).into_any(),
        Tab::Budget => view!
        {
            {move || metz_only(w, Tab::Budget)}
            <div class="budget">
                {budget::receiver(w)}
                {move || from_ready(w, budget::view)}
            </div>
        }
        .into_any(),
        tab => view!
        {
            <div class="plot">
                {move || metz_only(w, tab)}
                {move || from_ready(w, |ready|
                {
                    plot(tab, &ready.entry, Style::Screen).map(drawing).into_any()
                })}
            </div>
        }
        .into_any(),
    };
    view!
    {
        <main class:comparing=move || w.tab.get() == Tab::Compare>
            {readout::view(w, answer)}
            <section class="view">
                {tabs(w)}
                <div class="pane" id="pane" role="tabpanel"
                    aria-labelledby=move || format!("tab-{:?}", w.tab.get())>
                    <div class="map" hidden=move || w.tab.get() != Tab::Map>
                        {sites::view(w, zone, shown)}
                        {key}
                    </div>
                    {content}
                </div>
            </section>
        </main>
    }
}
