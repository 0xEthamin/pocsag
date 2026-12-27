//! Exclusion map over an image of the site.

use std::f64::consts::FRAC_PI_4;

use physics::{Assessment, Case, Geographic, Grid, Layout, LocalFrame, Mechanism, Metres};
use physics::{PhysicsError, Position};

use crate::entry::Entry;
use crate::error::FigureError;
use crate::notes::{self, Rule, mechanism, number};
use crate::svg::{Anchor, BLUE, Figure, INK, Item, Key, MUTED, RED, WIDTH};

/// Side of a cell on the image, in metres.
const CELL: f64 = 25.0;

/// Distance from the centre of the largest square to its sides, in metres.
const LARGEST: f64 = 160e3;

/// Same for each square, from the smallest.
const REACHES: [f64; 5] = [10e3, 20e3, 40e3, 80e3, LARGEST];

/// Margin of the drawing in the figure.
const MARGIN: f64 = 20.0;

/// Smallest room around the sites, in metres.
const MIN_PADDING: f64 = 250.0;

/// Room around the excluded area and the sites, as a share of their extent.
const PADDING: f64 = 0.12;

/// Image in the EPSG:3857 projection, north up.
#[derive(Clone, Copy, Debug)]
pub struct Basemap<'a>
{
    /// Address of the image, relative to the figure.
    pub href: &'a str,
    /// Width in pixels.
    pub width: f64,
    /// Height in pixels.
    pub height: f64,
    /// South, west, north and east limits, in degrees.
    pub bounds: [f64; 4],
    /// Credit of the image.
    pub credit: &'a str,
}

/// IGN map of Metz, written by `tools/basemap/fetch.py`.
pub const METZ: Basemap = Basemap
{
    href: "plan.jpg",
    width: 4096.0,
    height: 2800.0,
    bounds: [49.075, 6.06, 49.16, 6.25],
    credit: "Plan IGN, (c) IGN, Licence Ouverte 2.0. DAB+ site: (c) OpenStreetMap contributors",
};

/// Areas in square kilometres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Areas
{
    /// At least one criterion fails.
    pub(crate) excluded: f64,
    /// Excluded, with the lowest margin on blocking.
    pub(crate) blocking_limits: f64,
    /// Excluded, with the lowest margin on the interference, unwanted emissions first.
    pub(crate) emissions_limit: f64,
    /// Excluded, with the lowest margin on the interference, selectivity first.
    pub(crate) selectivity_limits: f64,
    /// The blocking criterion fails.
    pub(crate) blocking_fails: f64,
    /// The criterion on the interference fails.
    pub(crate) interference_fails: f64,
}

/// Part of the excluded area, by criterion that fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone
{
    /// The blocking criterion alone.
    Blocking,
    /// The criterion on the interference alone.
    Interference,
    /// Both criteria.
    Both,
}

impl Zone
{
    /// Every zone.
    const ALL: [Self; 3] = [Self::Blocking, Self::Interference, Self::Both];

    /// Tells whether a cell belongs to the zone.
    fn holds(self, cell: &Assessment) -> bool
    {
        let fails = (cell.blocking_fails(), cell.interference_fails());
        fails == match self
        {
            Self::Blocking => (true, false),
            Self::Interference => (false, true),
            Self::Both => (true, true),
        }
    }

    /// Returns the colour and the opacity of the zone.
    fn look(self) -> (&'static str, f64)
    {
        match self
        {
            Self::Blocking => (BLUE, 0.4),
            Self::Interference => (RED, 0.2),
            Self::Both => (RED, 0.5),
        }
    }

    /// Returns the text of the zone in a legend.
    fn name(self) -> &'static str
    {
        match self
        {
            Self::Blocking => "Blocking only",
            Self::Interference => "Interference only",
            Self::Both => "Blocking and interference",
        }
    }
}

/// Exclusion area of a study on an image.
pub struct ExclusionMap<'a>
{
    entry: &'a Entry,
    case: Case,
    image: Basemap<'a>,
    frame: LocalFrame,
    pocsag: Position,
    /// Side of a cell, in metres.
    cell: f64,
    grid: Grid,
}

/// Returns the ordinate of a latitude in EPSG:3857, for a radius of 1.
fn mercator(latitude: f64) -> f64
{
    (FRAC_PI_4 + latitude.to_radians() / 2.0).tan().ln()
}

impl<'a> ExclusionMap<'a>
{
    /// Evaluates a study over the whole image, for transmitters at `dab` and
    /// `pocsag`.
    ///
    /// # Errors
    ///
    /// Rejects a site outside the image and an image with more than 250 000
    /// cells.
    pub fn new
    (
        entry: &'a Entry,
        case: Case,
        dab: Geographic,
        pocsag: Geographic,
        image: Basemap<'a>,
    ) -> Result<Self, FigureError>
    {
        let [south, west, north, east] = image.bounds;
        for (site, name) in [(dab, "DAB+ transmitter"), (pocsag, "POCSAG transmitter")]
        {
            let inside = (south..=north).contains(&site.latitude())
                && (west..=east).contains(&site.longitude());
            if !inside
            {
                return Err(FigureError::SiteOutsideImage(name));
            }
        }
        let frame = LocalFrame::new(dab);
        let pocsag = frame.position(pocsag)?;
        Ok(Self::on(entry, case, frame, pocsag, image, CELL)?)
    }

