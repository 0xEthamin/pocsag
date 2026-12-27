//! Forms for the inputs of a study.

use leptos::prelude::*;
use scenarios::input::{MaskInput, PathLoss, Placement, ReceiverInput, Rule, StudyInput};
use scenarios::presets;

use crate::fields::{Choice, choice, curve, decimal, numbers, optional, text};
use crate::sites;
use crate::state::{Section, Workspace};

/// Groups of fields with their titles.
const SECTIONS: [(Section, &str); 7] =
[
    (Section::Dab, "DAB+"),
    (Section::Mask, "Mask"),
    (Section::Pocsag, "POCSAG"),
    (Section::Receiver, "Receiver"),
    (Section::Geometry, "Geometry"),
    (Section::Propagation, "Propagation"),
    (Section::Criterion, "Criterion"),
];

/// Places of the inspected receiver.
const PLACEMENTS: &[Choice<Option<Placement>>] =
&[
    (Some(Placement::Away), "Behind the DAB+", |_| true),
    (Some(Placement::Towards), "POCSAG side", |_| true),
    (Some(Placement::Coordinates), "GPS position", |_| true),
];

/// Path loss models.
const MODELS: &[Choice<Option<PathLoss>>] =
&[
    (Some(PathLoss::LogDistance), "Log-distance", |_| true),
    (Some(PathLoss::FreeSpace), "Free space (gamma = 2)", |_| true),
];

/// Criteria on the interference.
const RULES: &[Choice<Option<Rule>>] =
&[
    (Some(Rule::WantedRatio), "C/I", |_| true),
    (Some(Rule::NoiseRatio), "I/N", has_noise),
];

/// Tells whether the user gave the values that the I/N criterion needs.
fn has_noise(study: &StudyInput) -> bool
{
    study.criterion.noise_figure_db.is_some() && study.criterion.noise_ratio_db.is_some()
}

/// Returns the EIRP of the DAB+ block in dBm, to the hundredth.
fn eirp(study: &StudyInput) -> f64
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

/// Builds the fields of the DAB+ transmitter.
fn dab(w: Workspace) -> impl IntoView
{
    view!
    {
        {decimal(w, "dab.centre_mhz", "Centre frequency", "MHz",
            |s| s.dab.centre_mhz, |s, x| s.dab.centre_mhz = x)}
        {decimal(w, "dab.bandwidth_mhz", "Occupied bandwidth", "MHz",
            |s| s.dab.bandwidth_mhz, |s, x| s.dab.bandwidth_mhz = x)}
        {decimal(w, "dab.conducted_w", "Conducted power", "W",
            |s| s.dab.conducted_w, |s, x| s.dab.conducted_w = x)}
        {decimal(w, "dab.gain_dbi", "Net antenna gain", "dBi",
            |s| s.dab.gain_dbi, |s, x| s.dab.gain_dbi = x)}
        {decimal(w, "eirp", "or EIRP", "dBm", eirp, set_eirp)}
        <p class="hint">
            "An EIRP sets the conducted power with the present gain. The conducted power chooses \
             the mask column: relative up to 1 kW, absolute above."
        </p>
        {optional(w, "dab.height_m", "Antenna height (optional)", "m",
            |s| s.dab.height_m, |s, x| s.dab.height_m = x)}
        <p class="hint">
            "Not in the sources. A height gives the elevation angle and changes no level: the \
             path loss model of the course has no height term."
        </p>
        {decimal(w, "dab.vertical_attenuation_db", "Vertical pattern attenuation", "dB",
            |s| s.dab.vertical_attenuation_db, |s, x| s.dab.vertical_attenuation_db = x)}
        {decimal(w, "dab.axis_attenuation_db", "Horizontal, on the distance curves", "dB",
            |s| s.dab.axis_attenuation_db, |s, x| s.dab.axis_attenuation_db = x)}
        {numbers(w, "dab.pattern_db",
            "Horizontal pattern on the map: 36 attenuations (dB), every 10 deg from north",
            |s| &s.dab.pattern_db, |s, x| s.dab.pattern_db = x)}
    }
}

