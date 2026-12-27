//! Answer of a study: how far the risk reaches, on what area, and why.

use figures::{Basemap, Entry, ExclusionMap, METZ, Zone, point_flags, study_flags};
use physics::{Case, Contour, Limit, Mechanism, PhysicsError, Reach};

use crate::state::Ready;

/// Background of the maps. The page serves the image of the report.
pub(crate) const BACKGROUND: Basemap = Basemap { href: "assets/basemap/plan.jpg", ..METZ };

/// Largest gap between two distances that the page takes as one, in metres.
const SAME: f64 = 0.5;

/// Opening view: both sites and the area of the 4 kW case. It stays the same for
/// each area that it holds, so two studies compare at one scale.
const OPENING: View = View { corners: [49.097, 6.103, 49.146, 6.193], fills: true };

/// Same for a pager at the edge of coverage.
const EDGE: View = View { corners: [49.086, 6.073, 49.157, 6.19], fills: false };

/// Part of the world that a map shows first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View
{
    /// South, west, north and east limits, in degrees.
    corners: [f64; 4],
    /// The background fills the element, even if this hides a part of the view.
    fills: bool,
}

impl View
{
    /// Returns the view of a case without area.
    pub(crate) fn opening(case: Case) -> Self
    {
        if case == Case::Edge { EDGE } else { OPENING }
    }

    /// Returns the smallest view that holds the area of a map.
    fn of(map: &ExclusionMap, case: Case) -> Result<Self, PhysicsError>
    {
        let bounds = map.bounds();
        if map.is_cut()
        {
            // Only the middle, so that the border does not read as a limit.
            let [south, west, north, east] = bounds;
            let (height, width) = ((north - south) / 3.0, (east - west) / 3.0);
            let corners = [south + height, west + width, north - height, east - width];
            return Ok(Self { corners, fills: false });
        }
        let opening = Self::opening(case);
        let Some(area) = map.extent()? else { return Ok(opening) };
        let views = [opening, EDGE, Self { corners: METZ.bounds, fills: false }];
        let view = views.into_iter().find(|view| view.holds(area));
        Ok(view.unwrap_or(Self { corners: bounds, fills: false }))
    }

    /// Tells whether an area lies in the view.
    fn holds(&self, [south, west, north, east]: [f64; 4]) -> bool
    {
        let [low, left, high, right] = self.corners;
        low <= south && left <= west && north <= high && east <= right
    }

    /// Returns the view that shows more.
    pub(crate) fn larger(self, other: Self) -> Self
    {
        let height = |view: Self| view.corners[2] - view.corners[0];
        if height(other) > height(self) { other } else { self }
    }

    /// Writes the view for the map element.
    pub(crate) fn json(self) -> String
    {
        let [south, west, north, east] = self.corners;
        let fills = self.fills;
        format!("{{\"corners\":[[{south},{west}],[{north},{east}]],\"fills\":{fills}}}")
    }
}

/// Returns the decimals of an area in square kilometres. The cells of the larger
/// maps do not support a decimal.
pub(crate) fn decimals(size: f64) -> usize
{
    if size < 50.0 { 1 } else { 0 }
}

/// Side of the DAB+ tower where the risk reaches the farthest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction
{
    Both,
    Towards,
    Away,
}

/// Distances on the line of the two sites, without the map pattern.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line
{
    /// Farthest limit of both criteria.
    pub(crate) farthest: Limit,
    pub(crate) direction: Direction,
    /// Mechanism that sets the farthest limit.
    pub(crate) cause: Option<Mechanism>,
    pub(crate) blocking: Limit,
    /// Criterion on the interference, on the side of the POCSAG transmitter.
    pub(crate) towards: Limit,
    /// Criterion on the interference, behind the DAB+ tower.
    pub(crate) away: Limit,
    /// Limits of the model for the study and at each distance.
    pub(crate) flags: Vec<&'static str>,
}

