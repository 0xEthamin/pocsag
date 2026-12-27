//! Editors that drag the points of a curve or of an antenna pattern.
//!
//! A drag moves a draft. The scenario changes when the user drops the point, so
//! the results follow without a computation at each move.

use std::fmt::Write;

use leptos::ev::{KeyboardEvent, PointerEvent};
use leptos::prelude::*;
use scenarios::input::{AZIMUTHS, MAX_POINTS, Pair, StudyInput};
use web_sys::Element;

use crate::fields::number;
use crate::state::Workspace;

/// Size of the drawing of a curve, then its left, right, top and bottom edges.
const SIZE: (f64, f64) = (300.0, 196.0);
const EDGES: (f64, f64, f64, f64) = (40.0, 290.0, 14.0, 164.0);

/// Radius of the full power circle, and half the side of the polar drawing.
const RADIUS: f64 = 95.0;
const HALF: f64 = 120.0;

/// Attenuation at the centre of the polar drawing, in dB, if the pattern fits.
const DEEPEST: f64 = 15.0;

/// Angle between two azimuths of a pattern, in degrees.
const STEP: f64 = 10.0;

/// Curve that the user edits point by point.
#[derive(Clone, Copy)]
pub(crate) struct Chart
{
    /// Field of the scenario file.
    pub(crate) name: &'static str,
    /// Description of the drawing.
    pub(crate) title: &'static str,
    /// Text under the horizontal axis.
    pub(crate) axis: &'static str,
    /// Labels of the two number fields.
    pub(crate) labels: (&'static str, &'static str),
    /// Unit of the vertical axis.
    pub(crate) unit: &'static str,
    /// Range of the axes, which grow with the points.
    pub(crate) x: (f64, f64),
    pub(crate) y: (f64, f64),
    /// Draws the values downwards with a minus sign, as attenuations.
    pub(crate) is_downward: bool,
    /// Decimals of an offset.
    pub(crate) digits: i32,
    /// Colour class of the curve.
    pub(crate) class: &'static str,
    /// Offset of the paging channel, if the drawing shows it.
    pub(crate) channel: fn(&StudyInput) -> Option<f64>,
    pub(crate) get: fn(&StudyInput) -> &Vec<Pair>,
    pub(crate) set: fn(&mut StudyInput, Vec<Pair>),
}

/// Rounds to a number of decimals.
fn round(value: f64, digits: i32) -> f64
{
    let scale = 10.0_f64.powi(digits);
    (value * scale).round() / scale
}

/// Returns a round step that cuts a range in six parts at most.
pub(crate) fn step(span: f64) -> f64
{
    let rough = (span / 6.0).max(f64::MIN_POSITIVE);
    let base = 10.0_f64.powf(rough.log10().floor());
    let factor = [1.0, 2.0, 5.0].into_iter().find(|factor| factor * base >= rough * 0.999);
    base * factor.unwrap_or(10.0)
}

/// Lists the multiples of the step of a range that lie in it.
pub(crate) fn ticks(from: f64, to: f64, step: f64) -> impl Iterator<Item = f64>
{
    let first = (from / step - 1e-9).ceil();
    // A bounded count ends for any range.
    (0..64_i32)
        .map(move |index| (first + f64::from(index)) * step)
        .take_while(move |value| *value <= to + step * 1e-9)
        // No negative zero.
        .map(|value| value + 0.0)
}

/// Axes of a drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame
{
    x: (f64, f64),
    y: (f64, f64),
    is_downward: bool,
}

impl Frame
{
    /// Fits the axes to the points.
    fn new(chart: &Chart, points: &[Pair]) -> Self
    {
        let widen = |(low, high): (f64, f64), axis: usize|
        {
            points.iter().map(|point| point[axis]).fold((low, high), |(low, high), value|
            {
                (low.min(value), high.max(value))
            })
        };
        Self { x: widen(chart.x, 0), y: widen(chart.y, 1), is_downward: chart.is_downward }
    }

