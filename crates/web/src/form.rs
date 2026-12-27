//! Settings of the scenario.

use leptos::prelude::*;
use scenarios::input::{MaskInput, Pair, PathLoss, ReceiverInput, Rule, StudyInput};
use scenarios::presets;

use crate::chart::{Chart, pattern, points};
use crate::fields::{decimal, help, label, optional, segments, text};
use crate::sites;
use crate::state::Workspace;

/// Stops of the power slider, in watts.
const POWERS: [f64; 6] = [100.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];

/// Highest conducted power of the relative limits of a mask, in watts.
const RELATIVE_UP_TO: f64 = 1000.0;

/// Limits up to 1 kW, below the conducted power.
const RELATIVE: Chart = Chart
{
    name: "mask.relative",
    title: "Emission mask up to 1 kW",
    axis: "Offset from the DAB+ centre (MHz)",
    labels: ("Offset (MHz)", "Attenuation (dB)"),
    unit: "dB",
    x: (0.5, 3.0),
    y: (0.0, 140.0),
    is_downward: true,
    digits: 2,
    class: "interference",
    channel,
    get: |study| &study.mask.relative,
    set: |study, points| set_mask(study, |mask| mask.relative = points),
};

/// Limits above 1 kW, as levels.
const ABSOLUTE: Chart = Chart
{
    name: "mask.absolute",
    title: "Emission mask above 1 kW",
    labels: ("Offset (MHz)", "Level (dBm)"),
    unit: "dBm",
    y: (-80.0, 40.0),
    is_downward: false,
    get: |study| &study.mask.absolute,
    set: |study, points| set_mask(study, |mask| mask.absolute = points),
    ..RELATIVE
};

/// Selectivity of the receiver.
const SELECTIVITY: Chart = Chart
{
    name: "receiver.selectivity",
    title: "Selectivity curve",
    axis: "Offset from the paging channel (kHz)",
    labels: ("Offset (kHz)", "Selectivity (dB)"),
    unit: "dB",
    x: (0.0, 1000.0),
    y: (0.0, 120.0),
    is_downward: false,
    digits: 0,
    class: "neutral",
    channel: |_| None,
    get: |study| &study.receiver.selectivity,
    set: |study, points| set_receiver(study, |receiver| receiver.selectivity = points),
};

/// Returns the offset between the two centres, in megahertz.
fn channel(study: &StudyInput) -> Option<f64>
{
    let offset = (study.dab.centre_mhz - study.pocsag.frequency_mhz).abs();
    offset.is_finite().then_some(offset)
}

/// Tells whether the scenario uses the relative limits of the mask.
fn is_relative(study: &StudyInput) -> bool
{
    study.dab.conducted_w <= RELATIVE_UP_TO
}

/// Returns the stop of the power slider that is nearest to a power, in decibels.
fn stop(power: f64) -> usize
{
    let gap = |stop: f64| (stop / power.max(f64::MIN_POSITIVE)).ln().abs();
    let stops = POWERS.iter().enumerate();
    stops.min_by(|one, other| gap(*one.1).total_cmp(&gap(*other.1))).map_or(0, |(index, _)| index)
}

/// Tells whether a study uses the selectivity and the blocking of a receiver.
fn has_limits(study: &StudyInput, limits: &ReceiverInput) -> bool
{
    let limits = ReceiverInput
    {
        sensitivity_dbm: study.receiver.sensitivity_dbm,
        gain_dbi: study.receiver.gain_dbi,
        height_m: study.receiver.height_m,
        ..limits.clone()
    };
    study.receiver == limits
}

/// Tells whether a pattern sends the same power in every direction.
fn is_round(pattern: &[f64]) -> bool
{
    pattern.iter().all(|value| *value == 0.0)
}

/// Tells whether the user gave the values that the I/N criterion needs.
fn has_noise(study: &StudyInput) -> bool
{
    study.criterion.noise_figure_db.is_some() && study.criterion.noise_ratio_db.is_some()
}

/// Returns the EIRP of the DAB+ block in dBm, to the hundredth.
pub(crate) fn eirp(study: &StudyInput) -> f64
{
    let level = 10.0 * study.dab.conducted_w.log10() + 30.0 + study.dab.gain_dbi;
    (level * 100.0).round() / 100.0
}

/// Sets the conducted power that gives an EIRP with the present gain, to the
/// microwatt.
fn set_eirp(study: &mut StudyInput, eirp: f64)
{
    let watts = 10.0_f64.powf((eirp - study.dab.gain_dbi - 30.0) / 10.0);
    study.dab.conducted_w = (watts * 1e6).round() / 1e6;
}

