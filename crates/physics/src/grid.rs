//! Assessment of a map area, cell by cell.

use crate::error::PhysicsError;
use crate::model::{Assessment, Case, Model};
use crate::pattern::Position;
use crate::units::Metres;

/// Largest number of cells of a grid.
const MAX_CELLS: usize = 250_000;

/// Regular grid of square cells, by rows from the south-west corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout
{
    /// Centre of the south-west cell.
    pub south_west: Position,
    /// Side of a cell.
    pub step: Metres,
    /// Cells along the west to east axis.
    pub columns: u16,
    /// Cells along the south to north axis.
    pub rows: u16,
}

impl Layout
{
    /// Returns the centre of a cell.
    ///
    /// # Errors
    ///
    /// Rejects a cell outside the coordinates that [`Position`] accepts.
    pub fn position(&self, column: u16, row: u16) -> Result<Position, PhysicsError>
    {
        let step = self.step.value();
        Position::new(
            self.south_west.east() + step * f64::from(column),
            self.south_west.north() + step * f64::from(row),
        )
    }
}

/// Assessments of the cells of a [`Layout`].
#[derive(Clone, Debug, PartialEq)]
pub struct Grid
{
    layout: Layout,
    cells: Vec<Assessment>,
}

impl Grid
{
    /// Evaluates each cell of `layout` at its centre, for a POCSAG transmitter
    /// at `pocsag`.
    ///
    /// # Errors
    ///
    /// Rejects an empty layout, more than 250 000 cells and cells outside the
    /// coordinates that [`Position`] accepts.
    pub fn new
    (
        model: &Model,
        pocsag: Position,
        layout: Layout,
        case: Case,
    ) -> Result<Self, PhysicsError>
    {
        let count = usize::from(layout.columns) * usize::from(layout.rows);
        if !(1..=MAX_CELLS).contains(&count)
        {
            return Err(PhysicsError::GridSize(count));
        }
        let mut cells = Vec::with_capacity(count);
        for row in 0..layout.rows
        {
            for column in 0..layout.columns
            {
                cells.push(model.on_map(layout.position(column, row)?, pocsag, case));
            }
        }
        Ok(Self { layout, cells })
    }

    /// Returns the layout of the cells.
    #[must_use]
    pub fn layout(&self) -> &Layout
    {
        &self.layout
    }

    /// Returns the cells by rows from the south-west corner.
    #[must_use]
    pub fn cells(&self) -> &[Assessment]
    {
        &self.cells
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::model::Mechanism;
    use crate::solver::Contour;
    use crate::{Db, HorizontalPattern, Limit, defaults};

    fn at(east: f64, north: f64) -> Position
    {
        Position::new(east, north).unwrap()
    }

    fn layout(columns: u16, rows: u16) -> Layout
    {
        Layout { south_west: at(-100.0, -200.0), step: Metres::new(50.0).unwrap(), columns, rows }
    }

    fn model() -> Model
    {
        Model::new(&defaults::reference().unwrap()).unwrap()
    }

    fn metres(limit: Limit) -> f64
    {
        let Contour::At(distance) = limit.contour else { panic!("no crossing: {limit:?}") };
        distance.value()
    }

    #[test]
    fn cells_run_by_rows_from_the_south_west()
    {
        let pocsag = at(4200.0, 0.0);
        let layout = layout(3, 2);
        let grid = Grid::new(&model(), pocsag, layout, Case::Geometry).unwrap();
        assert_eq!(grid.layout(), &layout);
        let centres =
        [
            (-100.0, -200.0), (-50.0, -200.0), (0.0, -200.0),
            (-100.0, -150.0), (-50.0, -150.0), (0.0, -150.0),
        ];
        let expected = centres.map(|(x, y)| model().on_map(at(x, y), pocsag, Case::Geometry));
        assert_eq!(grid.cells(), expected);
    }

    #[test]
    fn rejects_an_empty_or_oversized_grid()
    {
        let build = |columns, rows|
        {
            Grid::new(&model(), at(4200.0, 0.0), layout(columns, rows), Case::Edge).map(|_| ())
        };
        assert_eq!(build(0, 5), Err(PhysicsError::GridSize(0)));
        assert_eq!(build(501, 500), Err(PhysicsError::GridSize(250_500)));
        assert_eq!(build(500, 500), Ok(()));
    }

    #[test]
    fn rejects_cells_outside_the_map()
    {
        let layout = Layout { step: Metres::new(2e5).unwrap(), ..layout(3, 1) };
        assert!(Grid::new(&model(), at(4200.0, 0.0), layout, Case::Edge).is_err());
    }

    /// Checks each cell of a 6 km square against the contours of the line of
    /// the two sites, without antenna pattern.
    #[test]
    fn the_exclusion_area_follows_the_contours()
    {
        let mut study = defaults::reference().unwrap();
        study.dab.pattern = HorizontalPattern::new([Db::new(0.0).unwrap(); 36]).unwrap();
        study.receiver.blocking = defaults::en_300_113_blocking().unwrap();
        let model = Model::new(&study).unwrap();
        let protection = model.protection();
        let (towards, away) =
            (metres(protection.interference.towards), metres(protection.interference.away));
        let blocking = metres(protection.blocking);
        // The C/I contour is a circle that both crossings of the line define.
        let (centre, radius) = ((towards - away) / 2.0, f64::midpoint(towards, away));

        let layout = Layout
        {
            south_west: at(-3000.0, -3000.0),
            step: Metres::new(30.0).unwrap(),
            columns: 201,
            rows: 201,
        };
        let grid = Grid::new(&model, at(4200.0, 0.0), layout, Case::Geometry).unwrap();
        let mut found = [0_u32; 3];
        for (index, cell) in (0_u16..).zip(grid.cells())
        {
            let position = layout.position(index % 201, index / 201).unwrap();
            let in_ratio = (position.east() - centre).hypot(position.north()) < radius;
            let in_blocking = position.east().hypot(position.north()) < blocking;
            assert_eq!(cell.interference_fails(), in_ratio, "{position:?}");
            assert_eq!(cell.blocking_fails(), in_blocking, "{position:?}");
            assert_eq!(cell.exclusion().is_some(), in_ratio || in_blocking);
            match cell.exclusion()
            {
                None => found[0] += 1,
                Some(Mechanism::Blocking) => found[1] += 1,
                Some(_) => found[2] += 1,
            }
        }
        assert!(found.iter().all(|&count| count > 0), "{found:?}");
    }
}