    /// Places a point in the drawing.
    fn place(&self, [x, y]: Pair) -> Pair
    {
        let (left, right, top, bottom) = EDGES;
        let across = (x - self.x.0) / (self.x.1 - self.x.0);
        let up = (y - self.y.0) / (self.y.1 - self.y.0);
        let down = if self.is_downward { up } else { 1.0 - up };
        [left + across * (right - left), top + down * (bottom - top)]
    }

    /// Reads the values at a place of the drawing.
    fn read(&self, [x, y]: Pair) -> Pair
    {
        let (left, right, top, bottom) = EDGES;
        let across = ((x - left) / (right - left)).clamp(0.0, 1.0);
        let down = ((y - top) / (bottom - top)).clamp(0.0, 1.0);
        let up = if self.is_downward { down } else { 1.0 - down };
        [self.x.0 + across * (self.x.1 - self.x.0), self.y.0 + up * (self.y.1 - self.y.0)]
    }
}

/// Moves the offset of a point between its neighbours, so the offsets stay in
/// order. Past a neighbour, the point stops one step before it.
fn shifted(points: &[Pair], index: usize, offset: f64, digits: i32) -> Option<f64>
{
    let gap = 10.0_f64.powi(-digits);
    let before = index.checked_sub(1).and_then(|index| points.get(index));
    let lowest = before.map_or(0.0, |point| round(point[0] + gap, 9));
    let highest = points.get(index + 1).map_or(f64::INFINITY, |point| round(point[0] - gap, 9));
    let is_between = before.is_none_or(|point| offset > point[0])
        && points.get(index + 1).is_none_or(|point| offset < point[0])
        && offset >= 0.0;
    let stopped = offset.min(highest).max(lowest);
    if is_between { Some(offset) } else { (stopped <= highest).then_some(stopped) }
}

/// Replaces the offset or the value of a point. The other one keeps its digits.
fn replaced(points: &[Pair], index: usize, axis: usize, value: f64, digits: i32) -> Vec<Pair>
{
    let value = if axis == 0 { shifted(points, index, value, digits) } else { Some(value) };
    let mut points = points.to_vec();
    if let (Some(point), Some(value)) = (points.get_mut(index), value)
    {
        point[axis] = value;
    }
    points
}

/// Adds a point in the middle of the segment that follows a point, or of the last
/// one. Returns the points and the index of the new one, if there is room.
fn with_middle(points: &[Pair], index: usize, digits: i32) -> Option<(Vec<Pair>, usize)>
{
    let start = index.min(points.len().checked_sub(2)?);
    let (from, to) = (points.get(start)?, points.get(start + 1)?);
    let gap = 10.0_f64.powi(-digits);
    if to[0] - from[0] < 2.0 * gap || points.len() >= MAX_POINTS
    {
        return None;
    }
    let middle = [
        round(f64::midpoint(from[0], to[0]), digits),
        round(f64::midpoint(from[1], to[1]), 1),
    ];
    let mut points = points.to_vec();
    points.insert(start + 1, middle);
    Some((points, start + 1))
}

/// Returns the index of the point of a list that is nearest to a place.
fn nearest(places: impl Iterator<Item = Pair>, [x, y]: Pair) -> usize
{
    let distances = places.map(|place| (place[0] - x).hypot(place[1] - y)).enumerate();
    distances.min_by(|one, other| one.1.total_cmp(&other.1)).map_or(0, |(index, _)| index)
}

/// Adds an element to a drawing.
macro_rules! draw
{
    ($out:expr, $($text:tt)*) =>
    {
        // A `String` accepts every text.
        let _ = write!($out, $($text)*);
    };
}

