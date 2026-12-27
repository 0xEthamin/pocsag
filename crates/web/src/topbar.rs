//! Top bar: choice of the scenario, files and notes.

use leptos::prelude::*;
use scenarios::Scenario;
use web_sys::HtmlInputElement;

use crate::files;
use crate::state::{PICKED, Slot, USER, Workspace};

/// Reads the file that the user chose.
fn load(workspace: Workspace, input: &HtmlInputElement)
{
    let file = input.files().and_then(|files| files.get(0));
    if let Some(file) = file
    {
        files::load(&file, move |scenario| match scenario
        {
            Ok(scenario) => workspace.load(scenario),
            Err(error) => workspace.say(format!("File not loaded: {error}.")),
        });
    }
    // The same file can then be chosen again.
    input.set_value("");
}

/// Writes the scenario on screen to a file.
fn save(workspace: Workspace)
{
    let saved = untrack(|| workspace.valid()).map_err(|problem| problem.text()).and_then(|study|
    {
        let name = study.name.clone();
        files::save(&Scenario { title: name.clone(), study: vec![study] }).map(|()| name)
    });
    workspace.say(match saved
    {
        Ok(name) =>
        {
            let others = match untrack(|| workspace.has_others())
            {
                true => " The other scenarios of the loaded file are not in it.",
                false => "",
            };
            format!("Saved in the downloads of the browser: {name}.{others}")
        }
        Err(error) => format!("File not saved: {}.", error.trim_end_matches('.')),
    });
}

/// Builds the top bar.
pub(crate) fn view(w: Workspace) -> impl IntoView
{
    let names = w.slots().into_iter().take(PICKED).chain([(Slot::User, USER.to_owned())]);
    let pick = names.map(|(slot, name)|
    {
        let choose = move |_|
        {
            w.notes.set(false);
            w.open(slot);
        };
        view!
        {
            <button type="button" aria-pressed=move || (w.slot() == slot).to_string()
                on:click=choose>{name}</button>
        }
    }).collect_view();
    let notes = move ||
    {
        if w.notes.get() { "Back to the tool" } else { "Notes" }
    };
    view!
    {
        <header class="top">
            <h1>"DAB+ / POCSAG compatibility"</h1>
            <div class="scen" role="group" aria-label="Scenario">
                <div class="pick">{pick}</div>
                <button type="button" class="plain" on:click=move |_| save(w)>"Save"</button>
                <label class="plain">
                    "Load"
                    <input type="file" name="file" accept=".toml"
                        on:change=move |event| load(w, &event_target(&event))/>
                </label>
            </div>
            <button type="button" class="plain notes"
                on:click=move |_| w.notes.update(|notes| *notes = !*notes)>{notes}</button>
        </header>
    }
}

/// Builds the outcome of the last action, under the top bar.
pub(crate) fn message(w: Workspace) -> impl IntoView
{
    let content = move ||
    {
        let text = w.message.get();
        (!text.is_empty()).then(|| view!
        {
            <span>{text}</span>
            {move || w.can_undo().then(|| view!
            {
                <button type="button" class="plain" on:click=move |_| w.undo()>
                    "Undo the replacement"
                </button>
            })}
            <button type="button" class="plain" on:click=move |_| w.dismiss()>"Close"</button>
        })
    };
    view! { <div class="toast" role="status">{content}</div> }
}
