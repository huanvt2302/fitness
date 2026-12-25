//! The shape of a run as a drawing. Whoever gets it learns no position on the earth.

use super::haversine_m;

/// Everything nearer than this to the start or the end is hidden.
const HIDDEN_ENDS_M: f64 = 200.0;
const EARTH_RADIUS_M: f64 = super::EARTH_RADIUS_M;
/// The drawing is a square of 1000 units with an empty edge.
const SIZE: f64 = 1000.0;
const INNER: f64 = 960.0;
/// A smaller shape is not enlarged, so that noise on the spot does not look like a route.
const MIN_EXTENT_M: f64 = 100.0;
const MAX_POINTS: usize = 3_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoutePoint {
    pub segment: u32,
    pub latitude: f64,
    pub longitude: f64,
}

type Point = [f64; 2];

#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub lines: Vec<Vec<[f32; 2]>>,
    /// Only for the whole route.
    pub ends: Option<[[f32; 2]; 2]>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Drawing {
    Shape(Shape),
    /// Nothing is left without the hidden ends.
    EndsOnly,
    TooShort,
}

#[must_use]
pub fn draw(points: &[RoutePoint], whole: bool) -> Drawing {
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return Drawing::TooShort };
    let near = |a: &RoutePoint, b: &RoutePoint| {
        haversine_m(a.latitude, a.longitude, b.latitude, b.longitude) < HIDDEN_ENDS_M
    };
    let all = lines(points, |_| true);
    let shown = if whole { all.clone() } else { lines(points, |p| !near(p, first) && !near(p, last)) };
    let (Some(from), Some(to)) = (shown.first().and_then(|l| l.first()), shown.last().and_then(|l| l.last()))
    else {
        return if all.is_empty() { Drawing::TooShort } else { Drawing::EndsOnly };
    };
    let fit = Fit::new(&shown);
    let ends = whole.then(|| [fit.unit(*from), fit.unit(*to)]);
    let drawn: Vec<Vec<Point>> =
        shown.iter().map(|line| line.iter().map(|point| fit.place(*point)).collect()).collect();
    let mut distance = 2.0;
    let mut thinned = thin(&drawn, distance);
    for _ in 0..10 {
        if thinned.iter().map(Vec::len).sum::<usize>() <= MAX_POINTS {
            break;
        }
        distance *= 2.0;
        thinned = thin(&drawn, distance);
    }
    let lines = thinned.into_iter().map(|line| line.into_iter().map(small).collect()).collect();
    Drawing::Shape(Shape { lines, ends })
}

/// Metres from the first point, one line for each part without a gap or a hidden point.
fn lines(points: &[RoutePoint], keep: impl Fn(&RoutePoint) -> bool) -> Vec<Vec<Point>> {
    let mut lines: Vec<Vec<Point>> = Vec::new();
    let mut before = None;
    for point in points {
        if !keep(point) {
            before = None;
            continue;
        }
        let place = metres(&points[0], point);
        match lines.last_mut().filter(|_| before == Some(point.segment)) {
            Some(line) => line.push(place),
            None => lines.push(vec![place]),
        }
        before = Some(point.segment);
    }
    lines.retain(|line| line.len() > 1);
    lines
}

fn metres(from: &RoutePoint, to: &RoutePoint) -> Point {
    // The short way round, also across the date line.
    let east = (to.longitude - from.longitude + 540.0).rem_euclid(360.0) - 180.0;
    [
        EARTH_RADIUS_M * from.latitude.to_radians().cos() * east.to_radians(),
        -EARTH_RADIUS_M * (to.latitude - from.latitude).to_radians(),
    ]
}

struct Fit {
    centre: Point,
    scale: f64,
}

impl Fit {
    fn new(lines: &[Vec<Point>]) -> Self {
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for point in lines.iter().flatten() {
            for axis in 0..2 {
                low[axis] = low[axis].min(point[axis]);
                high[axis] = high[axis].max(point[axis]);
            }
        }
        let extent = (high[0] - low[0]).max(high[1] - low[1]).max(MIN_EXTENT_M);
        Self {
            centre: [f64::midpoint(low[0], high[0]), f64::midpoint(low[1], high[1])],
            scale: INNER / extent,
        }
    }

    fn place(&self, point: Point) -> Point {
        [0, 1].map(|axis| (point[axis] - self.centre[axis]) * self.scale + SIZE / 2.0)
    }

    fn unit(&self, point: Point) -> [f32; 2] {
        small(self.place(point))
    }
}

fn small(point: Point) -> [f32; 2] {
    // One decimal is finer than any screen, and keeps the answer short.
    point.map(|value| ((value * 10.0).round() / 10.0) as f32)
}

/// Leaves out points nearer than `distance` to the one before, but never an end of a line.
fn thin(lines: &[Vec<Point>], distance: f64) -> Vec<Vec<Point>> {
    let thin_line = |line: &Vec<Point>| {
        let mut kept: Vec<Point> = Vec::new();
        for (index, point) in line.iter().enumerate() {
            let far =
                kept.last().is_none_or(|last| (point[0] - last[0]).hypot(point[1] - last[1]) >= distance);
            if far || index == line.len() - 1 {
                kept.push(*point);
            }
        }
        kept
    };
    lines.iter().map(thin_line).collect()
}
