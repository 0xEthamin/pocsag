//! Map that places the transmitters and the receiver.

use leptos::prelude::*;
use physics::LocalFrame;
use scenarios::input::{Pair, Placement, StudyInput};
use web_sys::HtmlElement;

use crate::state::Workspace;

/// Writes the sites as JSON for the map element. The names are constants and the
/// positions are finite, so the text needs no escape.
fn json(study: &StudyInput) -> String
{
    let geometry = &study.geometry;
    let mut sites = vec![
        ("dab", "DAB+", geometry.dab, "#d00040"),
        ("pocsag", "POCSAG", geometry.pocsag, "#0060c0"),
    ];
    if geometry.placement == Placement::Coordinates
    {
        sites.push(("receiver", "Receiver", geometry.receiver, "#191919"));
    }
    let sites: Vec<_> = sites.into_iter().map(|(id, name, [lat, lon], color)| format!(
        "{{\"id\":\"{id}\",\"name\":\"{name}\",\"lat\":{lat},\"lon\":{lon},\"color\":\"{color}\"}}",
    )).collect();
    format!("[{}]", sites.join(","))
}

/// Reads what the map element writes when the user moves a site: its identifier,
/// latitude and longitude.
fn moved(text: &str) -> Option<(&str, Pair)>
{
    let mut words = text.split(' ');
    let id = words.next()?;
    let mut degrees = || words.next()?.parse::<f64>().ok().filter(|value| value.is_finite());
    Some((id, [degrees()?, degrees()?]))
}

/// Moves a site.
fn place(study: &mut StudyInput, id: &str, position: Pair)
{
    let geometry = &mut study.geometry;
    match id
    {
        "dab" => geometry.dab = position,
        "pocsag" => geometry.pocsag = position,
        "receiver" => geometry.receiver = position,
        _ => (),
    }
}

/// Returns the distance between the two transmitters on the map, in kilometres.
pub(crate) fn distance(study: &StudyInput) -> Option<f64>
{
    let checked = study.check().ok()?;
    let position = LocalFrame::new(checked.dab).position(checked.pocsag).ok()?;
    Some((position.range().value()).round() / 1e3)
}

/// Builds the map.
pub(crate) fn view(workspace: Workspace) -> impl IntoView
{
    let change = move |event|
    {
        let element: HtmlElement = event_target(&event);
        let text = element.get_attribute("data-moved").unwrap_or_default();
        if let Some((id, position)) = moved(&text)
        {
            workspace.edit(|study| place(study, id, position));
        }
    };
    view! { <site-map data-sites=move || workspace.read(json) on:change=change></site-map> }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use scenarios::presets;

    #[test]
    fn reads_the_position_of_a_site()
    {
        assert_eq!(moved("dab 49.1 6.2"), Some(("dab", [49.1, 6.2])));
        for text in ["", "dab", "dab 49.1", "dab 49.1 NaN", "dab a b"]
        {
            assert_eq!(moved(text), None, "{text}");
        }
    }

    #[test]
    fn the_sites_of_metz_are_4250_m_apart()
    {
        let study = presets::reference().unwrap().study.remove(0);
        assert_eq!(distance(&study), Some(4.25));
        assert!(json(&study).starts_with("[{\"id\":\"dab\",\"name\":\"DAB+\",\"lat\":49.1214,"));
        assert!(!json(&study).contains("Receiver"));
    }
}