/// Builds the fields of the emission mask.
fn mask(w: Workspace) -> impl IntoView
{
    let case_1 = move |_|
    {
        let studies = presets::reference().map(|scenario| scenario.study).unwrap_or_default();
        if let Some(study) = studies.into_iter().next()
        {
            w.set_mask(study.mask);
        }
    };
    view!
    {
        <div class="group" role="group" aria-label="Masks of EN 302 077">
            <span>"EN 302 077"</span>
            <button on:click=case_1>"Case 1"</button>
            <button on:click=move |_| w.set_mask(presets::mask_case_4())>
                "Case 4"
            </button>
        </div>
        {text(w, "mask.origin", "Source",
            |s| s.mask.origin.clone(), |s, x| s.mask.origin = x)}
        {decimal(w, "mask.reference_khz", "Reference bandwidth", "kHz",
            |s| s.mask.reference_khz, |s, x| set_mask(s, |mask| mask.reference_khz = x))}
        {curve(w, "mask.relative",
            "Above 25 W and up to 1 kW, one point per line: offset (MHz), attenuation (dB)",
            |s| &s.mask.relative, |s, x| set_mask(s, |mask| mask.relative = x))}
        {curve(w, "mask.absolute",
            "Above 1 kW, one point per line: offset (MHz), level at the antenna port (dBm)",
            |s| &s.mask.absolute, |s, x| set_mask(s, |mask| mask.absolute = x))}
        <p class="hint">
            "Offsets from the block centre. Attenuations are positive, below the conducted power. \
             A change of a value replaces the source."
        </p>
    }
}

/// Builds the fields of the POCSAG transmitter.
fn pocsag(w: Workspace) -> impl IntoView
{
    view!
    {
        {decimal(w, "pocsag.frequency_mhz", "Centre frequency", "MHz",
            |s| s.pocsag.frequency_mhz, |s, x| s.pocsag.frequency_mhz = x)}
        {decimal(w, "pocsag.bandwidth_khz", "Channel bandwidth", "kHz",
            |s| s.pocsag.bandwidth_khz, |s, x| s.pocsag.bandwidth_khz = x)}
        {decimal(w, "pocsag.power_w", "Transmitter power", "W",
            |s| s.pocsag.power_w, |s, x| s.pocsag.power_w = x)}
        {decimal(w, "pocsag.gain_dbi", "Net antenna gain", "dBi",
            |s| s.pocsag.gain_dbi, |s, x| s.pocsag.gain_dbi = x)}
        {optional(w, "pocsag.height_m", "Antenna height (optional)", "m",
            |s| s.pocsag.height_m, |s, x| s.pocsag.height_m = x)}
    }
}

/// Builds the fields of the receiver.
fn receiver(w: Workspace) -> impl IntoView
{
    view!
    {
        {text(w, "receiver.origin", "Source",
            |s| s.receiver.origin.clone(), |s, x| s.receiver.origin = x)}
        {decimal(w, "receiver.sensitivity_dbm", "Sensitivity", "dBm",
            |s| s.receiver.sensitivity_dbm, |s, x| s.receiver.sensitivity_dbm = x)}
        {decimal(w, "receiver.gain_dbi", "Net antenna gain", "dBi",
            |s| s.receiver.gain_dbi, |s, x| s.receiver.gain_dbi = x)}
        {curve(w, "receiver.selectivity",
            "Selectivity curve, one point per line: offset (kHz), selectivity (dB)",
            |s| &s.receiver.selectivity,
            |s, x| set_receiver(s, |receiver| receiver.selectivity = x))}
        <p class="hint">
            "Adjacent channel selectivity as the ETSI test defines it. The filter rejection S adds \
             the required C/I. The end values hold outside the points. The standards test 25 kHz \
             only, below 1 MHz. A change of the selectivity or blocking replaces the source."
        </p>
        {decimal(w, "receiver.blocking_dbm", "Blocking level", "dBm",
            |s| s.receiver.blocking_dbm,
            |s, x| set_receiver(s, |receiver| receiver.blocking_dbm = x))}
        {decimal(w, "receiver.blocking_from_mhz", "Blocking tested from", "MHz",
            |s| s.receiver.blocking_from_mhz,
            |s, x| set_receiver(s, |receiver| receiver.blocking_from_mhz = x))}
        {decimal(w, "receiver.blocking_to_mhz", "Blocking tested to", "MHz",
            |s| s.receiver.blocking_to_mhz,
            |s, x| set_receiver(s, |receiver| receiver.blocking_to_mhz = x))}
        {optional(w, "receiver.height_m", "Antenna height (optional)", "m",
            |s| s.receiver.height_m, |s, x| s.receiver.height_m = x)}
    }
}

