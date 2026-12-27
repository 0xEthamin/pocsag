//! Key figures of a scenario, and the ruler that shows them on the line of the
//! two sites.

use figures::{mechanism, reach};
use leptos::prelude::*;
use physics::{Case, Contour, Limit, LocalFrame};
use scenarios::input::StudyInput;

use crate::chart::{step, ticks};
use crate::fields::help;
use crate::names;
use crate::outcome::{Area, Direction, Line};
use crate::state::{Problem, Workspace, ready};

/// Results of a scenario.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Answer
{
    pub(crate) study: StudyInput,
    pub(crate) line: Line,
    /// Area on the map, or the reason why there is none.
    pub(crate) area: Result<Area, String>,
    /// Tells whether the pager is at the edge of coverage.
    is_edge: bool,
    /// Azimuth of the POCSAG site from the DAB+ tower, in degrees.
    azimuth: f64,
}

impl Answer
{
    /// Computes the results of a scenario.
    pub(crate) fn new(study: StudyInput, case: Case) -> Result<Self, Problem>
    {
        let ready = ready(&study)?;
        let line = Line::new(&ready.entry, case);
        let area = Area::new(&ready, case);
        let pocsag = LocalFrame::new(ready.checked.dab).position(ready.checked.pocsag);
        let azimuth = pocsag.map_or(0.0, physics::Position::azimuth);
        Ok(Self { study, line, area, is_edge: case == Case::Edge, azimuth })
    }

    /// States what limits the trust in the results.
    pub(crate) fn warnings(&self) -> Vec<String>
    {
        let edge = self.is_edge.then(|| format!(
            "Not Metz: a hypothetical pager that receives {} dBm everywhere, the edge of coverage.",
            figures::number(self.study.criterion.edge_wanted_dbm, 2),
        ));
        let flags = &self.line.flags;
        let flags = (!flags.is_empty()).then(||
        {
            format!("Outside the validity range of the model: {}.", flags.join(", "))
        });
        let missing = self.area.as_ref().err().map(|error| format!("No map: {error}."));
        [edge, flags, missing].into_iter().flatten().collect()
    }
}

/// Returns the name of a direction.
fn compass(azimuth: f64) -> &'static str
{
    const NAMES: [&str; 8] = ["north", "north-east", "east", "south-east", "south", "south-west",
        "west", "north-west"];
    let sector = |index: &usize|
    {
        let centre = u8::try_from(*index).map_or(0.0, |index| f64::from(index) * 45.0);
        let gap = (azimuth - centre).rem_euclid(360.0);
        gap.min(360.0 - gap)
    };
    let nearest = (0..NAMES.len()).min_by(|one, other| sector(one).total_cmp(&sector(other)));
    nearest.and_then(|index| NAMES.get(index)).copied().unwrap_or_default()
}

/// Horizontal scale of the ruler, in metres from the DAB+ tower.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scale
{
    /// Left end, behind the tower, and right end, past the POCSAG site.
    left: f64,
    right: f64,
    step: f64,
}

impl Scale
{
    /// Fits the scale to the distances. It stays the same for usual scenarios, so
    /// two of them compare at a glance.
    fn new(line: &Line, separation: f64) -> Self
    {
        let distance = |limit: Limit| match limit.contour
        {
            Contour::At(distance) => distance.value(),
            Contour::NoExclusion | Contour::BeyondRange => 0.0,
        };
        let blocking = distance(line.blocking);
        // The labels need room past the bars.
        let left = (blocking.max(distance(line.away)) * 1.44).max(0.81 * separation);
        let right = (blocking.max(distance(line.towards)) * 1.44).max(1.095 * separation);
        Self { left, right, step: step((left + right) * 0.75) }
    }

    /// Returns the place of a distance, as a share of the width.
    fn place(&self, distance: f64) -> f64
    {
        100.0 * (distance + self.left) / (self.left + self.right)
    }
}