/// Draws a curve with its points. The texts are constants and numbers, so they
/// need no escape.
fn curve(chart: &Chart, frame: &Frame, points: &[Pair], chosen: usize, channel: Option<f64>)
    -> String
{
    let (left, right, top, bottom) = EDGES;
    let mut out = String::with_capacity(2048);
    for value in ticks(frame.y.0, frame.y.1, step(frame.y.1 - frame.y.0))
    {
        let y = frame.place([frame.x.0, value])[1];
        let sign = if frame.is_downward && value > 0.0 { "-" } else { "" };
        draw!(out, "<path class=\"ring\" d=\"M{left} {y:.1}H{right}\"/>");
        draw!(out, "<text x=\"{}\" y=\"{:.1}\" text-anchor=\"end\">{sign}{}</text>",
            left - 5.0, y + 4.0, figures::number(value, 3));
    }
    for value in ticks(frame.x.0, frame.x.1, step(frame.x.1 - frame.x.0))
    {
        draw!(out, "<text x=\"{:.1}\" y=\"177\" text-anchor=\"middle\">{}</text>",
            frame.place([value, frame.y.0])[0], figures::number(value, 3));
    }
    draw!(out, "<text x=\"165\" y=\"193\" text-anchor=\"middle\">{}</text>", chart.axis);
    draw!(out, "<text x=\"0\" y=\"9\">{}</text>", chart.unit);
    if let Some(offset) = channel.filter(|offset| (frame.x.0..=frame.x.1).contains(offset))
    {
        let x = frame.place([offset, frame.y.0])[0];
        let (at, anchor) = if x < 180.0 { (x + 5.0, "start") } else { (x - 5.0, "end") };
        draw!(out, "<path class=\"channel\" d=\"M{x:.1} {top}V{bottom}\"/>");
        draw!(out, "<text x=\"{at:.1}\" y=\"24\" text-anchor=\"{anchor}\" \
            font-weight=\"700\">POCSAG channel</text>");
    }
    let places: Vec<_> = points.iter().map(|point| frame.place(*point)).collect();
    // The end values hold outside the points.
    let line: Vec<_> = places.first().map(|[_, y]| [left, *y]).into_iter()
        .chain(places.iter().copied())
        .chain(places.last().map(|[_, y]| [right, *y]))
        .map(|[x, y]| format!("{x:.1},{y:.1}"))
        .collect();
    draw!(out, "<polyline class=\"line\" points=\"{}\"/>", line.join(" "));
    for (index, [x, y]) in places.into_iter().enumerate()
    {
        let (class, radius) = if index == chosen { ("pt on", 6) } else { ("pt", 4) };
        draw!(out, "<circle class=\"{class}\" cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{radius}\"/>");
    }
    out
}

/// Returns the place of a pointer in a drawing of a given size.
fn pointer(event: &PointerEvent, (width, height): (f64, f64)) -> Pair
{
    let frame = event_current_target(event).map(|element| element.get_bounding_client_rect());
    frame.map_or([0.0, 0.0], |frame|
    {
        [
            (f64::from(event.client_x()) - frame.left()) / frame.width().max(1.0) * width,
            (f64::from(event.client_y()) - frame.top()) / frame.height().max(1.0) * height,
        ]
    })
}

/// Returns the element that listens to an event.
fn event_current_target(event: &PointerEvent) -> Option<Element>
{
    use wasm_bindgen::JsCast;
    event.current_target().and_then(|target| target.dyn_into().ok())
}

/// Keeps the moves of a pointer that leaves the drawing.
fn capture(event: &PointerEvent)
{
    if let Some(element) = event_current_target(event)
    {
        // Without capture, a drag ends at the border.
        let _ = element.set_pointer_capture(event.pointer_id());
    }
}

/// Place where the pointer took a point. A click chooses the point and must not
/// move it, so a drag starts past a few pixels.
#[derive(Clone, Copy)]
struct Grip(RwSignal<Option<(i32, i32)>>);

impl Grip
{
    /// Smallest move of a drag, in pixels.
    const SLACK: i32 = 4;

    fn new() -> Self
    {
        Self(RwSignal::new(None))
    }