    /// Evaluates a study over an image with cells of `cell` metres.
    fn on
    (
        entry: &'a Entry,
        case: Case,
        frame: LocalFrame,
        pocsag: Position,
        image: Basemap<'a>,
        cell: f64,
    ) -> Result<Self, PhysicsError>
    {
        let [south, west, north, east] = image.bounds;
        let corner = frame.position(Geographic::new(south, west)?)?;
        let opposite = frame.position(Geographic::new(north, east)?)?;
        let count = |length: f64| (1..=u16::MAX)
            .take_while(|count| f64::from(*count) * cell <= length)
            .last()
            .unwrap_or(0);
        let layout = Layout
        {
            south_west: Position::new(corner.east() + cell / 2.0, corner.north() + cell / 2.0)?,
            step: Metres::new(cell)?,
            columns: count(opposite.east() - corner.east()),
            rows: count(opposite.north() - corner.north()),
        };
        let grid = Grid::new(&entry.model, pocsag, layout, case)?;
        Ok(Self { entry, case, image, frame, pocsag, cell, grid })
    }

    /// Evaluates the study on a square around the DAB+ transmitter, with `cells`
    /// cells from the centre to a side at `reach` metres.
    fn around(&self, reach: f64, cells: f64) -> Result<Self, PhysicsError>
    {
        let corner = self.frame.point(Position::new(-reach, -reach)?)?;
        let opposite = self.frame.point(Position::new(reach, reach)?)?;
        let bounds =
            [corner.latitude(), corner.longitude(), opposite.latitude(), opposite.longitude()];
        let [south, west, north, east] = bounds;
        let ratio = (mercator(north) - mercator(south)) / (east - west).to_radians();
        let image = Basemap { href: "", height: self.image.width * ratio, bounds, ..self.image };
        Self::on(self.entry, self.case, self.frame, self.pocsag, image, reach / cells)
    }

    /// Returns the map, on a larger square if the image cuts the excluded area.
    ///
    /// The square has no image and larger cells, 1 % of the distance to its side
    /// or less. The largest square, 320 km wide, can still cut the area.
    ///
    /// # Errors
    ///
    /// None in practice: the squares lie inside the ranges of the model.
    pub fn widened(self) -> Result<Self, PhysicsError>
    {
        if !self.is_cut()
        {
            return Ok(self);
        }
        for reach in REACHES
        {
            // The coarse square costs little and rejects most of the sizes.
            if self.around(reach, 20.0)?.is_cut()
            {
                continue;
            }
            let map = self.around(reach, 200.0)?;
            if !map.is_cut()
            {
                return Ok(map);
            }
        }
        self.around(LARGEST, 200.0)
    }

    /// Returns the south, west, north and east limits of the map, in degrees.
    #[must_use]
    pub fn bounds(&self) -> [f64; 4]
    {
        self.image.bounds
    }

    /// Returns the south, west, north and east limits of the excluded area, in
    /// degrees, or `None` without excluded cell.
    ///
    /// # Errors
    ///
    /// None in practice: the cells lie inside the map.
    pub fn extent(&self) -> Result<Option<[f64; 4]>, PhysicsError>
    {
        let half = self.cell / 2.0;
        let mut extent: Option<[f64; 4]> = None;
        for (row, cells) in self.rows()
        {
            let excluded = |cell: &Assessment| cell.exclusion().is_some();
            let ends = [cells.iter().position(excluded), cells.iter().rposition(excluded)];
            for column in ends.into_iter().flatten().filter_map(|column| u16::try_from(column).ok())
            {
                let centre = self.grid.layout().position(column, row)?;
                let (east, north) = (centre.east(), centre.north());
                let low = self.frame.point(Position::new(east - half, north - half)?)?;
                let high = self.frame.point(Position::new(east + half, north + half)?)?;
                let cell = [low.latitude(), low.longitude(), high.latitude(), high.longitude()];
                let [south, west, north, east] = extent.unwrap_or(cell);
                extent = Some([
                    south.min(cell[0]), west.min(cell[1]), north.max(cell[2]), east.max(cell[3]),
                ]);
            }
        }
        Ok(extent)
    }