/// Builds the fields of the geometry.
fn geometry(w: Workspace) -> impl IntoView
{
    let measured = move || w.read(sites::distance);
    let copy = move |_|
    {
        if let Some(distance) = w.read(sites::distance)
        {
            w.edit(|study| study.geometry.separation_km = distance);
        }
    };
    let label = move || match measured()
    {
        Some(distance) => format!("Use the map distance, {distance} km"),
        None => "Use the map distance".to_owned(),
    };
    view!
    {
        {decimal(w, "geometry.separation_km", "Distance between the sites, on the curves", "km",
            |s| s.geometry.separation_km, |s, x| s.geometry.separation_km = x)}
        <button prop:disabled=move || measured().is_none() on:click=copy>{label}</button>
        <p class="hint">
            "Drag a marker, or type its position. The map figure uses the positions, the curves \
             use the distance."
        </p>
        {sites::view(w)}
        {decimal(w, "geometry.dab.latitude", "DAB+ latitude", "deg",
            |s| s.geometry.dab[0], |s, x| s.geometry.dab[0] = x)}
        {decimal(w, "geometry.dab.longitude", "DAB+ longitude", "deg",
            |s| s.geometry.dab[1], |s, x| s.geometry.dab[1] = x)}
        {decimal(w, "geometry.pocsag.latitude", "POCSAG latitude", "deg",
            |s| s.geometry.pocsag[0], |s, x| s.geometry.pocsag[0] = x)}
        {decimal(w, "geometry.pocsag.longitude", "POCSAG longitude", "deg",
            |s| s.geometry.pocsag[1], |s, x| s.geometry.pocsag[1] = x)}
        {choice(w, "geometry.placement", "Inspected receiver", PLACEMENTS,
            |s| Some(s.geometry.placement),
            |s, x| s.geometry.placement = x.unwrap_or(Placement::Away))}
        <p class="hint">
            "The first two choices use the distance on the line of the sites, the third one uses \
             the receiver position."
        </p>
        {decimal(w, "geometry.receiver_m", "Distance to the DAB+ site", "m",
            |s| s.geometry.receiver_m, |s, x| s.geometry.receiver_m = x)}
        {decimal(w, "geometry.receiver.latitude", "Receiver latitude", "deg",
            |s| s.geometry.receiver[0], |s, x| s.geometry.receiver[0] = x)}
        {decimal(w, "geometry.receiver.longitude", "Receiver longitude", "deg",
            |s| s.geometry.receiver[1], |s, x| s.geometry.receiver[1] = x)}
    }
}