impl Line
{
    /// Solves the distances of a study.
    pub(crate) fn new(entry: &Entry, case: Case) -> Self
    {
        let model = entry.model();
        let protection = model.protection();
        let blocking = protection.blocking;
        let (towards, away) = match case
        {
            Case::Geometry => (protection.interference.towards, protection.interference.away),
            Case::Edge => (protection.edge, protection.edge),
        };
        let same = match (towards.contour, away.contour)
        {
            (Contour::At(one), Contour::At(other)) => (one.value() - other.value()).abs() < SAME,
            (one, other) => one == other,
        };
        let interference = match (same, away.contour > towards.contour)
        {
            (true, _) => (away, Direction::Both, Reach::Away),
            (false, true) => (away, Direction::Away, Reach::Away),
            (false, false) => (towards, Direction::Towards, Reach::Towards),
        };
        let (farthest, direction, reach) = match interference.0.contour > blocking.contour
        {
            true => interference,
            // The place decides which limit `limiting` compares with blocking.
            false => (blocking, Direction::Both, Reach::Away),
        };
        let reach = if case == Case::Edge { Reach::Edge } else { reach };
        let mut flags = study_flags(model.emissions());
        for limit in [blocking, towards, away]
        {
            for flag in point_flags(limit.domain)
            {
                if !flags.contains(&flag)
                {
                    flags.push(flag);
                }
            }
        }
        let cause = protection.limiting(reach);
        Self { farthest, direction, cause, blocking, towards, away, flags }
    }

    /// States the answer in one sentence.
    pub(crate) fn sentence(&self) -> String
    {
        match self.farthest.contour
        {
            Contour::At(distance) => format!(
                "Within {:.0} m of the DAB+ tower, a pager may miss an alert.",
                distance.value(),
            ),
            Contour::NoExclusion =>
            {
                "Both criteria hold at every computed distance from the DAB+ tower.".to_owned()
            }
            Contour::BeyondRange =>
            {
                "The calculation finds no safe distance from the DAB+ tower.".to_owned()
            }
        }
    }
}

/// Area on the map, with the antenna pattern.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Area
{
    /// Drawing of the area, with the corners of the map that it covers.
    pub(crate) drawing: String,
    pub(crate) view: View,
    /// Size in square kilometres, or `None` if the largest map cuts the area.
    pub(crate) size: Option<f64>,
    /// Parts of the area, by criterion that fails.
    pub(crate) zones: Vec<Zone>,
}

impl Area
{
    /// Computes the area of a study. Errors: the reason, for the user.
    pub(crate) fn new(ready: &Ready, case: Case) -> Result<Self, String>
    {
        let (dab, pocsag) = (ready.checked.dab, ready.checked.pocsag);
        let map = ExclusionMap::new(&ready.entry, case, dab, pocsag, BACKGROUND)
            .map_err(|error| error.to_string())?;
        let map = map.widened().map_err(|error| error.to_string())?;
        let drawing = map.overlay().map_err(|error| error.to_string())?;
        let view = View::of(&map, case).map_err(|error| error.to_string())?;
        Ok(Self { drawing, view, size: map.excluded_area(), zones: map.zones() })
    }

    /// Returns the size with its unit.
    pub(crate) fn size_text(&self) -> String
    {
        match self.size
        {
            Some(size) => format!("{size:.*} km\u{b2}", decimals(size)),
            None => "larger than the map".to_owned(),
        }
    }

