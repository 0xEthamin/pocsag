//! Names of the fields in the page, and access to a field that needs a
//! correction.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlDetailsElement, HtmlElement};

use crate::state::{Tab, Workspace};

/// Fields of a scenario file with their name in the page.
const FIELDS: [(&str, &str); 38] =
[
    ("name", "Scenario name"),
    ("title", "Scenario title"),
    ("eirp", "DAB+ EIRP"),
    ("dab.centre_mhz", "DAB+ frequency"),
    ("dab.bandwidth_mhz", "DAB+ bandwidth"),
    ("dab.conducted_w", "DAB+ power"),
    ("dab.gain_dbi", "DAB+ antenna gain"),
    ("dab.height_m", "DAB+ antenna height"),
    ("dab.vertical_attenuation_db", "DAB+ vertical loss"),
    ("dab.axis_attenuation_db", "DAB+ loss on the line"),
    ("dab.pattern_db", "DAB+ antenna pattern"),
    ("mask.origin", "Source of the emission mask"),
    ("mask.reference_khz", "Reference bandwidth of the emission mask"),
    ("mask.relative", "Emission mask up to 1 kW"),
    ("mask.absolute", "Emission mask above 1 kW"),
    ("mask", "Emission mask"),
    ("pocsag.frequency_mhz", "POCSAG frequency"),
    ("pocsag.bandwidth_khz", "POCSAG bandwidth"),
    ("pocsag.power_w", "POCSAG power"),
    ("pocsag.gain_dbi", "POCSAG antenna gain"),
    ("pocsag.height_m", "POCSAG antenna height"),
    ("receiver.origin", "Source of the receiver limits"),
    ("receiver.sensitivity_dbm", "Receiver sensitivity"),
    ("receiver.gain_dbi", "Receiver antenna gain"),
    ("receiver.selectivity", "Receiver selectivity"),
    ("receiver.blocking_dbm", "Receiver blocking level"),
    ("receiver.blocking_", "Range of the blocking test"),
    ("receiver.height_m", "Receiver antenna height"),
    ("geometry.separation_km", "Site separation"),
    ("geometry.dab", "Position of the DAB+ tower"),
    ("geometry.pocsag", "Position of the POCSAG site"),
    ("geometry.receiver_m", "Distance to the DAB+ tower"),
    ("geometry.receiver", "Position of the receiver"),
    ("propagation.reference_m", "Reference distance d0"),
    ("propagation.exponent", "Path loss exponent"),
    ("criterion.rule", "Protection criterion"),
    ("criterion.ratio_db", "Required C/I"),
    ("criterion.", "Protection criterion"),
];

/// Returns the name of a field.
pub(crate) fn describe(field: &str) -> Option<&'static str>
{
    FIELDS.iter().find(|(name, _)| field.starts_with(name)).map(|(_, label)| *label)
}

/// Returns the field of the page that corrects a problem.
pub(crate) fn target(field: &'static str) -> Option<&'static str>
{
    match field
    {
        // The offset between the carriers leaves the mask or the channel.
        "study" => Some("dab.centre_mhz"),
        // I/N lacks one of its values.
        "criterion.rule" => Some("criterion.noise_"),
        // The buttons and the editor of the mask hold no such field.
        "mask" => Some("mask."),
        _ => describe(field).map(|_| field),
    }
}

/// Opens the groups that hold a field and moves the focus to it.
pub(crate) fn reveal(workspace: Workspace, field: &'static str)
{
    match field
    {
        "mask.relative" => workspace.mask_column.set(Some(true)),
        "mask.absolute" => workspace.mask_column.set(Some(false)),
        _ => (),
    }
    if field.starts_with("geometry.receiver")
    {
        workspace.tab.set(Tab::Budget);
    }
    let focus = move ||
    {
        let found = document().query_selector(&format!("[name^=\"{field}\"]")).ok().flatten();
        let Some(input) = found else { return };
        let mut inside = Some(input.clone());
        while let Some(group) = inside.and_then(|e: Element| e.closest("details").ok().flatten())
        {
            inside = group.parent_element();
            if let Ok(group) = group.dyn_into::<HtmlDetailsElement>()
            {
                group.set_open(true);
            }
        }
        if let Ok(input) = input.dyn_into::<HtmlElement>()
        {
            // Without focus, the group is still open in front of the user.
            let _ = input.focus();
        }
    };
    // The tab shows at the next frame.
    request_animation_frame(move || request_animation_frame(focus));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_field_has_the_name_of_its_longest_entry()
    {
        let cases =
        [
            ("dab.conducted_w", "DAB+ power"),
            ("geometry.receiver_m", "Distance to the DAB+ tower"),
            ("geometry.receiver.latitude", "Position of the receiver"),
            ("mask", "Emission mask"),
            ("mask.absolute", "Emission mask above 1 kW"),
            ("receiver.blocking_dbm", "Receiver blocking level"),
            ("receiver.blocking_to_mhz", "Range of the blocking test"),
        ];
        for (field, label) in cases
        {
            assert_eq!(describe(field), Some(label), "{field}");
        }
        assert_eq!(describe("study"), None);
        assert_eq!(target("study"), Some("dab.centre_mhz"));
        assert_eq!(target("dab.gain_dbi"), Some("dab.gain_dbi"));
    }
}