/// Source of the values that the user changed.
const USER: &str = "values entered by the user";

/// Changes the mask. Its former source no longer describes it.
fn set_mask(study: &mut StudyInput, change: impl FnOnce(&mut MaskInput))
{
    let before = study.mask.clone();
    change(&mut study.mask);
    if study.mask != before
    {
        study.mask.origin = USER.to_owned();
    }
}

/// Changes the receiver. Its former source no longer describes it.
fn set_receiver(study: &mut StudyInput, change: impl FnOnce(&mut ReceiverInput))
{
    let before = study.receiver.clone();
    change(&mut study.receiver);
    if study.receiver != before
    {
        study.receiver.origin = USER.to_owned();
    }
}

/// Builds a group of settings. `more` holds the settings that change less often.
fn group
(
    title: &'static str,
    tip: Option<&'static str>,
    is_open: bool,
    fields: impl IntoView,
    more: Option<AnyView>,
) -> impl IntoView
{
    let more = more.map(|more| view!
    {
        <details class="more">
            <summary>"More"</summary>
            <div class="f">{more}</div>
        </details>
    });
    view!
    {
        <details class="g" open=is_open>
            <summary><h2>{title}</h2>{tip.map(|tip| help(title, tip))}</summary>
            <div class="f">{fields}{more}</div>
        </details>
    }
}

/// Builds the settings of the DAB+ transmitter.
fn dab(w: Workspace) -> impl IntoView
{
    let power = Memo::new(move |_| w.read(|study| study.dab.conducted_w));
    let slide = move |event|
    {
        let index = event_target_value(&event).parse::<usize>().ok();
        if let Some(power) = index.and_then(|index| POWERS.get(index))
        {
            w.edit(|study| study.dab.conducted_w = *power);
        }
    };
    let fields = view!
    {
        {decimal(w, label("dab.conducted_w", "Power", "W"),
            |s| s.dab.conducted_w, |s, x| s.dab.conducted_w = x)}
        <input type="range" min="0" max=(POWERS.len() - 1).to_string() step="1"
            aria-label="DAB+ power" aria-valuetext=move || format!("{} W", power.get())
            prop:value=move || stop(power.get()).to_string() on:input=slide/>
        {decimal(w, label("eirp", "EIRP", "dBm")
            .help("Power sent in the strongest direction, with the antenna gain. A new EIRP \
                   changes the power and keeps the gain."), eirp, set_eirp)}
        {decimal(w, label("dab.gain_dbi", "Antenna gain", "dBi")
            .help("Net gain: the antenna gain minus the cable loss."),
            |s| s.dab.gain_dbi, |s, x| s.dab.gain_dbi = x)}
        {decimal(w, label("dab.centre_mhz", "Frequency", "MHz"),
            |s| s.dab.centre_mhz, |s, x| s.dab.centre_mhz = x)}
    };
    let more = view!
    {
        {decimal(w, label("dab.bandwidth_mhz", "Bandwidth", "MHz"),
            |s| s.dab.bandwidth_mhz, |s, x| s.dab.bandwidth_mhz = x)}
        {optional(w, label("dab.height_m", "Antenna height", "m").help(HEIGHT),
            |s| s.dab.height_m, |s, x| s.dab.height_m = x)}
        {decimal(w, label("dab.vertical_attenuation_db", "Vertical loss", "dB")
            .help("Loss of the vertical antenna pattern. One value for every distance."),
            |s| s.dab.vertical_attenuation_db, |s, x| s.dab.vertical_attenuation_db = x)}
        {decimal(w, label("dab.axis_attenuation_db", "Loss on the line", "dB")
            .help("Antenna loss applied to the distances along the line of the two sites. The \
                   course uses the full power: 0 dB."),
            |s| s.dab.axis_attenuation_db, |s, x| s.dab.axis_attenuation_db = x)}
    };
    group("DAB+ transmitter", None, true, fields, Some(more.into_any()))
}

/// Help of the antenna heights.
const HEIGHT: &str = "Optional, for information. The path loss model of the course has no height \
                      term, so a height changes no level and no distance. The link budget shows \
                      the elevation angle.";

