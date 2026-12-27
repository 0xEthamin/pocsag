//! Comparison of two scenarios, A and B. B is the scenario on screen.

use figures::{Style, mechanism, number, tables};
use leptos::prelude::*;
use physics::{Case, Contour, Limit};
use scenarios::input::{PathLoss, Rule, StudyInput};
use scenarios::presets;

use crate::form::eirp;
use crate::outcome::{View, decimals};
use crate::readout::Answer;
use crate::state::{Problem, Slot, Tab, Workspace, ready};
use crate::view::{drawing, metz_only, name, plot};
use crate::{files, sites};

/// Views that both sides can show.
const VIEWS: [Tab; 4] = [Tab::Map, Tab::Spectrum, Tab::Levels, Tab::Ratio];

/// Row of a table: name, A, B, and B minus A.
#[derive(Clone, Debug, PartialEq)]
struct Row
{
    name: &'static str,
    a: String,
    b: String,
    /// Difference, empty if the values are not numbers.
    difference: String,
}

/// Returns the unit of a difference: a difference of levels is a ratio.
fn difference_unit(unit: &str) -> &str
{
    if unit == "dBm" || unit == "dBi" { "dB" } else { unit }
}

/// Writes a difference with its sign.
fn difference(change: f64, digits: usize, unit: &str) -> String
{
    let size = format!("{:.digits$}", change.abs());
    if size.parse::<f64>().is_ok_and(|size| size == 0.0)
    {
        return "=".to_owned();
    }
    let sign = if change > 0.0 { "+" } else { "-" };
    format!("{sign}{size} {}", difference_unit(unit)).trim_end().to_owned()
}

