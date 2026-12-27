//! Web user interface.
//!
//! The page edits the inputs of one to three studies. `scenarios` validates
//! them, `physics` computes and `figures` draws, so the page shows the figures
//! of the report. No input reaches `physics` before its validation.

mod budget;
mod compare;
mod fields;
mod files;
mod form;
mod output;
mod sites;
mod state;
mod toolbar;

use leptos::prelude::*;

use crate::state::Workspace;

/// Builds the page.
fn app() -> impl IntoView
{
    match Workspace::new()
    {
        Ok(workspace) => page(workspace).into_any(),
        Err(error) => view! { <p class="error">{error.to_string()}</p> }.into_any(),
    }
}

/// Builds the page over its state.
fn page(workspace: Workspace) -> impl IntoView
{
    view!
    {
        <header>
            <h1>"DAB+ / POCSAG compatibility"</h1>
            {toolbar::view(workspace)}
        </header>
        <main>
            <section class="inputs" aria-label="Inputs">{form::view(workspace)}</section>
            <section class="results" aria-label="Results">{output::view(workspace)}</section>
        </main>
    }
}

fn main()
{
    mount_to_body(app);
}