    /// Returns the name of the study.
    pub(crate) fn name(&self) -> &str
    {
        &self.entry.name
    }

    /// Tells whether the study uses the I/N criterion.
    pub(crate) fn uses_noise(&self) -> bool
    {
        self.entry.model.noise().is_some()
    }

    /// Returns the case of the wanted level.
    pub(crate) fn case(&self) -> Case
    {
        self.case
    }

    /// Returns the rows of cells, from the south.
    fn rows(&self) -> impl Iterator<Item = (u16, &[Assessment])>
    {
        (0_u16..).zip(self.grid.cells().chunks(usize::from(self.grid.layout().columns)))
    }

    /// Tells whether the excluded area reaches the border of the image.
    #[must_use]
    pub fn is_cut(&self) -> bool
    {
        let last = self.grid.layout().rows.saturating_sub(1);
        self.rows().any(|(row, cells)|
        {
            let border = row == 0 || row == last;
            let ends = [cells.first(), cells.last()];
            let ends = ends.into_iter().flatten().any(|cell| cell.exclusion().is_some());
            ends || (border && cells.iter().any(|cell| cell.exclusion().is_some()))
        })
    }

    /// Adds up the cells by criterion and by mechanism.
    pub(crate) fn areas(&self) -> Areas
    {
        let cell_area = self.cell * self.cell / 1e6;
        let mut areas = Areas::default();
        for cell in self.grid.cells()
        {
            areas.blocking_fails += if cell.blocking_fails() { cell_area } else { 0.0 };
            areas.interference_fails += if cell.interference_fails() { cell_area } else { 0.0 };
            let Some(mechanism) = cell.exclusion() else { continue };
            areas.excluded += cell_area;
            match mechanism
            {
                Mechanism::Blocking => areas.blocking_limits += cell_area,
                Mechanism::UnwantedEmissions => areas.emissions_limit += cell_area,
                Mechanism::Selectivity => areas.selectivity_limits += cell_area,
            }
        }
        areas
    }

    /// Returns the pixel of the image at a position in metres.
    fn pixel(&self, east: f64, north: f64) -> Result<(f64, f64), PhysicsError>
    {
        let point = self.frame.point(Position::new(east, north)?)?;
        let [low, left, high, right] = self.image.bounds;
        let x = (point.longitude() - left) / (right - left) * self.image.width;
        let share =
            (mercator(high) - mercator(point.latitude())) / (mercator(high) - mercator(low));
        Ok((x, share * self.image.height))
    }

    /// Returns the part of the image to show: the excluded area and the sites.
    fn view(&self) -> Result<View, PhysicsError>
    {
        let mut corners = [(0.0, 0.0), (self.pocsag.east(), self.pocsag.north())].to_vec();
        for (row, cells) in self.rows()
        {
            for (column, _) in (0_u16..).zip(cells).filter(|(_, cell)| cell.exclusion().is_some())
            {
                let position = self.grid.layout().position(column, row)?;
                corners.push((position.east(), position.north()));
            }
        }
        let bound = |pick: fn(&(f64, f64)) -> f64, best: fn(f64, f64) -> f64|
        {
            corners.iter().map(pick).reduce(best).unwrap_or(0.0)
        };
        let (west, east) = (bound(|p| p.0, f64::min), bound(|p| p.0, f64::max));
        let (south, north) = (bound(|p| p.1, f64::min), bound(|p| p.1, f64::max));
        let padding = (PADDING * (east - west).max(north - south)).max(MIN_PADDING);
        let (x0, y0) = self.pixel(west - padding, north + padding)?;
        let (x1, y1) = self.pixel(east + padding, south - padding)?;
        let (x0, y0) = (x0.max(0.0), y0.max(0.0));
        let (x1, y1) = (x1.min(self.image.width), y1.min(self.image.height));
        let scale = (WIDTH - 2.0 * MARGIN) / (x1 - x0);
        Ok(View { x0, y0, width: x1 - x0, height: y1 - y0, scale, top: 0.0 })
    }

