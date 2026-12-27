//! Web user interface.
//!
//! A tool with its settings on the left and its results on the right.
//! `scenarios` validates the inputs, `physics` computes and `figures` draws. No
//! input reaches `physics` before its validation.

mod budget;
mod chart;
mod compare;
mod fields;
mod files;
mod form;
mod names;
mod notes;
mod outcome;
mod readout;
mod sites;
mod state;
mod topbar;
mod view;

use leptos::prelude::*;

use crate::state::Workspace;

/// Builds the page.
fn app() -> impl IntoView
{
    match Workspace::new()
    {
        Ok(workspace) => page(workspace).into_any(),
        Err(error) => view! { <main class="page"><p>{error.to_string()}</p></main> }.into_any(),
    }
}

/// Builds the page over its state.
fn page(w: Workspace) -> impl IntoView
{
    let content = move || match w.notes.get()
    {
        true => notes::view(w).into_any(),
        false => view! { {view::view(w)} {form::view(w)} }.into_any(),
    };
    view!
    {
        {topbar::view(w)}
        {topbar::message(w)}
        {content}
    }
}

fn main()
{
    mount_to_body(app);
}