/// Builds the horizontal pattern of the DAB+ antenna.
fn antenna(w: Workspace, metz: Vec<f64>) -> impl IntoView
{
    let metz = StoredValue::new(metz);
    let is_on = move |round: bool| w.read(|study|
    {
        let pattern = &study.dab.pattern_db;
        if round { is_round(pattern) } else { metz.with_value(|metz| metz == pattern) }
    });
    let choose = move |round: bool|
    {
        let pattern = metz.with_value(|m| if round { vec![0.0; m.len()] } else { m.clone() });
        w.edit(|study| study.dab.pattern_db = pattern);
    };
    let fields = view!
    {
        {segments("Antenna pattern", [(false, "Metz antenna"), (true, "Same all round")],
            is_on, |_| false, choose)}
        {pattern(w, "The antenna does not send the same power in every direction. The outer circle \
            is full power. A point closer to the centre is a weaker direction. Values of the Metz \
            antenna: course case study, slide 7. Drag a point to change it. The map uses this \
            pattern, the distances on the line do not.")}
    };
    group("DAB+ antenna pattern", None, false, fields, None)
}

/// Builds the emission mask.
fn mask(w: Workspace, case_1: MaskInput) -> impl IntoView
{
    let masks = StoredValue::new([case_1, presets::mask_case_4()]);
    let is_on = move |index: usize| w.read(|study|
    {
        masks.with_value(|masks| masks.get(index) == Some(&study.mask))
    });
    let choose = move |index: usize|
    {
        if let Some(mask) = masks.with_value(|masks| masks.get(index).cloned())
        {
            w.set_mask(mask);
        }
    };
    let used = Memo::new(move |_| w.read(is_relative));
    // Column that the user asks to see. The one in use returns with the power.
    let asked = w.mask_column;
    Effect::watch(move || used.get(), move |_, _, _| asked.set(None), false);
    let shown = Memo::new(move |_| asked.get().unwrap_or_else(|| used.get()));
    let editor = move ||
    {
        let relative = shown.get();
        let chart = if relative { RELATIVE } else { ABSOLUTE };
        let is_empty = Memo::new(move |_| w.read(|study| (chart.get)(study).is_empty()));
        let range = if relative { "Limits up to 1 kW" } else { "Limits above 1 kW" };
        let note = move || if used.get() == relative { "" } else { ", not used at this power" };
        view!
        {
            <p>{range}{note}</p>
            {move || match is_empty.get()
            {
                true => view! { <p>"No limit given. Choose case 1 or case 4."</p> }.into_any(),
                false => points(w, chart).into_any(),
            }}
        }
    };
    let fields = view!
    {
        {segments("Emission mask", [(0, "Case 1"), (1, "Case 4")], is_on, |_| false, choose)}
        {editor}
    };
    let more = view!
    {
        {segments("Limits to edit", [(true, "Up to 1 kW"), (false, "Above 1 kW")],
            move |relative| shown.get() == relative, |_| false,
            move |relative| asked.set(Some(relative)))}
        {decimal(w, label("mask.reference_khz", "Measured in", "kHz")
            .help("Bandwidth in which the limits hold. The calculation converts them to the \
                   paging channel."),
            |s| s.mask.reference_khz, |s, x| set_mask(s, |mask| mask.reference_khz = x))}
        {text(w, label("mask.origin", "Source", ""),
            |s| s.mask.origin.clone(), |s, x| s.mask.origin = x)}
    };
    let tip = "Limit of the signal that the DAB+ transmitter may leak outside its own block \
               (EN 302 077). Case 4 is stricter than case 1. The standard gives an attenuation up \
               to 1 kW and a level above. Drag a point to change it.";
    group("Emission mask", Some(tip), true, fields, Some(more.into_any()))
}

/// Reads the first point of the selectivity: its offset or its value.
fn first(study: &StudyInput, axis: usize) -> f64
{
    study.receiver.selectivity.first().map_or(f64::NAN, |point| point[axis])
}

/// Changes the first point of the selectivity.
fn set_first(study: &mut StudyInput, axis: usize, value: f64)
{
    set_receiver(study, |receiver|
    {
        if let Some(point) = receiver.selectivity.first_mut()
        {
            point[axis] = value;
        }
    });
}