    /// Records the place of a press.
    fn press(self, event: &PointerEvent)
    {
        self.0.set(Some((event.client_x(), event.client_y())));
    }

    /// Tells whether the pointer has moved enough since the press.
    fn is_drag(self, event: &PointerEvent) -> bool
    {
        let is_near = self.0.get_untracked().is_some_and(|(x, y)|
        {
            (event.client_x() - x).abs().max((event.client_y() - y).abs()) < Self::SLACK
        });
        if !is_near
        {
            self.0.set(None);
        }
        !is_near
    }
}

/// Returns the step that an arrow key asks for.
fn arrow(event: &KeyboardEvent) -> Option<isize>
{
    let step = match event.key().as_str()
    {
        "ArrowRight" => 1,
        "ArrowLeft" => -1,
        _ => return None,
    };
    event.prevent_default();
    Some(step)
}

/// Builds the editor of a curve.
pub(crate) fn points(w: Workspace, chart: Chart) -> impl IntoView
{
    let Chart { name, title, labels, digits, class, get, set, .. } = chart;
    let draft = RwSignal::new(None::<Vec<Pair>>);
    let grip = Grip::new();
    let index = RwSignal::new(1_usize);
    let stored = Memo::new(move |_| w.read(|study| get(study).clone()));
    let list = move || draft.get().unwrap_or_else(|| stored.get());
    let chosen = move || index.get().min(list().len().saturating_sub(1));
    // The axes stay still during a drag.
    let frame = Memo::new(move |_| Frame::new(&chart, &stored.get()));
    let commit = move |points: Vec<Pair>|
    {
        w.edit(|study| set(study, points));
        w.forget(&[name]);
    };
    let cancel = move ||
    {
        if draft.with_untracked(Option::is_some)
        {
            draft.set(None);
        }
    };
    let press = move |event: PointerEvent|
    {
        if event.button() != 0
        {
            return;
        }
        capture(&event);
        grip.press(&event);
        let (frame, points) = (frame.get_untracked(), stored.get_untracked());
        let places = points.iter().map(|point| frame.place(*point));
        index.set(nearest(places, pointer(&event, SIZE)));
        draft.set(Some(points));
    };
    let drag = move |event: PointerEvent|
    {
        if event.buttons() == 0
        {
            // The release happened out of sight.
            cancel();
        }
        if let Some(points) = draft.get_untracked().filter(|_| grip.is_drag(&event))
        {
            let [x, y] = frame.get_untracked().read(pointer(&event, SIZE));
            let at = index.get_untracked();
            let points = replaced(&points, at, 0, round(x, digits), digits);
            draft.set(Some(replaced(&points, at, 1, round(y, 1), digits)));
        }
    };
    let release = move |_|
    {
        if let Some(points) = draft.get_untracked()
        {
            draft.set(None);
            commit(points);
        }
    };
    let key = move |event: KeyboardEvent|
    {
        if let Some(step) = arrow(&event)
        {
            let last = stored.with_untracked(Vec::len).saturating_sub(1);
            index.set(untrack(chosen).saturating_add_signed(step).min(last));
        }
    };
    let field = move |axis: usize|
    {
        let value = Memo::new(move |_|
        {
            list().get(chosen()).map(|point| point[axis].to_string()).unwrap_or_default()
        });
        let change = move |event|
        {
            let (points, at) = (stored.get_untracked(), untrack(chosen));
            if let Some(typed) = number(&event_target_value(&event))
            {
                commit(replaced(&points, at, axis, typed, digits));
            }
            // A text that is not a number, or an offset past a neighbour, gives
            // way to the value of the point.
            event_target::<web_sys::HtmlInputElement>(&event).set_value(&value.get_untracked());
        };
        let label = if axis == 0 { labels.0 } else { labels.1 };
        view!
        {
            <label>
                <span>{label}</span>
                <input type="text" inputmode="decimal" name=name autocomplete="off"
                    prop:value=value on:change=change/>
            </label>
        }
    };
    let add = move |_|
    {
        let added = with_middle(&stored.get_untracked(), untrack(chosen), digits);
        if let Some((points, at)) = added
        {
            commit(points);
            index.set(at);
        }
    };
    let remove = move |_|
    {
        let (mut points, at) = (stored.get_untracked(), untrack(chosen));
        if points.len() > 1
        {
            points.remove(at);
            commit(points);
        }
    };
    let full = move || with_middle(&stored.get(), chosen(), digits).is_none();
    let drawing = move ||
    {
        let channel = w.read(chart.channel);
        curve(&chart, &frame.get(), &list(), chosen(), channel)
    };
    view!
    {
        <svg class=format!("chart {class}") viewBox=format!("0 0 {} {}", SIZE.0, SIZE.1)
            tabindex="0" role="group"
            aria-label=format!("{title}. The left and right arrow keys choose a point.")
            on:pointerdown=press on:pointermove=drag on:pointerup=release
            on:pointercancel=move |_| cancel() on:keydown=key inner_html=drawing></svg>
        <div class="two">{field(0)}{field(1)}</div>
        <div class="acts">
            <button type="button" class="link" prop:disabled=full on:click=add>
                "Add a point"
            </button>
            <button type="button" class="link" on:click=remove
                prop:disabled=move || stored.with(Vec::len) < 2>
                "Remove this point"
            </button>
        </div>
    }
}