    /// Returns the outline of the cells that `chosen` accepts, by runs of a row.
    fn cells
    (
        &self,
        view: &View,
        chosen: impl Fn(&Assessment) -> bool,
    ) -> Result<String, PhysicsError>
    {
        let layout = self.grid.layout();
        let mut data = String::new();
        for (row, cells) in self.rows()
        {
            let mut start = None;
            // The extra cell closes a run that reaches the end of the row.
            let flags = cells.iter().map(&chosen).chain([false]);
            for (column, inside) in (0_u16..).zip(flags)
            {
                match (start, inside)
                {
                    (None, true) => start = Some(column),
                    (Some(first), false) =>
                    {
                        let corner = layout.position(first, row)?;
                        let end = layout.position(column, row)?;
                        let half = self.cell / 2.0;
                        let (x0, y0) =
                            view.place(self.pixel(corner.east() - half, corner.north() + half)?);
                        let (x1, y1) =
                            view.place(self.pixel(end.east() - half, end.north() - half)?);
                        data.push_str(&format!("M{x0:.1} {y0:.1}H{x1:.1}V{y1:.1}H{x0:.1}Z"));
                        start = None;
                    }
                    _ => (),
                }
            }
        }
        Ok(data)
    }

    /// Returns the line where a margin is zero, between the centres of the cells.
    fn contour
    (
        &self,
        view: &View,
        margin: impl Fn(&Assessment) -> f64,
    ) -> Result<String, PhysicsError>
    {
        let layout = self.grid.layout();
        let rows: Vec<_> = self.rows().collect();
        let mut data = String::new();
        for ((row, below), (_, above)) in rows.iter().zip(rows.iter().skip(1))
        {
            let squares = below.windows(2).zip(above.windows(2));
            for (column, (low, high)) in (0_u16..).zip(squares)
            {
                let ([a, b], [d, c]) = (low, high) else { continue };
                let corners =
                [
                    (0.0, 0.0, margin(a)),
                    (1.0, 0.0, margin(b)),
                    (1.0, 1.0, margin(c)),
                    (0.0, 1.0, margin(d)),
                ];
                let origin = layout.position(column, *row)?;
                let next = corners.iter().cycle().skip(1);
                let mut command = 'M';
                for (from, to) in corners.iter().zip(next)
                {
                    if (from.2 < 0.0) == (to.2 < 0.0)
                    {
                        continue;
                    }
                    let share = from.2 / (from.2 - to.2);
                    let east = origin.east() + self.cell * (from.0 + share * (to.0 - from.0));
                    let north = origin.north() + self.cell * (from.1 + share * (to.1 - from.1));
                    let (x, y) = view.place(self.pixel(east, north)?);
                    data.push_str(&format!("{command}{x:.1} {y:.1}"));
                    command = if command == 'M' { 'L' } else { 'M' };
                }
            }
        }
        Ok(data)
    }

    /// Draws the map.
    ///
    /// # Errors
    ///
    /// None in practice: both sites and the cells lie inside the image.
    pub fn draw(&self) -> Result<String, PhysicsError>
    {
        let criterion = self.entry.study.criterion;
        let rule = Rule::new(self.entry);
        let edge = number(criterion.edge_wanted.value(), 2);
        let (condition, level) = match self.case
        {
            _ if criterion.noise.is_some() =>
            {
                ("I/N criterion, any C".to_owned(), String::new())
            }
            Case::Geometry =>
            {
                ("C computed from the POCSAG transmitter".to_owned(), String::new())
            }
            Case::Edge =>
            {
                (format!("hypothetical pager at C = {edge} dBm"), format!(" with C = {edge} dBm"))
            }
        };
        let areas = self.areas();
        let mut figure = Figure::new(
            &format!("{}: exclusion area on the map of Metz, {condition}", self.entry.name),
            &self.summary(&areas),
        );
        let zones = self.zones();
        let blocking = number(self.entry.study.receiver.blocking.level.value(), 2);
        let ratio_line = format!("{}{level}", rule.equality());
        let blocking_line = format!("DAB+ power = {blocking} dBm");
        let mut items: Vec<Item> = Vec::with_capacity(zones.len() + 2);
        for zone in &zones
        {
            let (colour, opacity) = zone.look();
            items.push((Key::Fill(opacity), colour, zone.name()));
        }
        items.push((Key::Line { dashed: false }, RED, &ratio_line));
        items.push((Key::Line { dashed: false }, BLUE, &blocking_line));
        figure.legend(&items);

        let view = View { top: figure.y + 8.0, ..self.view()? };
        self.background(&mut figure, &view);
        for zone in &zones
        {
            let data = self.cells(&view, |cell| zone.holds(cell))?;
            let (colour, opacity) = zone.look();
            figure.push(&format!(
                "<path d=\"{data}\" fill=\"{colour}\" fill-opacity=\"{opacity}\"/>",
            ));
        }
        figure.path(&self.contour(&view, |cell| cell.blocking_margin.value())?, BLUE, false);
        figure.path(&self.contour(&view, |cell| cell.interference_margin.value())?, RED, false);
        self.sites(&mut figure, &view)?;
        self.scale(&mut figure, &view)?;
        figure.y = view.top + view.height * view.scale;
        let place = (WIDTH - MARGIN, figure.y + 14.0);
        figure.text(place.0, place.1, Anchor::End, MUTED, self.image.credit);
        figure.y += 8.0;
        figure.notes(&[
            ("Assumptions", &self.assumptions()?),
            ("Validity", &self.validity()),
        ]);
        Ok(figure.finish())
    }

