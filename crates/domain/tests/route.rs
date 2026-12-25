#![allow(clippy::unwrap_used)]
use fitness_domain::fitness::route::{Drawing, RoutePoint, Shape, draw};

/// Degrees of latitude in one metre.
const METRE: f64 = 1.0 / 111_195.0;

/// Metres north and east of an invented place in the ocean.
fn at(segment: u32, north: f64, east: f64) -> RoutePoint {
    RoutePoint { segment, latitude: north * METRE, longitude: east * METRE }
}
fn line(segment: u32, from: f64, to: f64) -> Vec<RoutePoint> {
    let steps = ((to - from).abs() / 5.0) as u32;
    (0..=steps).map(|n| at(segment, from + (to - from) * f64::from(n) / f64::from(steps), 0.0)).collect()
}
fn shape(points: &[RoutePoint], whole: bool) -> Shape {
    match draw(points, whole) {
        Drawing::Shape(shape) => shape,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_route_fills_the_square_with_north_up() {
    let drawn = shape(&line(0, 0.0, 1000.0), true);
    let [start, end] = drawn.ends.unwrap();
    assert_eq!((start, end), ([500.0, 980.0], [500.0, 20.0]));
    assert_eq!(drawn.lines.len(), 1);
}

#[test]
fn both_ends_are_hidden_at_first() {
    let points = line(0, 0.0, 1000.0);
    let drawn = shape(&points, false);
    assert_eq!(drawn.ends, None);
    // 600 m are left, and they fill the square. Nothing tells how much is missing.
    assert_eq!(drawn.lines[0].first(), Some(&[500.0, 980.0]));
    assert_eq!(drawn.lines[0].last(), Some(&[500.0, 20.0]));
}

#[test]
fn passing_home_again_is_hidden_too() {
    // Out, back past the start and away on the other side.
    let mut points = line(0, 0.0, 800.0);
    points.extend(line(0, 795.0, -900.0));
    let drawn = shape(&points, false);
    assert_eq!(drawn.lines.len(), 2);
}

#[test]
fn gaps_are_never_connected() {
    let mut points = line(0, 0.0, 500.0);
    points.extend(line(1, 700.0, 1200.0));
    points.push(at(2, 1300.0, 0.0));
    let drawn = shape(&points, true);
    // A single point is no line, and never an end of the drawing.
    assert_eq!(drawn.lines.len(), 2);
    assert_eq!(drawn.ends.unwrap()[1], *drawn.lines[1].last().unwrap());
}

#[test]
fn short_routes_say_why_there_is_no_drawing() {
    assert_eq!(draw(&[], true), Drawing::TooShort);
    assert_eq!(draw(&[at(0, 0.0, 0.0)], false), Drawing::TooShort);
    assert_eq!(draw(&line(0, 0.0, 150.0), false), Drawing::EndsOnly);
    assert!(matches!(draw(&line(0, 0.0, 150.0), true), Drawing::Shape(_)));
}

#[test]
fn noise_on_the_spot_stays_small() {
    let drawn = shape(&line(0, 0.0, 10.0), true);
    assert!(drawn.lines.iter().flatten().all(|[_, y]| (450.0..=550.0).contains(y)));
}

#[test]
fn a_long_route_is_thinned_but_keeps_its_ends() {
    let points: Vec<_> = (0..40_000)
        .map(|n| f64::from(n) / 50.0)
        .map(|angle| at(0, angle.sin() * angle * 10.0, angle.cos() * angle * 10.0))
        .collect();
    let drawn = shape(&points, true);
    let line = &drawn.lines[0];
    assert!(line.len() <= 3000, "{}", line.len());
    assert_eq!([line[0], *line.last().unwrap()], drawn.ends.unwrap());
}

#[test]
fn a_route_across_the_date_line_is_one_piece() {
    let points: Vec<_> = (0..100)
        .map(|n| RoutePoint {
            segment: 0,
            latitude: 0.0,
            longitude: (179.99 + f64::from(n) * 0.0002 + 180.0) % 360.0 - 180.0,
        })
        .collect();
    let drawn = shape(&points, true);
    assert!(drawn.lines[0].windows(2).all(|pair| pair[1][0] > pair[0][0] && pair[1][0] - pair[0][0] < 20.0));
}
