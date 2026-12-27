//! Scenario files and choice of the study under edition.

use leptos::prelude::*;
use scenarios::{MAX_STUDIES, Scenario, ScenarioError, presets};
use web_sys::HtmlInputElement;

use crate::files;
use crate::state::Workspace;

/// Scenario of the report: label and content.
type Preset = (&'static str, fn() -> Result<Scenario, ScenarioError>);

/// Scenarios of the report.
const PRESETS: [Preset; 3] =
[
    ("1. Reference", presets::reference),
    ("2. DAB+ power", presets::power),
    ("3. Receiver", presets::receiver),
];

/// Asks before losing changes.
fn may_replace(workspace: Workspace) -> bool
{
    let question = "Replace the current scenario? Its changes are not in a file.";
    !workspace.is_modified() || window().confirm_with_message(question).unwrap_or(false)
}

/// Shows a scenario, or the reason to reject it.
fn open(workspace: Workspace, scenario: Result<Scenario, String>)
{
    match scenario
    {
        Ok(scenario) =>
        {
            workspace.message.set(format!("Loaded: {}", scenario.title));
            workspace.replace(scenario);
        }
        Err(error) => workspace.message.set(format!("Not loaded. {error}")),
    }
}

/// Reads the file that the user chose.
fn load(workspace: Workspace, input: &HtmlInputElement)
{
    let file = input.files().and_then(|files| files.get(0));
    if let Some(file) = file.filter(|_| may_replace(workspace))
    {
        files::load(&file, move |scenario| open(workspace, scenario));
    }
    // The same file can then be chosen again.
    input.set_value("");
}

/// Writes the scenario to a file.
fn save(workspace: Workspace)
{
    let saved = workspace
        .valid_scenario()
        .and_then(|scenario| files::save(&scenario));
    match saved
    {
        Ok(()) =>
        {
            workspace.mark_saved();
            workspace.message.set("Sent to the downloads of the browser".to_owned());
        }
        Err(error) => workspace.message.set(format!("Not saved. {error}")),
    }
}

/// Builds the buttons that choose the study under edition.
fn studies(workspace: Workspace) -> impl IntoView
{
    let buttons = move || workspace.names().into_iter().enumerate().map(|(index, name)|
    {
        let chosen = move || (workspace.current() == index).to_string();
        view!
        {
            <button aria-pressed=chosen on:click=move |_| workspace.select(index)>{name}</button>
        }
    }).collect_view();
    let count = move || workspace.names().len();
    view!
    {
        <div class="group" role="group" aria-label="Study to edit">
            <span>"Study"</span>
            {buttons}
            <button prop:disabled=move || count() == MAX_STUDIES title="Add a copy of this study"
                on:click=move |_| workspace.duplicate()>"Duplicate"</button>
            <button prop:disabled=move || count() == 1
                on:click=move |_| workspace.remove()>"Remove"</button>
        </div>
    }
}

/// Builds the toolbar.
pub(crate) fn view(workspace: Workspace) -> impl IntoView
{
    let presets = PRESETS.map(|(label, scenario)|
    {
        let click = move |_|
        {
            if may_replace(workspace)
            {
                open(workspace, scenario().map_err(|error| error.to_string()));
            }
        };
        view! { <button on:click=click>{label}</button> }
    });
    view!
    {
        <div class="toolbar">
            <div class="group" role="group" aria-label="Scenarios of the report">
                <span>"Report scenarios"</span>
                {presets.collect_view()}
            </div>
            <div class="group">
                <label>
                    "Scenario title "
                    <input type="text" name="title" autocomplete="off"
                        prop:value=move || workspace.title()
                        on:change=move |event| workspace.rename(event_target_value(&event))/>
                </label>
                <button on:click=move |_| save(workspace)>"Save file"</button>
                <label class="button">
                    "Load file"
                    <input type="file" name="file" accept=".toml"
                        on:change=move |event| load(workspace, &event_target(&event))/>
                </label>
            </div>
            {studies(workspace)}
            <p class="message" role="status">{move || workspace.message.get()}</p>
        </div>
    }
}