    /// Returns the excluded area in square kilometres, or `None` if the image
    /// cuts it.
    #[must_use]
    pub fn excluded_area(&self) -> Option<f64>
    {
        (!self.is_cut()).then(|| self.areas().excluded)
    }

    /// Returns the zones that hold at least one cell.
    #[must_use]
    pub fn zones(&self) -> Vec<Zone>
    {
        let present = |zone: &Zone| self.grid.cells().iter().any(|cell| zone.holds(cell));
        Zone::ALL.into_iter().filter(present).collect()
    }

    /// Draws the zones and the limits of the criteria alone, as an SVG that
    /// covers the map and states its corners.
    ///
    /// # Errors
    ///
    /// None in practice: the cells lie inside the image.
    pub fn overlay(&self) -> Result<String, PhysicsError>
    {
        let (width, height) = (self.image.width, self.image.height);
        // This origin cancels the margin of a figure: a place is a pixel.
        let view = View { x0: MARGIN, y0: 0.0, width, height, scale: 1.0, top: 0.0 };
        let [south, west, north, east] = self.image.bounds;
        let mut text = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" \
             data-bounds=\"[[{south},{west}],[{north},{east}]]\">",
        );
        for zone in Zone::ALL
        {
            let data = self.cells(&view, |cell| zone.holds(cell))?;
            let (colour, opacity) = zone.look();
            text.push_str(&format!(
                "<path d=\"{data}\" fill=\"{colour}\" fill-opacity=\"{opacity}\"/>",
            ));
        }
        let limits =
        [
            (self.contour(&view, |cell| cell.blocking_margin.value())?, BLUE),
            (self.contour(&view, |cell| cell.interference_margin.value())?, RED),
        ];
        for (data, colour) in limits
        {
            text.push_str(&format!(
                "<path d=\"{data}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"2.5\" \
                 stroke-linecap=\"round\" vector-effect=\"non-scaling-stroke\"/>",
            ));
        }
        text.push_str("</svg>");
        Ok(text)
    }

    /// States the area and its limiting mechanisms.
    fn summary(&self, areas: &Areas) -> String
    {
        if self.is_cut()
        {
            return "The excluded area leaves the image, so its size is not given.".to_owned();
        }
        let parts =
        [
            (Mechanism::Blocking, areas.blocking_limits),
            (Mechanism::UnwantedEmissions, areas.emissions_limit),
            (Mechanism::Selectivity, areas.selectivity_limits),
        ];
        let parts: Vec<_> = parts
            .into_iter()
            .filter(|(_, area)| *area > 0.0)
            .map(|(zone, area)| format!("{} in {area:.1} km2", mechanism(Some(zone))))
            .collect();
        let limits = if parts.is_empty() { "none".to_owned() } else { parts.join(", ") };
        format!(
            "Excluded area {:.1} km2. Limiting mechanism, with the antenna pattern: {limits}.",
            areas.excluded,
        )
    }

    /// Draws the image, lightened.
    fn background(&self, figure: &mut Figure, view: &View)
    {
        let size = (view.width * view.scale, view.height * view.scale);
        let mut href = String::new();
        crate::svg::escape_into(self.image.href, &mut href);
        figure.push(&format!(
            "<svg x=\"{MARGIN}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" \
             viewBox=\"{:.1} {:.1} {:.1} {:.1}\">\
             <image href=\"{href}\" width=\"{}\" height=\"{}\"/></svg>",
            view.top, size.0, size.1, view.x0, view.y0, view.width, view.height,
            self.image.width, self.image.height,
        ));
        figure.rectangle(MARGIN, view.top, size, "#ffffff", 0.2);
    }

    /// Marks the two transmitters.
    fn sites(&self, figure: &mut Figure, view: &View) -> Result<(), PhysicsError>
    {
        let sites =
        [
            ((0.0, 0.0), "DAB+ transmitter", Anchor::Start, 10.0),
            ((self.pocsag.east(), self.pocsag.north()), "POCSAG transmitter", Anchor::End, -10.0),
        ];
        for ((east, north), name, anchor, shift) in sites
        {
            let (x, y) = view.place(self.pixel(east, north)?);
            figure.marker((x, y), INK);
            figure.text(x + shift, y - 8.0, anchor, INK, name);
        }
        Ok(())
    }

