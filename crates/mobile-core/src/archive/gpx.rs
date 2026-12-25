//! Routes as GPX 1.1, one point on each line. Only the exact form written here is read, so no XML library is
//! needed for a file that cannot be trusted.

use std::io::{BufRead, Write};

use jiff::Timestamp;

const HEAD: [&str; 3] = [
    r#"<?xml version="1.0" encoding="UTF-8"?>"#,
    r#"<gpx version="1.1" creator="FitnessCircle" xmlns="http://www.topografix.com/GPX/1/1">"#,
    "<trk>",
];
const TAIL: [&str; 2] = ["</trk>", "</gpx>"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Counts the parts of the route. Between two of them is a gap.
    pub segment: i64,
    pub recorded_at_ms: i64,
    pub latitude: f64,
    pub longitude: f64,
    pub altitude_m: Option<f64>,
}

pub struct Writer<W: Write> {
    out: W,
    segment: Option<i64>,
}

impl<W: Write> Writer<W> {
    pub fn new(mut out: W) -> std::io::Result<Self> {
        for line in HEAD {
            writeln!(out, "{line}")?;
        }
        Ok(Self { out, segment: None })
    }

    pub fn add(&mut self, point: &Point) -> std::io::Result<()> {
        if self.segment != Some(point.segment) {
            if self.segment.is_some() {
                writeln!(self.out, "</trkseg>")?;
            }
            writeln!(self.out, "<trkseg>")?;
            self.segment = Some(point.segment);
        }
        write!(self.out, r#"<trkpt lat="{}" lon="{}">"#, point.latitude, point.longitude)?;
        if let Some(altitude) = point.altitude_m.filter(|altitude| altitude.is_finite()) {
            write!(self.out, "<ele>{altitude}</ele>")?;
        }
        let time = Timestamp::from_millisecond(point.recorded_at_ms).map_err(std::io::Error::other)?;
        writeln!(self.out, "<time>{}</time></trkpt>", time.strftime("%Y-%m-%dT%H:%M:%S%.3fZ"))
    }

    pub fn finish(mut self) -> std::io::Result<W> {
        if self.segment.is_some() {
            writeln!(self.out, "</trkseg>")?;
        }
        for line in TAIL {
            writeln!(self.out, "{line}")?;
        }
        self.out.flush()?;
        Ok(self.out)
    }
}

/// Gives each point to `each`. `None` for anything that [`Writer`] does not write, or when `each` refuses.
pub fn read(input: impl BufRead, mut each: impl FnMut(Point) -> bool) -> Option<()> {
    let mut lines = input.lines().map(Result::ok);
    for expected in HEAD {
        (lines.next()?? == expected).then_some(())?;
    }
    let (mut segment, mut is_open, mut is_empty) = (-1, false, false);
    loop {
        let line = lines.next()??;
        match line.as_str() {
            "<trkseg>" if !is_open => (segment, is_open, is_empty) = (segment + 1, true, true),
            "</trkseg>" if is_open && !is_empty => is_open = false,
            "</trk>" if !is_open => break,
            line if is_open => {
                each(point(line, segment)?).then_some(())?;
                is_empty = false;
            }
            _ => return None,
        }
    }
    (lines.next()?? == TAIL[1] && lines.next().is_none()).then_some(())
}

fn point(line: &str, segment: i64) -> Option<Point> {
    let (latitude, rest) = line.strip_prefix(r#"<trkpt lat=""#)?.split_once(r#"" lon=""#)?;
    let (longitude, rest) = rest.split_once(r#"">"#)?;
    let (altitude, rest) = match rest.strip_prefix("<ele>") {
        Some(rest) => {
            let (altitude, rest) = rest.split_once("</ele>")?;
            (Some(number(altitude)?), rest)
        }
        None => (None, rest),
    };
    let time = rest.strip_prefix("<time>")?.strip_suffix("</time></trkpt>")?;
    let time: Timestamp = time.ends_with('Z').then(|| time.parse().ok())??;
    let (latitude, longitude) = (number(latitude)?, number(longitude)?);
    let is_on_earth = (-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude);
    is_on_earth.then_some(Point {
        segment,
        recorded_at_ms: time.as_millisecond(),
        latitude,
        longitude,
        altitude_m: altitude,
    })
}

fn number(text: &str) -> Option<f64> {
    text.parse().ok().filter(|number: &f64| number.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &str) -> Option<Vec<Point>> {
        let mut points = Vec::new();
        read(text.as_bytes(), |point| {
            points.push(point);
            true
        })?;
        Some(points)
    }

    fn written(points: &[Point]) -> String {
        let mut writer = Writer::new(Vec::new()).unwrap();
        points.iter().for_each(|point| writer.add(point).unwrap());
        String::from_utf8(writer.finish().unwrap()).unwrap()
    }

    #[test]
    fn a_route_reads_back_exactly() {
        let at = |segment, ms, latitude, altitude_m| Point {
            segment,
            recorded_at_ms: ms,
            latitude,
            longitude: -160.123_456_789_012_34,
            altitude_m,
        };
        let points = [
            at(0, 1_800_000_000_250, 0.1 + 0.2, Some(5.2)),
            at(0, 1_800_000_001_000, -90.0, None),
            at(1, -62_135_596_800_000, 1e-7, Some(-0.0)),
        ];
        let text = written(&points);
        assert!(text.contains("<time>2027-01-15T08:00:00.250Z</time>"), "{text}");
        assert!(text.contains("<time>0001-01-01T00:00:00.000Z</time>"), "{text}");
        assert_eq!(all(&text).unwrap(), points);
        assert_eq!(all(&written(&[])).unwrap(), []);
    }

    #[test]
    fn another_form_is_refused() {
        let point = Point { segment: 0, recorded_at_ms: 0, latitude: 1.5, longitude: 2.5, altitude_m: None };
        let good = written(&[point]);
        for (from, to) in [
            ("1.5", "95"),
            ("2.5", "-181"),
            ("1.5", "NaN"),
            ("1.5", "inf"),
            ("<trk>", "<trk><name>x</name>"),
            ("</trkseg>\n", ""),
            ("</gpx>\n", ""),
            ("</gpx>", "</gpx>\n<x/>"),
            ("<time>", "<ele>x</ele><time>"),
            ("00.000Z", "00.000+00:00"),
            ("1.1", "1.0"),
        ] {
            assert!(good.contains(from), "{from}");
            assert!(all(&good.replacen(from, to, 1)).is_none(), "{from} {to}");
        }
    }
}