/// Compares two texts.
fn words(name: &'static str, a: String, b: String) -> Row
{
    let difference = if a == b { "=".to_owned() } else { String::new() };
    Row { name, a, b, difference }
}

/// Hides the difference of two results that the calculation cannot bound.
fn unknown(row: Row) -> Row
{
    Row { difference: String::new(), ..row }
}

/// Compares two distances, from their values before rounding.
fn distances(name: &'static str, a: Limit, b: Limit) -> Row
{
    let row = words(name, figures::reach(a), figures::reach(b));
    match (a.contour, b.contour)
    {
        (Contour::At(a), Contour::At(b)) =>
        {
            Row { difference: difference(b.value() - a.value(), 0, "m"), ..row }
        }
        (Contour::BeyondRange, _) | (_, Contour::BeyondRange) => unknown(row),
        _ => row,
    }
}

/// Lists the results.
fn results(a: &Answer, b: &Answer) -> Vec<Row>
{
    let cause = |answer: &Answer| mechanism(answer.line.cause).to_owned();
    let size = |answer: &Answer| answer.area.as_ref().map(|area| area.size_text())
        .unwrap_or_else(|_| "no map".to_owned());
    let area = words("Area at risk", size(a), size(b));
    let sizes = [a, b].map(|answer| answer.area.as_ref().ok().and_then(|area| area.size));
    let area = match sizes
    {
        [Some(a), Some(b)] => Row
        {
            difference: difference(b - a, decimals(a.max(b)), "km\u{b2}"),
            ..area
        },
        _ => unknown(area),
    };
    vec![
        distances("Protection distance", a.line.farthest, b.line.farthest),
        words("Limited by", cause(a), cause(b)),
        area,
        distances("Blocking", a.line.blocking, b.line.blocking),
        distances("Interference behind the tower", a.line.away, b.line.away),
        distances("Interference towards POCSAG", a.line.towards, b.line.towards),
    ]
}

/// Lists what limits the trust in the results of a side.
fn warnings(side: &str, answer: &Answer) -> Vec<String>
{
    answer.warnings().into_iter().map(|text| format!("{side}: {text}")).collect()
}

/// Value of a setting.
enum Setting
{
    Number(f64, &'static str),
    Text(String),
}

/// Lists the settings that enter a result, in the order of the page.
fn settings(study: &StudyInput) -> Vec<(&'static str, Setting)>
{
    use Setting::{Number, Text};
    let case_1 = presets::reference().ok().and_then(|reference| reference.study.into_iter().next());
    let mask = if case_1.is_some_and(|reference| reference.mask == study.mask)
    {
        "Case 1"
    }
    else if study.mask == presets::mask_case_4()
    {
        "Case 4"
    }
    else
    {
        "Edited"
    };
    let pattern = &study.dab.pattern_db;
    let receiver = &study.receiver;
    let (selectivity, geometry, criterion) =
        (&receiver.selectivity, &study.geometry, &study.criterion);
    let optional = |value: Option<f64>| match value
    {
        Some(value) => Number(value, "dB"),
        None => Text("none".to_owned()),
    };
    vec![
        ("DAB+ power", Number(study.dab.conducted_w, "W")),
        ("DAB+ EIRP", Number(eirp(study), "dBm")),
        ("DAB+ antenna gain", Number(study.dab.gain_dbi, "dBi")),
        ("DAB+ frequency", Number(study.dab.centre_mhz, "MHz")),
        ("DAB+ bandwidth", Number(study.dab.bandwidth_mhz, "MHz")),
        ("DAB+ vertical loss", Number(study.dab.vertical_attenuation_db, "dB")),
        ("DAB+ loss on the line", Number(study.dab.axis_attenuation_db, "dB")),
        ("DAB+ antenna pattern", Text(match pattern.iter().all(|value| *value == 0.0)
        {
            true => "same all round".to_owned(),
            false => format!("mean loss {:.2} dB", pattern.iter().sum::<f64>() / 36.0),
        })),
        ("Emission mask", Text(mask.to_owned())),
        ("Mask measured in", Number(study.mask.reference_khz, "kHz")),
        ("Receiver limits", Text(receiver.origin.clone())),
        ("Blocking level", Number(receiver.blocking_dbm, "dBm")),
        ("Blocking tested from", Number(receiver.blocking_from_mhz, "MHz")),
        ("Blocking tested to", Number(receiver.blocking_to_mhz, "MHz")),
        ("Selectivity", match selectivity[..]
        {
            [[_, value]] => Number(value, "dB"),
            _ => Text(format!("curve of {} points", selectivity.len())),
        }),
        ("Sensitivity", Number(receiver.sensitivity_dbm, "dBm")),
        ("Receiver antenna gain", Number(receiver.gain_dbi, "dBi")),
        ("POCSAG frequency", Number(study.pocsag.frequency_mhz, "MHz")),
        ("POCSAG bandwidth", Number(study.pocsag.bandwidth_khz, "kHz")),
        ("POCSAG power", Number(study.pocsag.power_w, "W")),
        ("POCSAG antenna gain", Number(study.pocsag.gain_dbi, "dBi")),
        ("Site separation", Number(geometry.separation_km, "km")),
        ("DAB+ latitude", Number(geometry.dab[0], "deg")),
        ("DAB+ longitude", Number(geometry.dab[1], "deg")),
        ("POCSAG latitude", Number(geometry.pocsag[0], "deg")),
        ("POCSAG longitude", Number(geometry.pocsag[1], "deg")),
        ("Path loss model", Text(match study.propagation.model
        {
            PathLoss::LogDistance => "log-distance".to_owned(),
            PathLoss::FreeSpace => "free space".to_owned(),
        })),
        ("Path loss exponent", Number(study.propagation.exponent, "")),
        ("Distance d0", Number(study.propagation.reference_m, "m")),
        ("Protection criterion", Text(match criterion.rule
        {
            Rule::WantedRatio => "C/I".to_owned(),
            Rule::NoiseRatio => "I/N".to_owned(),
        })),
        ("Required C/I", Number(criterion.ratio_db, "dB")),
        ("Edge level", Number(criterion.edge_wanted_dbm, "dBm")),
        ("Noise figure", optional(criterion.noise_figure_db)),
        ("Highest I/N", optional(criterion.noise_ratio_db)),
    ]
}

/// Lists the settings that differ.
fn changes(a: &StudyInput, b: &StudyInput) -> Vec<Row>
{
    let text = |setting: &Setting| match setting
    {
        Setting::Number(value, unit) =>
        {
            format!("{} {unit}", number(*value, 6)).trim_end().to_owned()
        }
        Setting::Text(text) => text.clone(),
    };
    let mut rows = Vec::new();
    for ((name, a), (_, b)) in settings(a).iter().zip(&settings(b))
    {
        let row = words(name, text(a), text(b));
        if row.a != row.b
        {
            let difference = match (a, b)
            {
                (Setting::Number(a, unit), Setting::Number(b, _)) =>
                {
                    let size = number((b - a).abs(), 6);
                    let sign = if b > a { "+" } else { "-" };
                    format!("{sign}{size} {}", difference_unit(unit)).trim_end().to_owned()
                }
                _ => String::new(),
            };
            rows.push(Row { difference, ..row });
        }
    }
    // These values can differ under the same text.
    let edited =
    [
        ("Points of the emission mask", a.mask.relative != b.mask.relative
            || a.mask.absolute != b.mask.absolute, "Emission mask"),
        ("Points of the selectivity curve", a.receiver.selectivity != b.receiver.selectivity,
            "Selectivity"),
        ("Points of the antenna pattern", a.dab.pattern_db != b.dab.pattern_db,
            "DAB+ antenna pattern"),
    ];
    for (name, differs, stated) in edited
    {
        if differs && !rows.iter().any(|row| row.name == stated)
        {
            let (a, b) = ("as set in A".to_owned(), "as set in B".to_owned());
            rows.push(Row { name, a, b, difference: String::new() });
        }
    }
    rows
}

/// Builds a table.
fn table(title: &'static str, rows: Vec<Row>) -> impl IntoView
{
    let is_empty = rows.is_empty();
    let rows = rows.into_iter().map(|row| (row.difference == "=", row)).map(|(same, row)| view!
    {
        <tr class:eq=same>
            <th scope="row">{row.name}</th>
            <td>{row.a}</td><td>{row.b}</td><td>{row.difference}</td>
        </tr>
    }).collect_view();
    view!
    {
        <table>
            <thead><tr>
                <th scope="col">{title}</th><th scope="col">"A"</th><th scope="col">"B"</th>
                <th scope="col">"B - A"</th>
            </tr></thead>
            <tbody>
                {rows}
                {is_empty.then(|| view!
                {
                    <tr><td colspan="4">"None. A and B use the same settings."</td></tr>
                })}
            </tbody>
        </table>
    }
}

/// Builds the choice of a scenario.
fn select
(
    w: Workspace,
    side: &'static str,
    chosen: impl Fn() -> Slot + Copy + Send + Sync + 'static,
    choose: impl Fn(Slot) + Copy + 'static,
) -> impl IntoView
{
    let options = move || w.slots().into_iter().enumerate().map(|(index, (slot, name))| view!
    {
        <option value=index.to_string() prop:selected=move || chosen() == slot>{name}</option>
    }).collect_view();
    let change = move |event|
    {
        let index = event_target_value(&event).parse::<usize>().ok();
        let slots = untrack(|| w.slots());
        if let Some((slot, _)) = index.and_then(|index| slots.get(index))
        {
            choose(*slot);
        }
    };
    view!
    {
        <label>{side}<select name=side on:change=change>{options}</select></label>
    }
}

/// Returns one view for the areas of all the answers.
pub(crate) fn shown(w: Workspace, answers: &[Memo<Result<Answer, Problem>>]) -> View
{
    let opening = View::opening(if w.is_edge() { Case::Edge } else { Case::Geometry });
    let view = |answer: &Memo<Result<Answer, Problem>>| answer.with(|answer|
    {
        answer.as_ref().ok()?.area.as_ref().ok().map(|area| area.view)
    });
    answers.iter().filter_map(view).fold(opening, View::larger)
}

/// Builds the view of one side.
fn side
(
    answer: Memo<Result<Answer, Problem>>,
    shown: RwSignal<Tab>,
    extent: Memo<String>,
) -> impl IntoView
{
    let zone = move || answer.with(|answer|
    {
        let area = answer.as_ref().ok().and_then(|answer| answer.area.as_ref().ok());
        area.map(|area| area.drawing.clone()).unwrap_or_default()
    });
    let places = move || answer.with(|answer|
    {
        answer.as_ref().map(|answer| sites::json(&answer.study)).unwrap_or_default()
    });
    let figure = move || match answer.get()
    {
        Err(problem) => view! { <p class="pad">"No result. " {problem.text()}</p> }.into_any(),
        Ok(answer) => match ready(&answer.study)
        {
            Ok(ready) => plot(shown.get(), &ready.entry, Style::HalfScreen).map(drawing).into_any(),
            Err(problem) => problem.text().into_any(),
        },
    };
    view!
    {
        <div class="side">
            <site-map data-fixed="" data-sites=places data-zone=zone
                data-view=move || extent.get()
                role="region" aria-label="Map" hidden=move || shown.get() != Tab::Map></site-map>
            {figure}
        </div>
    }
}

/// Offers the results of both scenarios as files.
fn downloads(a: &StudyInput, b: &StudyInput) -> impl IntoView + use<>
{
    let entries = [a, b].map(|study| ready(study).map(|ready| ready.entry).ok());
    let entries: Vec<_> = entries.into_iter().flatten().collect();
    let results = tables::studies(&entries).ok();
    let flags = tables::validity(&entries);
    view!
    {
        <p class="files">
            {results.map(|results| view!
            {
                <button type="button" class="link"
                    on:click=move |_| files::download("comparison.csv", &results)>
                    "Download the results (CSV)"
                </button>
            })}
            <button type="button" class="link"
                on:click=move |_| files::download("comparison-validity.csv", &flags)>
                "Download the validity flags (CSV)"
            </button>
        </p>
    }
}

/// Builds the comparison. `answer` holds the results of B.
pub(crate) fn view(w: Workspace, answer: Memo<Result<Answer, Problem>>) -> impl IntoView
{
    let shown = RwSignal::new(Tab::Map);
    let other = Memo::new(move |_|
    {
        let detail = "This scenario no longer exists";
        let missing = || Problem { field: None, detail: detail.to_owned() };
        let case = if w.is_edge() { Case::Edge } else { Case::Geometry };
        Answer::new(w.scenario(w.other.get()).ok_or_else(missing)?, case)
    });
    let tables = move || match (other.get(), answer.get())
    {
        (Ok(a), Ok(b)) => Some(view!
        {
            {[warnings("A", &a), warnings("B", &b)].concat().into_iter()
                .map(|text| view! { <p class="warning">{text}</p> }).collect_view()}
            {table("Results", results(&a, &b))}
            <div>
                {table("Settings that differ", changes(&a.study, &b.study))}
                {downloads(&a.study, &b.study)}
            </div>
        }),
        _ => None,
    };
    let views = VIEWS.map(|tab|
    {
        let is_on = move || shown.get() == tab;
        view!
        {
            <button type="button" aria-pressed=move || is_on().to_string()
                on:click=move |_| shown.set(tab)>{move || name(w, tab)}</button>
        }
    });
    let extent = Memo::new(move |_| self::shown(w, &[other, answer]).json());
    view!
    {
        <div class="compare" class:curves=move || shown.get() != Tab::Map>
            <div class="what">
                <span>"Show"</span>
                <div class="seg" role="group" aria-label="Show">
                    {views.into_iter().collect_view()}
                </div>
            </div>
            {move || metz_only(w, shown.get())}
            <div class="ab">
                {select(w, "A", move || w.other.get(), move |slot| w.other.set(slot))}
                {select(w, "B", move || w.slot(), move |slot| w.open(slot))}
                {side(other, shown, extent)}
                {side(answer, shown, extent)}
            </div>
            <div class="diff">{tables}</div>
        </div>
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::state::bases;

    fn compared(a: usize, b: usize) -> (Vec<Row>, Vec<Row>)
    {
        let studies = bases().unwrap();
        let answer = |index: usize|
        {
            Answer::new(studies[index].clone(), Case::Geometry).unwrap()
        };
        (results(&answer(a), &answer(b)), changes(&studies[a], &studies[b]))
    }

    fn row(name: &'static str, a: &str, b: &str, difference: &str) -> Row
    {
        Row { name, a: a.to_owned(), b: b.to_owned(), difference: difference.to_owned() }
    }

    #[test]
    fn four_kilowatts_differ_by_the_power_alone()
    {
        let (results, changes) = compared(0, 1);
        assert_eq!(results[0], row("Protection distance", "1669 m", "2360 m", "+691 m"));
        let area = row("Area at risk", "6.4 km\u{b2}", "12.8 km\u{b2}", "+6.4 km\u{b2}");
        assert_eq!(results[2], area);
        assert_eq!(changes, [
            row("DAB+ power", "1000 W", "4000 W", "+3000 W"),
            row("DAB+ EIRP", "69.15 dBm", "75.17 dBm", "+6.02 dB"),
        ]);
    }

    #[test]
    fn equal_scenarios_have_no_change()
    {
        let (results, changes) = compared(0, 0);
        assert!(changes.is_empty());
        assert!(results.iter().all(|row| row.difference == "="), "{results:?}");
    }

    /// Each of these edits shows, also under the same text.
    #[test]
    fn an_edited_list_is_a_change()
    {
        let study = bases().unwrap().remove(0);
        let edits: [fn(&mut StudyInput); 4] =
        [
            |study| study.mask.relative[1][1] += 1.0,
            |study| study.dab.pattern_db.swap(0, 9),
            |study| study.receiver.selectivity[0][0] += 1.0,
            |study| study.criterion.noise_figure_db = Some(9.0),
        ];
        for edit in edits
        {
            let mut edited = study.clone();
            edit(&mut edited);
            assert_eq!(changes(&study, &edited).len(), 1);
            let mut twice = edited.clone();
            twice.mask.relative[1][1] += 1.0;
            assert!(!changes(&edited, &twice).is_empty());
        }
    }

    #[test]
    fn unknown_results_are_not_equal()
    {
        let mut study = bases().unwrap().remove(0);
        study.dab.conducted_w = 1e6;
        study.mask.absolute[0][1] = 90.0;
        study.receiver.blocking_dbm = -90.0;
        let answer = Answer::new(study, Case::Geometry).unwrap();
        let area = &results(&answer, &answer)[2];
        assert_eq!((area.a.as_str(), area.difference.as_str()), ("larger than the map", ""));
    }

    #[test]
    fn a_result_out_of_domain_warns()
    {
        let mut study = bases().unwrap().remove(0);
        study.receiver.blocking_from_mhz = 1.05;
        let answer = Answer::new(study, Case::Geometry).unwrap();
        let warnings = warnings("A", &answer);
        assert!(warnings[0].starts_with("A: Outside the validity range"), "{warnings:?}");
    }

    #[test]
    fn a_difference_has_a_sign_and_the_unit_of_a_ratio()
    {
        assert_eq!(difference(-3.0, 2, "dBm"), "-3.00 dB");
        assert_eq!(difference(0.2, 0, "m"), "=");
    }
}