    /// Returns the criterion that sets the border of the area.
    pub(crate) fn cause(&self) -> Option<&'static str>
    {
        let has = |zone: Zone| self.zones.contains(&zone);
        match (has(Zone::Blocking), has(Zone::Interference))
        {
            (true, false) => Some("blocking"),
            (false, true) => Some("interference"),
            (true, true) => Some("blocking and interference"),
            (false, false) => has(Zone::Both).then_some("blocking and interference"),
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::state::{bases, ready};
    use figures::reach;
    use scenarios::input::StudyInput;
    use scenarios::presets;

    fn answer(study: &StudyInput, case: Case) -> (String, Direction, &'static str, String)
    {
        let ready = ready(study).unwrap();
        let (line, area) = (Line::new(&ready.entry, case), Area::new(&ready, case).unwrap());
        assert!(line.flags.is_empty(), "{:?}", line.flags);
        (reach(line.farthest), line.direction, figures::mechanism(line.cause), area.size_text())
    }

    /// The values are those of the key results of the report.
    #[test]
    fn the_answers_are_those_of_the_report()
    {
        let expected =
        [
            ("1669 m", Direction::Both, "blocking", "6.4 km\u{b2}", "blocking"),
            ("2360 m", Direction::Both, "blocking", "12.8 km\u{b2}", "blocking"),
            (
                "852 m",
                Direction::Away,
                "unwanted emissions",
                "1.3 km\u{b2}",
                "blocking and interference",
            ),
            ("1180 m", Direction::Both, "blocking", "3.2 km\u{b2}", "blocking"),
        ];
        for (study, expected) in bases().unwrap().iter().zip(expected)
        {
            let (distance, direction, cause, size, area_cause) = expected;
            let expected = (distance.to_owned(), direction, cause, size.to_owned());
            assert_eq!(answer(study, Case::Geometry), expected);
            let area = Area::new(&ready(study).unwrap(), Case::Geometry).unwrap();
            assert_eq!(area.cause(), Some(area_cause));
        }
    }

    #[test]
    fn the_edge_of_coverage_is_that_of_the_report()
    {
        let study = bases().unwrap().remove(0);
        let ready = ready(&study).unwrap();
        let line = Line::new(&ready.entry, Case::Edge);
        assert_eq!((reach(line.farthest), reach(line.blocking)),
            ("3977 m".to_owned(), "1669 m".to_owned()));
        assert_eq!(line.cause, Some(Mechanism::UnwantedEmissions));
        let area = Area::new(&ready, Case::Edge).unwrap();
        assert_eq!(area.size_text(), "36.5 km\u{b2}");
        assert_eq!(area.zones, [Zone::Interference, Zone::Both]);
        assert_eq!(area.cause(), Some("interference"));
    }

    #[test]
    fn the_view_holds_the_area()
    {
        for study in bases().unwrap()
        {
            let ready = ready(&study).unwrap();
            assert_eq!(Area::new(&ready, Case::Geometry).unwrap().view, OPENING);
        }
        let mut study = bases().unwrap().remove(0);
        let area = |study: &StudyInput, case| Area::new(&ready(study).unwrap(), case).unwrap();
        assert_eq!(area(&study, Case::Edge).view, EDGE);
        study.propagation.model = scenarios::input::PathLoss::FreeSpace;
        let free = area(&study, Case::Geometry);
        assert!(free.size.is_some_and(|size| size > 50.0) && !free.size_text().contains('.'));
        assert_eq!(free.view.larger(OPENING), free.view);
        assert_eq!(OPENING.larger(free.view), free.view);
        assert!(free.view.holds(METZ.bounds) && !free.view.fills);
    }

    #[test]
    fn the_last_step_of_the_demo_returns_to_blocking()
    {
        let mut study = bases().unwrap().remove(2);
        study.mask = presets::mask_case_4();
        let (distance, direction, cause, _) = answer(&study, Case::Geometry);
        assert_eq!((distance.as_str(), direction, cause), ("745 m", Direction::Both, "blocking"));
    }

    /// Reference case with an I/N criterion.
    fn noise(ratio: f64) -> Line
    {
        let mut study = bases().unwrap().remove(0);
        study.criterion.rule = scenarios::input::Rule::NoiseRatio;
        study.criterion.noise_figure_db = Some(9.0);
        study.criterion.noise_ratio_db = Some(ratio);
        Line::new(&ready(&study).unwrap().entry, Case::Geometry)
    }

    #[test]
    fn a_limit_past_the_pocsag_site_keeps_its_distance()
    {
        let line = noise(-6.0);
        let Contour::At(distance) = line.farthest.contour else { panic!("{line:?}") };
        assert!(distance.value() > 4200.0);
        assert_eq!(line.direction, Direction::Both);
        assert_eq!(line.sentence(), format!(
            "Within {:.0} m of the DAB+ tower, a pager may miss an alert.",
            distance.value(),
        ));
    }

    #[test]
    fn equal_sides_have_no_direction()
    {
        let line = noise(12.0);
        let Contour::At(distance) = line.farthest.contour else { panic!("{line:?}") };
        assert!((1669.0..4200.0).contains(&distance.value()), "{line:?}");
        assert_eq!(line.direction, Direction::Both);
        assert_eq!(line.cause, Some(Mechanism::UnwantedEmissions));
    }
}
