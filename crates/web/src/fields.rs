//! Input fields. A field changes the scenario when its text can be read, and
//! marks itself unread otherwise.

use leptos::prelude::*;
use scenarios::input::StudyInput;

use crate::state::{Problem, Workspace};

/// Reads a decimal number.
pub(crate) fn number(text: &str) -> Option<f64>
{
    text.trim().parse().ok().filter(|value: &f64| value.is_finite())
}

/// Builds the button that explains `subject` in a bubble. `assets/help.js` shows
/// the bubble.
pub(crate) fn help(subject: &'static str, text: impl Into<String>) -> impl IntoView
{
    view!
    {
        <button type="button" class="q" aria-label=format!("Help: {subject}") data-tip=text.into()>
            "?"
        </button>
    }
}

/// Builds a row of buttons where one choice at most is on.
pub(crate) fn segments<T: Copy + Send + Sync + 'static>
(
    label: &'static str,
    choices: impl IntoIterator<Item = (T, &'static str)>,
    is_on: impl Fn(T) -> bool + Copy + Send + Sync + 'static,
    is_off_limits: impl Fn(T) -> bool + Copy + Send + Sync + 'static,
    choose: impl Fn(T) + Copy + Send + Sync + 'static,
) -> impl IntoView
{
    let buttons: Vec<_> = choices.into_iter().map(|(value, text)| view!
    {
        <button type="button" aria-pressed=move || is_on(value).to_string()
            prop:disabled=move || is_off_limits(value) on:click=move |_| choose(value)>
            {text}
        </button>
    }).collect();
    view! { <div class="seg" role="group" aria-label=label>{buttons}</div> }
}

/// Follows the text of a value. A value that changes elsewhere, such as on the
/// map, replaces the text of its field, which can then be read again.
fn shown
(
    workspace: Workspace,
    name: &'static str,
    get: impl Fn(&StudyInput) -> String + Copy + Send + Sync + 'static,
) -> Memo<String>
{
    let value = Memo::new(move |_| workspace.read(get));
    Effect::watch(move || value.get(), move |_, _, _| workspace.mark(name, None), false);
    Memo::new(move |_| workspace.unread(name).unwrap_or_else(|| value.get()))
}

/// Tells whether a field prevents a computation: its text cannot be read, or the
/// validation rejects its value.
fn is_wrong(workspace: Workspace, name: &'static str) -> bool
{
    workspace.unread(name).is_some()
        || workspace.valid().is_err_and(|problem|
        {
            problem.field.is_some_and(|field|
            {
                name == field || name.strip_prefix(field).is_some_and(|rest| rest.starts_with('.'))
            })
        })
}

/// States what is wrong with a field, next to it.
fn complaint(workspace: Workspace, name: &'static str, wrong: Memo<bool>) -> impl IntoView
{
    move || wrong.get().then(||
    {
        let problem = match workspace.unread(name)
        {
            Some(_) => Some(Problem::unread(name)),
            None => workspace.valid().err(),
        };
        let text = problem.map(|problem| problem.text());
        view! { <span class="complaint">{text}</span> }
    })
}

/// Name, label, help and unit of a field.
#[derive(Clone, Copy)]
pub(crate) struct Label
{
    /// Field of the scenario file.
    name: &'static str,
    text: &'static str,
    unit: &'static str,
    help: Option<&'static str>,
}

/// Describes a field without help.
pub(crate) const fn label(name: &'static str, text: &'static str, unit: &'static str) -> Label
{
    Label { name, text, unit, help: None }
}

impl Label
{
    /// Adds a help bubble.
    pub(crate) const fn help(self, help: &'static str) -> Self
    {
        Self { help: Some(help), ..self }
    }
}

/// Builds a line of text. `mode` is the keyboard of a touch screen.
fn line
(
    workspace: Workspace,
    label: Label,
    mode: &'static str,
    get: impl Fn(&StudyInput) -> String + Copy + Send + Sync + 'static,
    set: impl Fn(&str) -> bool + 'static,
) -> impl IntoView
{
    let Label { name, text, unit, help: tip } = label;
    let wrong = Memo::new(move |_| is_wrong(workspace, name));
    let shown = shown(workspace, name, get);
    let change = move |event|
    {
        let text = event_target_value(&event);
        let readable = set(&text);
        workspace.mark(name, (!readable).then_some(text));
    };
    let class = if mode == "text" { "r text" } else { "r" };
    view!
    {
        <div class=class class:wrong=wrong>
            <span><label for=name>{text}</label>{tip.map(|tip| help(text, tip))}</span>
            <input type="text" id=name name=name autocomplete="off" inputmode=mode
                aria-invalid=move || wrong.get().to_string()
                prop:value=shown on:change=change/>
            <span class="unit">{unit}</span>
            {complaint(workspace, name, wrong)}
        </div>
    }
}

/// Builds a number field.
pub(crate) fn decimal
(
    workspace: Workspace,
    label: Label,
    get: fn(&StudyInput) -> f64,
    set: fn(&mut StudyInput, f64),
) -> impl IntoView
{
    // A value computed from a rejected input can be infinite.
    let text = move |study: &StudyInput|
    {
        let value = get(study);
        if value.is_finite() { value.to_string() } else { String::new() }
    };
    line(workspace, label, "decimal", text, move |text|
    {
        let value = number(text);
        if let Some(value) = value
        {
            workspace.edit(|study| set(study, value));
        }
        value.is_some()
    })
}

/// Builds a number field that can stay empty.
pub(crate) fn optional
(
    workspace: Workspace,
    label: Label,
    get: fn(&StudyInput) -> Option<f64>,
    set: fn(&mut StudyInput, Option<f64>),
) -> impl IntoView
{
    let text = move |study: &StudyInput| get(study).map(|x| x.to_string()).unwrap_or_default();
    line(workspace, label, "decimal", text, move |text|
    {
        let value = number(text);
        let readable = value.is_some() || text.trim().is_empty();
        if readable
        {
            workspace.edit(|study| set(study, value));
        }
        readable
    })
}

/// Builds a text field.
pub(crate) fn text
(
    workspace: Workspace,
    label: Label,
    get: fn(&StudyInput) -> String,
    set: fn(&mut StudyInput, String),
) -> impl IntoView
{
    line(workspace, label, "text", get, move |text|
    {
        workspace.edit(|study| set(study, text.to_owned()));
        true
    })
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn numbers_use_a_decimal_point()
    {
        assert_eq!(number(" -37.5 "), Some(-37.5));
        for text in ["", "4,2", "1 000", "nan", "inf", "1e999", "12dB"]
        {
            assert_eq!(number(text), None, "{text}");
        }
    }
}