/// Returns the ends of a bar and of its labels as styles: bar, left label, right
/// label.
fn bar_styles(left: Limit, right: Limit, scale: Scale) -> [String; 3]
{
    let end = |limit: Limit, sign: f64, border: f64| match limit.contour
    {
        Contour::At(distance) => scale.place(sign * distance.value()),
        Contour::NoExclusion => scale.place(0.0),
        Contour::BeyondRange => border,
    };
    let (from, to) = (end(left, -1.0, 0.0), end(right, 1.0, 100.0));
    let label = |limit: Limit, inside: &str, outside: String| match limit.contour
    {
        Contour::BeyondRange => inside.to_owned(),
        _ => outside,
    };
    [
        format!("left:{from:.2}%;right:{:.2}%", 100.0 - to),
        label(left, "left:0", format!("right:{:.2}%", 100.4 - from)),
        label(right, "right:0", format!("left:{:.2}%", to + 0.4)),
    ]
}

/// Builds the ruler.
fn ruler(answer: &Answer) -> impl IntoView + use<>
{
    let line = &answer.line;
    let separation = answer.study.geometry.separation_km * 1e3;
    let scale = Scale::new(line, separation);
    let place = move |distance: f64| format!("left:{:.2}%", scale.place(distance));
    let (tower, site) = (place(0.0), place(separation));
    let bar = |name: &'static str, class: &'static str, left: Limit, right: Limit|
    {
        let [bar, before, after] = bar_styles(left, right, scale);
        view!
        {
            <span>{name}</span>
            <div class=format!("track {class}")>
                <i style=bar></i>
                <em style=before>{reach(left)}</em>
                <em style=after>{reach(right)}</em>
                <b style=tower.clone()></b><b style=site.clone()></b>
            </div>
        }
    };
    let marks: Vec<_> = ticks(-scale.left, scale.right, scale.step).collect();
    let last = marks.len().saturating_sub(1);
    let axis = marks.into_iter().enumerate().map(|(index, mark)|
    {
        let unit = if index == 0 || index == last { " km" } else { "" };
        let text = format!("{}{unit}", figures::number(mark.abs() / 1e3, 3));
        view! { <span style=place(mark)>{text}</span> }
    }).collect_view();
    let (here, there) = (compass(answer.azimuth), compass(answer.azimuth + 180.0));
    let sooner = match line.towards.contour < line.away.contour
    {
        true => " The paging signal is stronger there, so the interference stops sooner.",
        false => "",
    };
    let tip = format!(
        "Each bar starts at the DAB+ tower and shows how far a receiver is disturbed, along the \
         straight line through the two sites (dashed on the map). Left: behind the tower, to the \
         {there}. Right: towards the POCSAG site, to the {here}.{sooner} These distances leave out \
         the antenna pattern. The map applies it, so its outline can be shorter.",
    );
    view!
    {
        <div class="rule">
            <span>"Reach" {help("Reach", tip)}</span>
            <div class="ends">
                <span class="side">{there}</span>
                <span style=tower.clone()>"DAB+ tower"</span>
                <span class="site">{format!("POCSAG site ({here})")}</span>
            </div>
            {bar("Blocking", "blocking", line.blocking, line.blocking)}
            {bar("Interference", "interference", line.away, line.towards)}
            <span></span>
            <div class="axis">{axis}</div>
        </div>
    }
}

/// States what limits the protection distance.
fn cause(line: &Line) -> Option<String>
{
    let side = match line.direction
    {
        Direction::Both => "",
        Direction::Away => ", behind the tower",
        Direction::Towards => ", towards the POCSAG site",
    };
    line.cause.map(|cause| format!("Limited by {}{side}", mechanism(Some(cause))))
}