/// Builds the settings of the receiver.
fn receiver(w: Workspace, limits: Vec<ReceiverInput>) -> impl IntoView
{
    let limits = StoredValue::new(limits);
    let is_on = move |index: usize| w.read(|study|
    {
        limits.with_value(|limits| limits.get(index).is_some_and(|l| has_limits(study, l)))
    });
    let choose = move |index: usize|
    {
        if let Some(limits) = limits.with_value(|limits| limits.get(index).cloned())
        {
            w.set_limits(&limits);
        }
    };
    let is_curve = Memo::new(move |_| w.read(|study| study.receiver.selectivity.len() > 1));
    let selectivity = move || match is_curve.get()
    {
        true => view!
        {
            <p>"Selectivity curve" {help("Selectivity curve", SELECTIVITY_TIP)}</p>
            {points(w, SELECTIVITY)}
        }
        .into_any(),
        false =>
        {
            let label = label("receiver.selectivity", "Selectivity", "dB").help(SELECTIVITY_TIP);
            decimal(w, label, |s| first(s, 1), |s, x| set_first(s, 1, x)).into_any()
        }
    };
    let bend = move |_|
    {
        w.edit(|study| set_receiver(study, |receiver| extend(&mut receiver.selectivity)));
        w.forget(&["receiver.selectivity"]);
    };
    let single = move || (!is_curve.get()).then(|| view!
    {
        {decimal(w, label("receiver.selectivity.offset", "Selectivity at", "kHz"),
            |s| first(s, 0), |s, x| set_first(s, 0, x))}
        <button type="button" class="link" on:click=bend>"Draw a selectivity curve"</button>
    });
    let fields = view!
    {
        {segments("Receiver limits", [(0, "EN 300 224"), (1, "EN 300 113")],
            is_on, |_| false, choose)}
        {decimal(w, label("receiver.blocking_dbm", "Blocking", "dBm")
            .help("DAB+ power above which the receiver overloads."),
            |s| s.receiver.blocking_dbm,
            |s, x| set_receiver(s, |receiver| receiver.blocking_dbm = x))}
        {selectivity}
        {decimal(w, label("receiver.sensitivity_dbm", "Sensitivity", "dBm")
            .help("Lowest paging signal that the receiver decodes."),
            |s| s.receiver.sensitivity_dbm, |s, x| s.receiver.sensitivity_dbm = x)}
    };
    let more = view!
    {
        {decimal(w, label("receiver.gain_dbi", "Antenna gain", "dBi"),
            |s| s.receiver.gain_dbi, |s, x| s.receiver.gain_dbi = x)}
        {single}
        {decimal(w, label("receiver.blocking_from_mhz", "Blocking from", "MHz")
            .help("Lowest offset of the blocking test in the standard."),
            |s| s.receiver.blocking_from_mhz,
            |s, x| set_receiver(s, |receiver| receiver.blocking_from_mhz = x))}
        {decimal(w, label("receiver.blocking_to_mhz", "Blocking to", "MHz")
            .help("Highest offset of the blocking test in the standard."),
            |s| s.receiver.blocking_to_mhz,
            |s, x| set_receiver(s, |receiver| receiver.blocking_to_mhz = x))}
        {optional(w, label("receiver.height_m", "Antenna height", "m").help(HEIGHT),
            |s| s.receiver.height_m, |s, x| s.receiver.height_m = x)}
        {text(w, label("receiver.origin", "Source", ""),
            |s| s.receiver.origin.clone(), |s, x| s.receiver.origin = x)}
    };
    let tip = "The selectivity is the ETSI limit for pagers (EN 300 224). The blocking levels are \
               limits for base station (EN 300 224) and land mobile (EN 300 113) receivers. \
               Applying them to a fire service pager is an assumption.";
    group("POCSAG receiver", Some(tip), true, fields, Some(more.into_any()))
}

/// Help of the selectivity.
const SELECTIVITY_TIP: &str = "Rejection of a neighbouring channel, as the ETSI test defines it at \
                               25 kHz. The filter rejection adds the required C/I. The end values \
                               hold outside the points.";

/// Adds a second point to a selectivity, which changes no result.
fn extend(points: &mut Vec<Pair>)
{
    if let [[offset, value]] = points[..]
    {
        points.push([(offset * 10.0).max(offset + 100.0), value]);
    }
}

/// Builds the settings of the POCSAG transmitter.
fn pocsag(w: Workspace) -> impl IntoView
{
    let fields = view!
    {
        {decimal(w, label("pocsag.frequency_mhz", "Frequency", "MHz"),
            |s| s.pocsag.frequency_mhz, |s, x| s.pocsag.frequency_mhz = x)}
        {decimal(w, label("pocsag.bandwidth_khz", "Bandwidth", "kHz"),
            |s| s.pocsag.bandwidth_khz, |s, x| s.pocsag.bandwidth_khz = x)}
        {decimal(w, label("pocsag.power_w", "Power", "W"),
            |s| s.pocsag.power_w, |s, x| s.pocsag.power_w = x)}
        {decimal(w, label("pocsag.gain_dbi", "Antenna gain", "dBi"),
            |s| s.pocsag.gain_dbi, |s, x| s.pocsag.gain_dbi = x)}
        {optional(w, label("pocsag.height_m", "Antenna height", "m").help(HEIGHT),
            |s| s.pocsag.height_m, |s, x| s.pocsag.height_m = x)}
    };
    group("POCSAG transmitter", None, false, fields, None)
}

