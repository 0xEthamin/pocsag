//! Input fields. A field changes the study when its text can be read, and marks
//! itself unread otherwise.

use leptos::prelude::*;
use scenarios::input::{Pair, StudyInput};

use crate::state::Workspace;

/// Reads a decimal number.
fn number(text: &str) -> Option<f64>
{
    text.trim().parse().ok().filter(|value: &f64| value.is_finite())
}

/// Reads one point per line: offset, then level.
fn points(text: &str) -> Option<Vec<Pair>>
{
    let mut points = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty())
    {
        let mut values = line.split_whitespace().map(number);
        let (Some(offset), Some(level), None) = (values.next()?, values.next()?, values.next())
        else
        {
            return None;
        };
        points.push([offset, level]);
    }
    Some(points)
}

/// Writes one point per line.
fn point_lines(points: &[Pair]) -> String
{
    let lines: Vec<_> = points.iter().map(|[x, y]| format!("{x}  {y}")).collect();
    lines.join("\n")
}

/// Reads a list of numbers.
fn list(text: &str) -> Option<Vec<f64>>
{
    text.split_whitespace().map(number).collect()
}

/// Writes a list of numbers, nine per line.
fn list_lines(values: &[f64]) -> String
{
    let lines = values.chunks(9).map(|row|
    {
        row.iter().map(f64::to_string).collect::<Vec<_>>().join("  ")
    });
    lines.collect::<Vec<_>>().join("\n")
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

/// Builds a line of text. `name` is the field of the scenario file.
fn line
(
    workspace: Workspace,
    name: &'static str,
    label: &'static str,
    unit: &'static str,
    get: impl Fn(&StudyInput) -> String + Copy + Send + Sync + 'static,
    set: impl Fn(&str) -> bool + 'static,
) -> impl IntoView
{
    let unread = move || workspace.unread(name).is_some();
    let shown = shown(workspace, name, get);
    let change = move |event|
    {
        let text = event_target_value(&event);
        let readable = set(&text);
        workspace.mark(name, (!readable).then_some(text));
    };
    view!
    {
        <label class="field" class:unread=unread>
            <span>{label}</span>
            <input type="text" name=name autocomplete="off"
                aria-invalid=move || unread().to_string()
                prop:value=shown on:change=change/>
            <span class="unit">{unit}</span>
        </label>
    }
}

/// Builds a number field.
pub(crate) fn decimal
(
    workspace: Workspace,
    name: &'static str,
    label: &'static str,
    unit: &'static str,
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
    line(workspace, name, label, unit, text, move |text|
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
    name: &'static str,
    label: &'static str,
    unit: &'static str,
    get: fn(&StudyInput) -> Option<f64>,
    set: fn(&mut StudyInput, Option<f64>),
) -> impl IntoView
{
    let text = move |study: &StudyInput| get(study).map(|x| x.to_string()).unwrap_or_default();
    line(workspace, name, label, unit, text, move |text|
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
    name: &'static str,
    label: &'static str,
    get: fn(&StudyInput) -> String,
    set: fn(&mut StudyInput, String),
) -> impl IntoView
{
    line(workspace, name, label, "", get, move |text|
    {
        workspace.edit(|study| set(study, text.to_owned()));
        true
    })
}

/// Builds a block of lines.
fn block
(
    workspace: Workspace,
    name: &'static str,
    label: &'static str,
    rows: &'static str,
    get: impl Fn(&StudyInput) -> String + Copy + Send + Sync + 'static,
    set: impl Fn(&str) -> bool + 'static,
) -> impl IntoView
{
    let unread = move || workspace.unread(name).is_some();
    let shown = shown(workspace, name, get);
    let change = move |event|
    {
        let text = event_target_value(&event);
        let readable = set(&text);
        workspace.mark(name, (!readable).then_some(text));
    };
    view!
    {
        <label class="block" class:unread=unread>
            <span>{label}</span>
            <textarea name=name rows=rows spellcheck="false"
                aria-invalid=move || unread().to_string()
                prop:value=shown on:change=change></textarea>
        </label>
    }
}

/// Builds a field for points, one per line.
pub(crate) fn curve
(
    workspace: Workspace,
    name: &'static str,
    label: &'static str,
    get: fn(&StudyInput) -> &Vec<Pair>,
    set: fn(&mut StudyInput, Vec<Pair>),
) -> impl IntoView
{
    block(workspace, name, label, "5", move |study| point_lines(get(study)), move |text|
    {
        let value = points(text);
        let readable = value.is_some();
        if let Some(value) = value
        {
            workspace.edit(|study| set(study, value));
        }
        readable
    })
}

/// Builds a field for a list of numbers.
pub(crate) fn numbers
(
    workspace: Workspace,
    name: &'static str,
    label: &'static str,
    get: fn(&StudyInput) -> &Vec<f64>,
    set: fn(&mut StudyInput, Vec<f64>),
) -> impl IntoView
{
    block(workspace, name, label, "4", move |study| list_lines(get(study)), move |text|
    {
        let value = list(text);
        let readable = value.is_some();
        if let Some(value) = value
        {
            workspace.edit(|study| set(study, value));
        }
        readable
    })
}

/// Choice of a list: value, text, and whether the study allows it.
pub(crate) type Choice<T> = (T, &'static str, fn(&StudyInput) -> bool);

/// Builds a list of choices.
pub(crate) fn choice<T: Copy + PartialEq + Send + Sync + 'static>
(
    workspace: Workspace,
    name: &'static str,
    label: &'static str,
    choices: &'static [Choice<T>],
    get: fn(&StudyInput) -> T,
    set: fn(&mut StudyInput, T),
) -> impl IntoView
{
    let change = move |event|
    {
        let index = event_target_value(&event).parse::<usize>().ok();
        if let Some((value, _, _)) = index.and_then(|index| choices.get(index))
        {
            workspace.edit(|study| set(study, *value));
        }
    };
    let options = choices.iter().enumerate().map(|(index, (value, text, allowed))|
    {
        let chosen = move || workspace.read(|study| get(study) == *value);
        let refused = move || !workspace.read(allowed);
        view!
        {
            <option value=index.to_string() prop:selected=chosen prop:disabled=refused>
                {*text}
            </option>
        }
    });
    view!
    {
        <label class="field">
            <span>{label}</span>
            <select name=name on:change=change>{options.collect_view()}</select>
        </label>
    }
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

    #[test]
    fn points_need_two_numbers_per_line()
    {
        let read = points("0.77 26\n\n 0.97\t71 ");
        assert_eq!(read, Some(vec![[0.77, 26.0], [0.97, 71.0]]));
        assert_eq!(points(&point_lines(&[[25.0, 70.0]])), Some(vec![[25.0, 70.0]]));
        assert_eq!(points(""), Some(Vec::new()));
        for text in ["1", "1 2 3", "1 x", "1 2 x"]
        {
            assert_eq!(points(text), None, "{text}");
        }
    }

    #[test]
    fn a_list_reads_back()
    {
        let values: Vec<_> = (0..36_i32).map(|index| f64::from(index) / 10.0).collect();
        assert_eq!(list(&list_lines(&values)), Some(values));
        assert_eq!(list("1 a"), None);
    }
}