/// Builds the key figures.
fn figures_of(answer: &Answer) -> impl IntoView + use<>
{
    let line = &answer.line;
    let size = match &answer.area
    {
        Ok(area) => area.size_text(),
        Err(_) => "no map".to_owned(),
    };
    let border = answer.area.as_ref().ok().and_then(Area::cause);
    let border = border.map(|cause| format!("Limited by {cause}"));
    let is_long = answer.area.as_ref().is_ok_and(|area| area.size.is_none());
    let warnings = answer.warnings().into_iter()
        .map(|text| view! { <p class="warning">{text}</p> })
        .collect_view();
    view!
    {
        <div>
            <span>
                "Protection distance"
                {help("Protection distance", "Smallest distance to the DAB+ tower at which paging \
                    is not disturbed: the longest of the bars on the ruler.")}
            </span>
            <b class="v">{reach(line.farthest)}</b>
            <span>{cause(line)}</span>
        </div>
        <div>
            <span>
                "Area at risk"
                {help("Area at risk", "Surface on the map where at least one criterion fails, with \
                    the antenna pattern. The distance leaves out this pattern, so it can have \
                    another cause.")}
            </span>
            <b class="v" class:long=is_long>{size}</b>
            <span>{border}</span>
        </div>
        {ruler(answer)}
        {warnings}
        <p class="sr" role="status">{line.sentence()}</p>
    }
}

/// Builds the message that replaces the results of a wrong input.
pub(crate) fn refusal(workspace: Workspace, problem: &Problem) -> impl IntoView + use<>
{
    let button = problem.field.and_then(names::target).map(|field| view!
    {
        <button type="button" class="plain" on:click=move |_| names::reveal(workspace, field)>
            "Go to this field"
        </button>
    });
    view!
    {
        <div class="refusal" role="alert">
            <p><b>"No result. "</b>{problem.text()}</p>
            {button}
        </div>
    }
}

/// Builds the band of key figures.
pub(crate) fn view
(
    workspace: Workspace,
    answer: Memo<Result<Answer, Problem>>,
) -> impl IntoView
{
    view!
    {
        <section class="read" aria-label="Results">
            {move || answer.with(|answer| match answer
            {
                Ok(answer) => figures_of(answer).into_any(),
                Err(problem) => refusal(workspace, problem).into_any(),
            })}
        </section>
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::state::bases;

    #[test]
    fn a_direction_has_its_name()
    {
        let cases = [(0.0, "north"), (102.0, "east"), (282.0, "west"), (-20.0, "north"),
            (359.0, "north"), (225.0, "south-west")];
        for (azimuth, name) in cases
        {
            assert_eq!(compass(azimuth), name, "{azimuth}");
        }
    }

    #[test]
    fn the_scale_is_the_same_for_the_base_scenarios()
    {
        let scales: Vec<_> = bases().unwrap().into_iter().map(|study|
        {
            let answer = Answer::new(study, Case::Geometry).unwrap();
            assert_eq!(compass(answer.azimuth), "east");
            Scale::new(&answer.line, 4200.0)
        }).collect();
        assert!(scales.windows(2).all(|pair| pair[0] == pair[1]), "{scales:?}");
        assert!((scales[0].step - 1000.0).abs() < 1e-9);
        assert!((scales[0].place(-scales[0].left)).abs() < 1e-9);
    }

    #[test]
    fn a_missing_limit_fills_the_ruler()
    {
        let study = bases().unwrap().remove(0);
        let answer = Answer::new(study, Case::Geometry).unwrap();
        let scale = Scale::new(&answer.line, 4200.0);
        let with = |contour| Limit { contour, ..answer.line.blocking };
        let beyond = with(Contour::BeyondRange);
        let [bar, left, right] = bar_styles(beyond, beyond, scale);
        assert_eq!((bar.as_str(), left.as_str(), right.as_str()),
            ("left:0.00%;right:0.00%", "left:0", "right:0"));
        let none = with(Contour::NoExclusion);
        let [bar, _, _] = bar_styles(none, none, scale);
        let middle = scale.place(0.0);
        assert_eq!(bar, format!("left:{middle:.2}%;right:{:.2}%", 100.0 - middle));
    }
}