/// Returns the attenuation at the centre of the polar drawing.
fn deepest(pattern: &[f64]) -> f64
{
    let largest = pattern.iter().copied().fold(DEEPEST, f64::max);
    (largest / 5.0).ceil() * 5.0
}

/// Returns the azimuth of an entry of a pattern, in degrees.
fn azimuth(index: usize) -> f64
{
    u8::try_from(index).map_or(0.0, |index| f64::from(index) * STEP)
}

/// Places an attenuation on the polar drawing.
fn polar_place(index: usize, attenuation: f64, deepest: f64) -> Pair
{
    let (sine, cosine) = azimuth(index).to_radians().sin_cos();
    let radius = RADIUS * (1.0 - attenuation.min(deepest) / deepest);
    [radius * sine, -radius * cosine]
}

/// Returns the direction nearest to a place of the polar drawing.
fn direction([x, y]: Pair) -> usize
{
    let angle = x.atan2(-y).to_degrees();
    let gap = |index: usize|
    {
        let gap = (angle - azimuth(index)).rem_euclid(360.0);
        gap.min(360.0 - gap)
    };
    (0..AZIMUTHS).min_by(|one, other| gap(*one).total_cmp(&gap(*other))).unwrap_or(0)
}

/// Draws a pattern. The outer circle is the full power.
fn polar(pattern: &[f64], chosen: usize, deepest: f64) -> String
{
    let mut out = String::with_capacity(4096);
    for value in ticks(0.0, deepest - 1.0, deepest / 3.0)
    {
        let radius = RADIUS * (1.0 - value / deepest);
        let sign = if value > 0.0 { "-" } else { "" };
        draw!(out, "<circle class=\"ring\" r=\"{radius:.1}\"/><text x=\"2\" y=\"{:.1}\">\
            {sign}{} dB</text>", 10.0 - radius, figures::number(value, 1));
    }
    for (text, x, y) in [("N", 0, -104), ("E", 107, 4), ("S", 0, 112), ("W", -107, 4)]
    {
        draw!(out, "<text x=\"{x}\" y=\"{y}\" text-anchor=\"middle\" font-weight=\"700\">\
            {text}</text>");
    }
    let places: Vec<_> = pattern
        .iter()
        .enumerate()
        .map(|(index, value)| polar_place(index, *value, deepest))
        .collect();
    let shape: Vec<_> = places.iter().map(|[x, y]| format!("{x:.1},{y:.1}")).collect();
    draw!(out, "<polygon class=\"shape\" points=\"{}\"/>", shape.join(" "));
    for (index, [x, y]) in places.into_iter().enumerate()
    {
        let (class, radius) = if index == chosen { ("pt on", 5.0) } else { ("pt", 2.6) };
        draw!(out, "<circle class=\"{class}\" cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{radius}\"/>");
    }
    out
}