    /// Draws a scale bar of 1 km and the north arrow.
    fn scale(&self, figure: &mut Figure, view: &View) -> Result<(), PhysicsError>
    {
        let (from, _) = view.place(self.pixel(0.0, 0.0)?);
        let (to, _) = view.place(self.pixel(1000.0, 0.0)?);
        let y = view.top + view.height * view.scale - 14.0;
        let x = MARGIN + 14.0;
        figure.line((x, y), (x + to - from, y), INK, false);
        figure.text(x, y - 7.0, Anchor::Start, INK, "1 km");
        let (x, y) = (WIDTH - MARGIN - 18.0, view.top + 34.0);
        figure.line((x, y), (x, y - 18.0), INK, false);
        figure.path(&format!("M{:.1} {:.1}L{x:.1} {:.1}L{:.1} {:.1}", x - 4.0, y - 12.0, y - 18.0,
            x + 4.0, y - 12.0), INK, false);
        figure.text(x, y + 13.0, Anchor::Middle, INK, "N");
        Ok(())
    }

    /// Returns the assumptions of the map.
    fn assumptions(&self) -> Result<Vec<String>, PhysicsError>
    {
        let entry = self.entry;
        let mut lines = vec![
            notes::transmitter(entry),
            notes::wanted(entry),
            notes::receiver(entry),
            notes::path(entry),
            format!(
                "Geometry: sites {} km apart at the assumed map positions ({} km on the distance \
                 curves). DAB+ horizontal pattern applied, 0 degrees taken as north, {} dB of \
                 vertical attenuation.",
                number(self.pocsag.range().value() / 1e3, 2),
                number(entry.study.separation.value() / 1e3, 2),
                number(entry.study.dab.vertical_attenuation.value(), 1),
            ),
            format!(
                "Cells of {} m. The colour gives the criteria that fail.",
                self.cell,
            ),
        ];
        lines.extend(notes::noise(entry));
        let imposed = self.case == Case::Edge && entry.study.criterion.noise.is_none();
        if let (true, Some(weakest)) = (imposed, self.weakest_wanted()?)
        {
            // Rounded down, so that the bound stays true.
            let weakest = (10.0 * weakest).floor() / 10.0;
            lines.insert(0, format!(
                "C = {} dBm is imposed at each point and does not describe Metz: the model gives C \
                 of {weakest:.1} dBm or more inside the excluded area.",
                number(entry.study.criterion.edge_wanted.value(), 2),
            ));
        }
        Ok(lines)
    }

    /// Returns the lowest C that the POCSAG transmitter gives in the excluded
    /// cells, in dBm.
    fn weakest_wanted(&self) -> Result<Option<f64>, PhysicsError>
    {
        let mut weakest: Option<f64> = None;
        for (row, cells) in self.rows()
        {
            for (column, _) in (0_u16..).zip(cells).filter(|(_, cell)| cell.exclusion().is_some())
            {
                let position = self.grid.layout().position(column, row)?;
                let point = self.entry.model.on_map(position, self.pocsag, Case::Geometry);
                let level = point.wanted.value();
                weakest = Some(weakest.map_or(level, |lowest| lowest.min(level)));
            }
        }
        Ok(weakest)
    }

    /// Returns the flags of the study and of the excluded cells.
    fn validity(&self) -> Vec<String>
    {
        let excluded = || self.grid.cells().iter().filter(|cell| cell.exclusion().is_some());
        let cell_area = self.cell * self.cell / 1e6;
        let share = |flag: fn(&Assessment) -> bool|
        {
            excluded().filter(|cell| flag(cell)).fold(0.0, |area, _| area + cell_area)
        };
        let mut lines = vec![notes::study_validity(self.entry)];
        if !self.is_cut()
        {
            lines.push(format!(
                "Excluded area with a flag: {:.3} km2 closer than d0 to the DAB+ transmitter, \
                 {:.3} km2 closer than d0 to the POCSAG transmitter, {:.3} km2 below sensitivity \
                 without DAB+.",
                share(|cell| cell.domain.dab_too_close),
                share(|cell| cell.domain.pocsag_too_close),
                share(|cell| cell.domain.below_sensitivity),
            ));
        }
        lines
    }
}

