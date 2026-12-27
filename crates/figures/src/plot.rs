//! Axes and curves.

use crate::notes::number;
use crate::svg::{Anchor, Figure, INK, MUTED, Style};

/// Left edge of the plot area.
const LEFT: f64 = 64.0;

/// Room on the right for the names of the lines.
const RIGHT: f64 = 168.0;

/// Same as [`RIGHT`], for half a screen.
const NARROW_RIGHT: f64 = 138.0;

/// Height of the plot area.
const HEIGHT: f64 = 340.0;

/// Same as [`HEIGHT`], for half a screen.
const NARROW_HEIGHT: f64 = 270.0;

/// Largest number of ticks of a linear axis.
const MAX_TICKS: u16 = 200;

/// Smallest gap between two names, in pixels.
const NAME_GAP: f64 = 15.0;

/// Range of an axis with its ticks.
pub(crate) struct Axis<'a>
{
    pub(crate) label: &'a str,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) ticks: Vec<f64>,
    pub(crate) logarithmic: bool,
}

impl<'a> Axis<'a>
{
    /// Returns a linear axis that covers `min` to `max`, with a tick every `step`.
    pub(crate) fn linear(label: &'a str, min: f64, max: f64, step: f64) -> Self
    {
        let (first, last) = ((min / step).floor(), (max / step).ceil());
        // The count is bounded: adding 1 to an infinite or huge value changes nothing.
        let ticks = (0..MAX_TICKS)
            .map(|index| first + f64::from(index))
            .take_while(|index| index.is_finite() && *index <= last)
            .map(|index| index * step)
            .collect();
        Self { label, min: first * step, max: last * step, ticks, logarithmic: false }
    }

    /// Returns a logarithmic axis in metres.
    pub(crate) fn distance(label: &'a str, min: f64, max: f64) -> Self
    {
        let decades = [1.0, 10.0, 100.0, 1e3, 1e4, 1e5];
        let ticks = decades.iter().flat_map(|decade| [1.0, 2.0, 5.0].map(|digit| digit * decade));
        let ticks = ticks.filter(|tick| (min..=max).contains(tick)).collect();
        Self { label, min, max, ticks, logarithmic: true }
    }

    /// Returns the place of a value between 0 and 1.
    fn fraction(&self, value: f64) -> f64
    {
        match self.logarithmic
        {
            true => (value / self.min).ln() / (self.max / self.min).ln(),
            false => (value - self.min) / (self.max - self.min),
        }
    }
}

/// Plot area with its axes.
pub(crate) struct Plot<'a>
{
    x: Axis<'a>,
    y: Axis<'a>,
    top: f64,
    /// Right edge and height of the plot area.
    right: f64,
    height: f64,
    names: Vec<(f64, String)>,
}

impl<'a> Plot<'a>
{
    /// Draws the grid and the axes under the current content of a figure.
    pub(crate) fn new(figure: &mut Figure, x: Axis<'a>, y: Axis<'a>) -> Self
    {
        let (room, height) = match figure.style
        {
            Style::HalfScreen => (NARROW_RIGHT, NARROW_HEIGHT),
            Style::Report | Style::Screen => (RIGHT, HEIGHT),
        };
        let (left, right) = (LEFT, figure.style.width() - room);
        let plot = Self { x, y, top: figure.y + 26.0, right, height, names: Vec::new() };
        let bottom = plot.top + height;
        for tick in &plot.y.ticks
        {
            let y = plot.vertical(*tick);
            figure.hairline((left, y), (right, y));
            figure.text(left - 8.0, y + 4.0, Anchor::End, MUTED, &number(*tick, 2));
        }
        for tick in &plot.x.ticks
        {
            let x = plot.horizontal(*tick);
            figure.hairline((x, plot.top), (x, bottom));
            figure.text(x, bottom + 17.0, Anchor::Middle, MUTED, &number(*tick, 2));
        }
        figure.text(left, plot.top - 10.0, Anchor::Start, INK, plot.y.label);
        figure.text(f64::midpoint(left, right), bottom + 36.0, Anchor::Middle, INK, plot.x.label);
        figure.y = bottom + 38.0;
        plot
    }

    /// Returns the abscissa of a value.
    pub(crate) fn horizontal(&self, value: f64) -> f64
    {
        LEFT + (self.right - LEFT) * self.x.fraction(value)
    }

    /// Returns the ordinate of a value.
    pub(crate) fn vertical(&self, value: f64) -> f64
    {
        self.top + self.height * (1.0 - self.y.fraction(value))
    }

    /// Returns the top and the height of the plot area.
    pub(crate) fn extent(&self) -> (f64, f64)
    {
        (self.top, self.height)
    }

    /// Draws a curve and names its right end.
    pub(crate) fn curve
    (
        &mut self,
        figure: &mut Figure,
        points: &[(f64, f64)],
        colour: &str,
        dashed: bool,
        name: &str,
    )
    {
        let mut data = String::new();
        for (x, y) in points
        {
            let command = if data.is_empty() { 'M' } else { 'L' };
            let (x, y) = (self.horizontal(*x), self.vertical(*y));
            data.push_str(&format!("{command}{x:.1} {y:.1}"));
        }
        figure.path(&data, colour, dashed);
        if let Some((_, last)) = points.last().filter(|_| !name.is_empty())
        {
            self.names.push((self.vertical(*last), name.to_owned()));
        }
    }

    /// Draws a horizontal threshold and names it.
    pub(crate) fn threshold(&mut self, figure: &mut Figure, value: f64, name: &str)
    {
        let ends = [(self.x.min, value), (self.x.max, value)];
        self.curve(figure, &ends, MUTED, true, name);
    }

    /// Marks a point and writes a text next to it.
    pub(crate) fn mark
    (
        &self,
        figure: &mut Figure,
        at: (f64, f64),
        colour: &str,
        shift: (f64, f64),
        text: &str,
    )
    {
        let (x, y) = (self.horizontal(at.0), self.vertical(at.1));
        figure.marker((x, y), colour);
        let anchor = if shift.0 < 0.0 { Anchor::End } else { Anchor::Start };
        figure.text(x + shift.0, y + shift.1, anchor, INK, text);
    }

    /// Writes the names of the lines, moved apart where they would overlap.
    pub(crate) fn finish(mut self, figure: &mut Figure)
    {
        self.names.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut previous = f64::NEG_INFINITY;
        let x = self.right;
        for (y, name) in &self.names
        {
            let place = y.max(previous + NAME_GAP);
            if place > *y
            {
                figure.hairline((x + 1.0, *y), (x + 7.0, place));
            }
            figure.text(x + 8.0, place + 4.0, Anchor::Start, INK, name);
            previous = place;
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_linear_axis_covers_its_values()
    {
        let axis = Axis::linear("", -131.0, 12.0, 20.0);
        assert_eq!((axis.min, axis.max, axis.ticks.len()), (-140.0, 20.0, 9));
        assert!((axis.fraction(-60.0) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn an_unbounded_range_ends()
    {
        for (min, max) in [(f64::NEG_INFINITY, 0.0), (0.0, f64::INFINITY), (-1e300, 1e300)]
        {
            assert!(Axis::linear("", min, max, 20.0).ticks.len() <= usize::from(MAX_TICKS));
        }
    }

    #[test]
    fn a_distance_axis_is_logarithmic()
    {
        let axis = Axis::distance("", 100.0, 10_000.0);
        assert_eq!(axis.ticks, [100.0, 200.0, 500.0, 1e3, 2e3, 5e3, 1e4]);
        assert!((axis.fraction(1e3) - 0.5).abs() < 1e-12);
    }
}