/// Builds the fields of the path loss.
fn propagation(w: Workspace) -> impl IntoView
{
    view!
    {
        {choice(w, "propagation.model", "Path loss model", MODELS,
            |s| Some(s.propagation.model),
            |s, x| s.propagation.model = x.unwrap_or(PathLoss::LogDistance))}
        {decimal(w, "propagation.reference_m", "Reference distance d0", "m",
            |s| s.propagation.reference_m, |s, x| s.propagation.reference_m = x)}
        {decimal(w, "propagation.exponent", "Exponent gamma (log-distance)", "",
            |s| s.propagation.exponent, |s, x| s.propagation.exponent = x)}
        <p class="hint">
            "Case study: gamma = 4. The course gives 3.7 to 6.5 for urban macrocells. Both links \
             use the same model, without terrain or fading."
        </p>
    }
}

/// Builds the fields of the criterion.
fn criterion(w: Workspace) -> impl IntoView
{
    let locked = move || !w.read(has_noise);
    view!
    {
        {choice(w, "criterion.rule", "Criterion on the interference", RULES,
            |s| Some(s.criterion.rule),
            |s, x| s.criterion.rule = x.unwrap_or(Rule::WantedRatio))}
        <p class="hint" class:locked=locked>
            {move || match locked()
            {
                true => "I/N is off: enter a noise figure and a highest I/N first. No source gives \
                         them for a paging receiver, so the tool proposes no value.",
                false => "The noise figure and the I/N come from the user, not from a source.",
            }}
        </p>
        {decimal(w, "criterion.ratio_db", "Required C/I", "dB",
            |s| s.criterion.ratio_db, |s, x| s.criterion.ratio_db = x)}
        {decimal(w, "criterion.edge_wanted_dbm", "Wanted level at the coverage edge", "dBm",
            |s| s.criterion.edge_wanted_dbm, |s, x| s.criterion.edge_wanted_dbm = x)}
        <p class="hint">
            "With the C/I criterion, the maximum permissible unwanted power is this level minus \
             the required C/I. The required C/I also enters the filter rejection S, with either \
             criterion."
        </p>
        {optional(w, "criterion.noise_figure_db", "Noise figure", "dB",
            |s| s.criterion.noise_figure_db, |s, x| s.criterion.noise_figure_db = x)}
        {optional(w, "criterion.noise_ratio_db", "Highest I/N", "dB",
            |s| s.criterion.noise_ratio_db, |s, x| s.criterion.noise_ratio_db = x)}
        <p class="hint">"The blocking criterion applies in addition to this one."</p>
    }
}

/// Builds the forms.
pub(crate) fn view(workspace: Workspace) -> impl IntoView
{
    let tabs = SECTIONS.map(|(section, title)|
    {
        let chosen = move || (workspace.section.get() == section).to_string();
        view!
        {
            <button aria-pressed=chosen on:click=move |_| workspace.section.set(section)>
                {title}
            </button>
        }
    });
    let fields = move ||
    {
        workspace.track_revision();
        match workspace.section.get()
        {
            Section::Dab => dab(workspace).into_any(),
            Section::Mask => mask(workspace).into_any(),
            Section::Pocsag => pocsag(workspace).into_any(),
            Section::Receiver => receiver(workspace).into_any(),
            Section::Geometry => geometry(workspace).into_any(),
            Section::Propagation => propagation(workspace).into_any(),
            Section::Criterion => criterion(workspace).into_any(),
        }
    };
    let name = move ||
    {
        workspace.track_revision();
        text(workspace, "name", "Study name", |s| s.name.clone(), |s, x| s.name = x)
    };
    view!
    {
        {name}
        <div class="group" role="group" aria-label="Group of inputs">{tabs.collect_view()}</div>
        <div class="fields">{fields}</div>
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn an_eirp_sets_the_conducted_power()
    {
        let mut study = presets::reference().unwrap().study.remove(0);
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
        let mut study = presets::reference().unwrap().study.remove(0);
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
        let mut study = presets::reference().unwrap().study.remove(0);
        assert!(!has_noise(&study));
        study.criterion.noise_figure_db = Some(9.0);
        assert!(!has_noise(&study));
        study.criterion.noise_ratio_db = Some(-6.0);
        assert!(has_noise(&study));
    }
}