/// Builds the editor of the horizontal pattern.
pub(crate) fn pattern(w: Workspace, about: &'static str) -> impl IntoView
{
    let draft = RwSignal::new(None::<Vec<f64>>);
    let grip = Grip::new();
    // The direction of the POCSAG site for the sites of Metz is near 100 degrees.
    let index = RwSignal::new(10_usize);
    let stored = Memo::new(move |_| w.read(|study| study.dab.pattern_db.clone()));
    let list = move || draft.get().unwrap_or_else(|| stored.get());
    let depth = Memo::new(move |_| deepest(&stored.get()));
    let square = (2.0 * HALF, 2.0 * HALF);
    let place = move |event: &PointerEvent|
    {
        let [x, y] = pointer(event, square);
        [x - HALF, y - HALF]
    };
    let commit = move |pattern: Vec<f64>| w.edit(|study| study.dab.pattern_db = pattern);
    let cancel = move ||
    {
        if draft.with_untracked(Option::is_some)
        {
            draft.set(None);
        }
    };
    let press = move |event: PointerEvent|
    {
        if event.button() != 0
        {
            return;
        }
        capture(&event);
        grip.press(&event);
        index.set(direction(place(&event)));
        draft.set(Some(stored.get_untracked()));
    };
    let drag = move |event: PointerEvent|
    {
        if event.buttons() == 0
        {
            // The release happened out of sight.
            cancel();
        }
        let draft_now = draft.get_untracked().filter(|_| grip.is_drag(&event));
        let Some(mut pattern) = draft_now else { return };
        let ([x, y], at, deepest) = (place(&event), index.get_untracked(), depth.get_untracked());
        let (sine, cosine) = azimuth(at).to_radians().sin_cos();
        let radius = x * sine - y * cosine;
        if let Some(value) = pattern.get_mut(at)
        {
            *value = round((deepest * (1.0 - radius / RADIUS)).clamp(0.0, deepest), 1);
        }
        draft.set(Some(pattern));
    };
    let release = move |_|
    {
        if let Some(pattern) = draft.get_untracked()
        {
            draft.set(None);
            commit(pattern);
        }
    };
    let key = move |event: KeyboardEvent|
    {
        if let Some(step) = arrow(&event)
        {
            index.update(|index|
            {
                *index = (*index + AZIMUTHS).saturating_add_signed(step) % AZIMUTHS;
            });
        }
    };
    let value = Memo::new(move |_|
    {
        list().get(index.get()).map(f64::to_string).unwrap_or_default()
    });
    let change = move |event|
    {
        let mut pattern = stored.get_untracked();
        let typed = number(&event_target_value(&event)).filter(|value| *value >= 0.0);
        if let (Some(typed), Some(value)) = (typed, pattern.get_mut(index.get_untracked()))
        {
            *value = typed;
            commit(pattern);
        }
        event_target::<web_sys::HtmlInputElement>(&event).set_value(&value.get_untracked());
    };
    let drawing = move || polar(&list(), index.get(), depth.get());
    view!
    {
        <svg class="polar" viewBox=format!("-{HALF} -{HALF} {} {}", square.0, square.1)
            tabindex="0" role="group"
            aria-label="Antenna pattern. The left and right arrow keys choose a direction."
            on:pointerdown=press on:pointermove=drag on:pointerup=release
            on:pointercancel=move |_| cancel() on:keydown=key inner_html=drawing></svg>
        <div class="r">
            <span>
                <label for="dab.pattern_db">
                    {move || format!("Direction {} deg", azimuth(index.get()))}
                </label>
                {crate::fields::help("Antenna pattern", about)}
            </span>
            <input type="text" inputmode="decimal" id="dab.pattern_db" name="dab.pattern_db"
                autocomplete="off" prop:value=value on:change=change/>
            <span class="unit">"dB"</span>
        </div>
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    const CHART: Chart = Chart
    {
        name: "", title: "", axis: "", labels: ("", ""), unit: "", x: (0.5, 3.0), y: (0.0, 140.0),
        is_downward: true, digits: 2, class: "", channel: |_| None,
        get: |study| &study.mask.relative, set: |_, _| (),
    };

    #[test]
    fn a_place_reads_back()
    {
        let points = [[0.77, 26.0], [4.0, 160.0]];
        for is_downward in [true, false]
        {
            let frame = Frame::new(&Chart { is_downward, ..CHART }, &points);
            assert_eq!((frame.x, frame.y), ((0.5, 4.0), (0.0, 160.0)));
            for point in points
            {
                let read = frame.read(frame.place(point));
                assert!((read[0] - point[0]).abs() < 1e-9 && (read[1] - point[1]).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn a_point_stays_between_its_neighbours()
    {
        let points = [[0.77, 26.0], [0.97, 71.0], [1.75, 106.0]];
        let offset = |index: usize, x: f64| replaced(&points, index, 0, x, 2)[index][0];
        assert_eq!([offset(1, 5.0), offset(1, 0.1), offset(1, 1.2345)], [1.74, 0.78, 1.2345]);
        assert_eq!([offset(2, 9.0), offset(0, -1.0)], [9.0, 0.0]);
        assert_eq!(replaced(&points, 7, 0, 1.0, 2), points);
    }

    #[test]
    fn a_new_value_keeps_the_offset()
    {
        let points = [[12.5, 60.0], [13.0, 65.0], [13.2, 70.0]];
        assert_eq!(replaced(&points, 0, 1, 62.0, 0)[0], [12.5, 62.0]);
        assert_eq!(replaced(&points, 1, 0, 13.1, 0)[1], [13.1, 65.0]);
        // No step fits between the neighbours.
        assert_eq!(replaced(&points, 1, 0, 20.0, 0), points);
    }

    #[test]
    fn a_new_point_needs_room()
    {
        let points = [[0.77, 26.0], [0.97, 71.0]];
        let expected = vec![points[0], [0.87, 48.5], points[1]];
        for index in [0, 1, 9]
        {
            assert_eq!(with_middle(&points, index, 2), Some((expected.clone(), 1)));
        }
        assert_eq!(with_middle(&[[0.77, 26.0], [0.78, 71.0]], 0, 2), None);
        assert_eq!(with_middle(&points[..1], 0, 2), None);
        let full: Vec<_> = (0..32_i32).map(|index| [f64::from(index), 0.0]).collect();
        assert_eq!(with_middle(&full, 0, 2), None);
    }

    #[test]
    fn steps_are_round()
    {
        for (span, expected) in [(2.5, 0.5), (140.0, 50.0), (120.0, 20.0), (8000.0, 2000.0)]
        {
            assert!((step(span) - expected).abs() < 1e-9 * expected, "{span}: {}", step(span));
        }
        let values: Vec<_> = ticks(-1.0, 2.0, 1.0).collect();
        assert_eq!(values, [-1.0, 0.0, 1.0, 2.0]);
        assert!(ticks(0.0, f64::INFINITY, 1.0).count() <= 64);
    }

    #[test]
    fn a_direction_reads_back()
    {
        for index in 0..AZIMUTHS
        {
            assert_eq!(direction(polar_place(index, 3.0, 15.0)), index);
        }
        assert!((deepest(&[0.0, 8.7]) - 15.0).abs() < 1e-9);
        assert!((deepest(&[0.0, 21.0]) - 25.0).abs() < 1e-9);
    }
}