/// Builds the settings of the geometry.
fn geometry(w: Workspace) -> impl IntoView
{
    let measured = Memo::new(move |_| w.read(sites::distance));
    let copy = move |_|
    {
        if let Some(distance) = measured.get_untracked()
        {
            w.edit(|study| study.geometry.separation_km = distance);
        }
    };
    let text = move || match measured.get()
    {
        Some(distance) => format!("Use the map distance: {distance} km"),
        None => "Use the map distance".to_owned(),
    };
    let fields = view!
    {
        {decimal(w, label("geometry.separation_km", "Site separation", "km")
            .help("Distance between the two sites, for the curves and the distances on the line. \
                   The course rounds it to 4.2 km. The map uses the positions. Drag a site on the \
                   map to move it: this distance follows."),
            |s| s.geometry.separation_km, |s, x| s.geometry.separation_km = x)}
        <button type="button" class="link" on:click=copy
            prop:disabled=move || measured.get().is_none()>{text}</button>
        {decimal(w, label("geometry.dab.latitude", "DAB+ latitude", "deg"),
            |s| s.geometry.dab[0], |s, x| sites::place(s, "dab", [x, s.geometry.dab[1]]))}
        {decimal(w, label("geometry.dab.longitude", "DAB+ longitude", "deg"),
            |s| s.geometry.dab[1], |s, x| sites::place(s, "dab", [s.geometry.dab[0], x]))}
        {decimal(w, label("geometry.pocsag.latitude", "POCSAG latitude", "deg"),
            |s| s.geometry.pocsag[0], |s, x| sites::place(s, "pocsag", [x, s.geometry.pocsag[1]]))}
        {decimal(w, label("geometry.pocsag.longitude", "POCSAG longitude", "deg"),
            |s| s.geometry.pocsag[1], |s, x| sites::place(s, "pocsag", [s.geometry.pocsag[0], x]))}
    };
    group("Geometry", None, false, fields, None)
}

/// Builds the settings of the path loss.
fn propagation(w: Workspace) -> impl IntoView
{
    let fields = view!
    {
        {segments("Path loss model",
            [(PathLoss::LogDistance, "Log-distance"), (PathLoss::FreeSpace, "Free space")],
            move |model| w.read(|study| study.propagation.model == model), |_| false,
            move |model| w.edit(|study| study.propagation.model = model))}
        {decimal(w, label("propagation.exponent", "Exponent", "")
            .help("How fast the signal weakens with distance, for the log-distance model. The case \
                   study uses 4. The course gives 3.7 to 6.5 for urban macrocells. Free space \
                   always uses 2."),
            |s| s.propagation.exponent, |s, x| s.propagation.exponent = x)}
        {decimal(w, label("propagation.reference_m", "Distance d0", "m")
            .help("Distance from which the exponent applies. The loss is that of free space up to \
                   it."),
            |s| s.propagation.reference_m, |s, x| s.propagation.reference_m = x)}
    };
    group("Propagation", None, false, fields, None)
}

/// Builds the settings of the protection criterion.
fn criterion(w: Workspace) -> impl IntoView
{
    let fields = view!
    {
        {segments("Protection criterion",
            [(Rule::WantedRatio, "C/I"), (Rule::NoiseRatio, "I/N")],
            move |rule| w.read(|study| study.criterion.rule == rule),
            move |rule| rule == Rule::NoiseRatio && !w.read(has_noise),
            move |rule| w.edit(|study| study.criterion.rule = rule))}
        {decimal(w, label("criterion.ratio_db", "Required C/I", "dB")
            .help("Smallest ratio of the wanted signal to the interference. It also enters the \
                   filter rejection of the receiver."),
            |s| s.criterion.ratio_db, |s, x| s.criterion.ratio_db = x)}
        {decimal(w, label("criterion.edge_wanted_dbm", "Edge level", "dBm")
            .help("Paging signal at the edge of coverage. This level minus the required C/I gives \
                   the maximum permissible unwanted power."),
            |s| s.criterion.edge_wanted_dbm, |s, x| s.criterion.edge_wanted_dbm = x)}
        {optional(w, label("criterion.noise_figure_db", "Noise figure", "dB")
            .help("Needed for I/N. No source gives a value for a paging receiver, so the tool \
                   proposes none."),
            |s| s.criterion.noise_figure_db, |s, x| s.criterion.noise_figure_db = x)}
        {optional(w, label("criterion.noise_ratio_db", "Highest I/N", "dB")
            .help("Needed for I/N. Enter the noise figure and this value to choose I/N."),
            |s| s.criterion.noise_ratio_db, |s, x| s.criterion.noise_ratio_db = x)}
    };
    let tip = "Rule that decides when interference disturbs paging. C/I compares the wanted signal \
               with the interference. I/N compares the interference with the receiver noise. The \
               blocking level applies in addition.";
    group("Protection criterion", Some(tip), false, fields, None)
}

