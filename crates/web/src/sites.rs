//! Map that places the transmitters and the receiver.

use leptos::prelude::*;
use physics::{Geographic, LocalFrame};
use scenarios::input::{Pair, Placement, StudyInput};
use web_sys::HtmlElement;

use crate::state::Workspace;

/// Writes the sites as JSON for the map element. The names are constants and the
/// positions are finite, so the text needs no escape.
pub(crate) fn json(study: &StudyInput) -> String
{
    let geometry = &study.geometry;
    let mut sites = vec![
        ("dab", "DAB+ tower", geometry.dab),
        ("pocsag", "POCSAG site", geometry.pocsag),
    ];
    if geometry.placement == Placement::Coordinates
    {
        sites.push(("receiver", "Receiver", geometry.receiver));
    }
    let sites: Vec<_> = sites.into_iter().map(|(id, name, [lat, lon])| format!(
        "{{\"id\":\"{id}\",\"name\":\"{name}\",\"lat\":{lat},\"lon\":{lon}}}",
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

/// Moves a site. The distance between the transmitters follows the map.
pub(crate) fn place(study: &mut StudyInput, id: &str, position: Pair)
{
    let geometry = &mut study.geometry;
    match id
    {
        "dab" => geometry.dab = position,
        "pocsag" => geometry.pocsag = position,
        "receiver" =>
        {
            geometry.receiver = position;
            return;
        }
        _ => return,
    }
    if let Some(distance) = distance(study)
    {
        study.geometry.separation_km = distance;
    }
}

/// Returns the distance between the two transmitters on the map, in kilometres.
pub(crate) fn distance(study: &StudyInput) -> Option<f64>
{
    let [dab, pocsag] = [study.geometry.dab, study.geometry.pocsag]
        .map(|[latitude, longitude]| Geographic::new(latitude, longitude));
    let position = LocalFrame::new(dab.ok()?).position(pocsag.ok()?).ok()?;
    Some((position.range().value()).round() / 1e3)
}

/// Builds the map. `zone` gives the drawing of the excluded area and `shown` the
/// view.
pub(crate) fn view
(
    workspace: Workspace,
    zone: impl Fn() -> String + Send + 'static,
    shown: impl Fn() -> String + Send + 'static,
) -> impl IntoView
{
    let change = move |event|
    {
        let element: HtmlElement = event_target(&event);
        let text = element.get_attribute("data-moved").unwrap_or_default();
        if let Some((id, position)) = moved(&text)
        {
            workspace.edit(|study| place(study, id, position));
            // The new position replaces the texts of these fields.
            workspace.forget(&["geometry."]);
        }
    };
    view!
    {
        <site-map data-sites=move || workspace.read(json) data-zone=zone on:change=change
            data-view=shown
            role="region" aria-label="Map of Metz with the area at risk"></site-map>
    }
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
        assert!(json(&study).starts_with("[{\"id\":\"dab\",\"name\":\"DAB+ tower\",\"lat\":"));
        assert!(!json(&study).contains("Receiver"));
    }

    #[test]
    fn the_distance_follows_a_transmitter_and_not_the_receiver()
    {
        let mut study = presets::reference().unwrap().study.remove(0);
        place(&mut study, "receiver", [49.12, 6.15]);
        assert!((study.geometry.separation_km - 4.2).abs() < f64::EPSILON);
        let site = study.geometry.pocsag;
        // Another field may be wrong.
        study.dab.conducted_w = -5.0;
        place(&mut study, "pocsag", site);
        assert!((study.geometry.separation_km - 4.25).abs() < f64::EPSILON);
    }
}