/// Part of the image that a figure shows, in pixels of the image.
#[derive(Clone, Copy, Debug)]
struct View
{
    x0: f64,
    y0: f64,
    width: f64,
    height: f64,
    /// Figure units per pixel.
    scale: f64,
    /// Ordinate of the top in the figure.
    top: f64,
}

impl View
{
    /// Returns the place of a pixel in the figure.
    fn place(&self, (x, y): (f64, f64)) -> (f64, f64)
    {
        (MARGIN + (x - self.x0) * self.scale, self.top + (y - self.y0) * self.scale)
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use physics::defaults;

    fn with_map(case: Case, check: impl Fn(&ExclusionMap))
    {
        let entry = Entry::new("a", "b", "c", defaults::reference().unwrap()).unwrap();
        let (dab, pocsag) = (defaults::dab_site().unwrap(), defaults::pocsag_site().unwrap());
        check(&ExclusionMap::new(&entry, case, dab, pocsag, METZ).unwrap());
    }

    #[test]
    fn the_corners_of_the_image_have_their_pixels()
    {
        with_map(Case::Geometry, |map|
        {
            let [south, west, north, east] = METZ.bounds;
            for (latitude, longitude, x, y) in
            [
                (north, west, 0.0, 0.0),
                (south, east, METZ.width, METZ.height),
            ]
            {
                let point = Geographic::new(latitude, longitude).unwrap();
                let position = map.frame.position(point).unwrap();
                let got = map.pixel(position.east(), position.north()).unwrap();
                assert!((got.0 - x).abs() < 1e-6 && (got.1 - y).abs() < 1e-6, "{got:?}");
            }
        });
    }

    #[test]
    fn the_areas_by_mechanism_add_up()
    {
        for case in [Case::Geometry, Case::Edge]
        {
            with_map(case, |map|
            {
                let areas = map.areas();
                let sum = areas.blocking_limits + areas.emissions_limit + areas.selectivity_limits;
                assert!(!map.is_cut() && areas.excluded > 0.0);
                assert!((areas.excluded - sum).abs() < 1e-9);
            });
        }
    }

    #[test]
    fn the_overlay_draws_the_cells_at_their_pixels()
    {
        with_map(Case::Geometry, |map|
        {
            let text = map.overlay().unwrap();
            assert!(text.starts_with("<svg ") && text.contains("viewBox=\"0 0 4096 2800\""));
            assert_eq!(map.zones(), [Zone::Blocking, Zone::Both]);
            assert_eq!(map.excluded_area(), Some(map.areas().excluded));
            let row = map.rows().find(|(_, cells)| cells.iter().any(|c| c.exclusion().is_some()));
            let (row, cells) = row.unwrap();
            let column = cells.iter().position(|cell| cell.exclusion().is_some()).unwrap();
            let layout = map.grid.layout();
            let corner = layout.position(u16::try_from(column).unwrap(), row).unwrap();
            let half = CELL / 2.0;
            let (x, y) = map.pixel(corner.east() - half, corner.north() + half).unwrap();
            assert!(text.contains(&format!("M{x:.1} {y:.1}H")));
        });
    }

    #[test]
    fn at_the_edge_of_coverage_the_interference_reaches_past_blocking()
    {
        with_map(Case::Edge, |map| assert_eq!(map.zones(), [Zone::Interference, Zone::Both]));
    }

    #[test]
    fn the_report_and_the_page_colour_the_same_zones()
    {
        for case in [Case::Geometry, Case::Edge]
        {
            with_map(case, |map|
            {
                let (report, page) = (map.draw().unwrap(), map.overlay().unwrap());
                for zone in Zone::ALL
                {
                    let (colour, opacity) = zone.look();
                    let fill = format!("Z\" fill=\"{colour}\" fill-opacity=\"{opacity}\"");
                    let present = map.zones().contains(&zone);
                    assert_eq!(report.contains(&fill), present, "{zone:?}");
                    assert_eq!(page.contains(&fill), present, "{zone:?}");
                    assert_eq!(report.contains(zone.name()), present, "{zone:?}");
                }
            });
        }
    }

    #[test]
    fn rejects_a_site_outside_the_image()
    {
        let entry = Entry::new("a", "b", "c", defaults::reference().unwrap()).unwrap();
        let (dab, pocsag) = (defaults::dab_site().unwrap(), defaults::pocsag_site().unwrap());
        let outside = Geographic::new(49.05, 6.13).unwrap();
        let build = |dab, pocsag|
        {
            ExclusionMap::new(&entry, Case::Geometry, dab, pocsag, METZ).map(|_| ())
        };
        let error = |site| Err(FigureError::SiteOutsideImage(site));
        assert_eq!(build(outside, pocsag), error("DAB+ transmitter"));
        assert_eq!(build(dab, outside), error("POCSAG transmitter"));
    }

    /// Study in free space without antenna pattern, where the DAB+ power alone
    /// sets a circle.
    fn circle(blocking: f64) -> Entry
    {
        let mut study = defaults::reference().unwrap();
        study.propagation = study.propagation.free_space();
        study.dab.pattern =
            physics::HorizontalPattern::new([physics::Db::new(0.0).unwrap(); 36]).unwrap();
        study.receiver.blocking.level = physics::Dbm::new(blocking).unwrap();
        // The wanted signal hides the interference.
        study.pocsag.power = physics::Dbm::new(200.0).unwrap();
        Entry::new("a", "b", "c", study).unwrap()
    }

    fn widened(entry: &Entry, check: impl Fn(ExclusionMap))
    {
        let (dab, pocsag) = (defaults::dab_site().unwrap(), defaults::pocsag_site().unwrap());
        let map = ExclusionMap::new(entry, Case::Geometry, dab, pocsag, METZ).unwrap();
        assert!(map.is_cut() && map.excluded_area().is_none());
        check(map.widened().unwrap());
    }

    #[test]
    fn an_area_larger_than_the_image_keeps_its_shape()
    {
        for blocking in [-30.0, -35.0, -40.0, -45.0]
        {
            let entry = circle(blocking);
            let physics::Contour::At(radius) = entry.model.protection().blocking.contour else
            {
                panic!("no limit")
            };
            let radius = radius.value();
            widened(&entry, |map|
            {
                let expected = std::f64::consts::PI * radius * radius / 1e6;
                let area = map.excluded_area().unwrap();
                assert!((area / expected - 1.0).abs() < 0.005, "{area} for {expected}");
                let [south, west, north, east] = map.extent().unwrap().unwrap();
                let low = map.frame.position(Geographic::new(south, west).unwrap()).unwrap();
                let high = map.frame.position(Geographic::new(north, east).unwrap()).unwrap();
                for side in [-low.east(), -low.north(), high.east(), high.north()]
                {
                    assert!((side - radius).abs() <= map.cell, "{side} for {radius}");
                }
            });
        }
    }

    #[test]
    fn a_square_has_the_proportions_of_its_drawing()
    {
        widened(&circle(-35.0), |map|
        {
            let [south, west, north, east] = map.bounds();
            for (latitude, longitude, x, y) in
            [
                (north, west, 0.0, 0.0),
                (south, east, map.image.width, map.image.height),
            ]
            {
                let point = Geographic::new(latitude, longitude).unwrap();
                let position = map.frame.position(point).unwrap();
                let got = map.pixel(position.east(), position.north()).unwrap();
                assert!((got.0 - x).abs() < 1e-6 && (got.1 - y).abs() < 1e-6, "{got:?}");
            }
            assert!((map.image.height / map.image.width - 1.0).abs() < 0.01);
            assert!(map.overlay().unwrap().contains(&format!("data-bounds=\"[[{south},{west}]")));
        });
    }

    #[test]
    fn an_area_without_limit_stays_cut()
    {
        widened(&circle(-90.0), |map| assert!(map.is_cut() && map.excluded_area().is_none()));
    }

    #[test]
    fn an_area_inside_the_image_keeps_its_map()
    {
        let entry = Entry::new("a", "b", "c", defaults::reference().unwrap()).unwrap();
        let (dab, pocsag) = (defaults::dab_site().unwrap(), defaults::pocsag_site().unwrap());
        let map = ExclusionMap::new(&entry, Case::Edge, dab, pocsag, METZ).unwrap();
        let drawing = map.overlay().unwrap();
        let map = map.widened().unwrap();
        assert_eq!((map.bounds(), map.overlay().unwrap()), (METZ.bounds, drawing));
    }

    #[test]
    fn two_sites_at_one_point_give_a_finite_view()
    {
        let mut study = defaults::reference().unwrap();
        study.dab.conducted = physics::Dbm::new(14.0 + 30.0).unwrap();
        study.pocsag.power = physics::Dbm::new(100.0).unwrap();
        study.receiver.blocking.level = physics::Dbm::new(200.0).unwrap();
        let entry = Entry::new("a", "b", "c", study).unwrap();
        let site = defaults::dab_site().unwrap();
        let map = ExclusionMap::new(&entry, Case::Geometry, site, site, METZ).unwrap();
        assert!((map.areas().excluded).abs() < f64::EPSILON);
        let text = map.draw().unwrap();
        assert!(!text.contains("NaN") && !text.contains("inf\""));
    }
}