/// Builds the settings.
pub(crate) fn view(workspace: Workspace) -> impl IntoView
{
    // The presets are valid, as the opening of the page shows.
    let studies = presets::receiver().map(|scenario| scenario.study).unwrap_or_default();
    let limits: Vec<_> = studies.iter().map(|study| study.receiver.clone()).collect();
    let first = studies.into_iter().next();
    let presets = first.map(|study| (study.dab.pattern_db, study.mask));
    view!
    {
        <aside aria-label="Settings">
            {dab(workspace)}
            {presets.map(|(pattern, case_1)| view!
            {
                {antenna(workspace, pattern)}
                {mask(workspace, case_1)}
            })}
            {receiver(workspace, limits)}
            {pocsag(workspace)}
            {geometry(workspace)}
            {propagation(workspace)}
            {criterion(workspace)}
        </aside>
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::state::bases;

    #[test]
    fn an_eirp_sets_the_conducted_power()
    {
        let mut study = bases().unwrap().remove(0);
        assert!((eirp(&study) - 69.15).abs() < 1e-9);
        set_eirp(&mut study, 69.15);
        assert!((study.dab.conducted_w - 1000.0).abs() < 1e-9);
        assert!(study.check().is_ok());
        set_eirp(&mut study, 59.15);
        assert!((study.dab.conducted_w - 100.0).abs() < 1e-9);
    }

    #[test]
    fn a_changed_value_loses_its_source()
    {
        let mut study = bases().unwrap().remove(0);
        let before = study.clone();
        set_receiver(&mut study, |receiver| receiver.blocking_dbm = -37.0);
        set_mask(&mut study, |mask| mask.reference_khz = 4.0);
        assert_eq!(study, before);
        set_receiver(&mut study, |receiver| receiver.blocking_dbm = -10.0);
        assert_eq!((study.receiver.origin.as_str(), &study.mask), (USER, &before.mask));
        set_mask(&mut study, |mask| mask.relative.clear());
        assert_eq!(study.mask.origin, USER);
    }

    #[test]
    fn the_noise_criterion_waits_for_both_values()
    {
        let mut study = bases().unwrap().remove(0);
        assert!(!has_noise(&study));
        study.criterion.noise_figure_db = Some(9.0);
        assert!(!has_noise(&study));
        study.criterion.noise_ratio_db = Some(-6.0);
        assert!(has_noise(&study));
    }

    #[test]
    fn the_slider_shows_the_nearest_power()
    {
        for (power, expected) in [(1000.0, 3), (4000.0, 5), (1e6, 5), (0.0, 0), (300.0, 1)]
        {
            assert_eq!(stop(power), expected, "{power}");
        }
    }

    #[test]
    fn a_receiver_is_known_by_its_limits()
    {
        let mut studies = bases().unwrap();
        let (other, mut study) = (studies.remove(2), studies.remove(0));
        study.receiver.sensitivity_dbm = -100.0;
        assert!(has_limits(&study, &study.receiver.clone()));
        assert!(!has_limits(&study, &other.receiver));
        study.receiver.origin = "Datasheet".to_owned();
        assert!(!has_limits(&study, &bases().unwrap().remove(0).receiver));
    }

    #[test]
    fn a_second_selectivity_point_changes_no_distance()
    {
        let study = bases().unwrap().remove(0);
        let mut curved = study.clone();
        extend(&mut curved.receiver.selectivity);
        assert_eq!(curved.receiver.selectivity.len(), 2);
        let distances = [study, curved].map(|study|
        {
            crate::state::ready(&study).unwrap().entry.model().protection()
        });
        assert_eq!(distances[0], distances[1]);
    }
}
