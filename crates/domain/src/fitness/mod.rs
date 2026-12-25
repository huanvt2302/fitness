pub mod readiness;
pub mod recorder;
pub mod route;

/// Mean Earth radius used by the haversine formula.
const EARTH_RADIUS_M: f64 = 6_371_008.8;

#[must_use]
pub fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let half_lat = (p2 - p1) / 2.0;
    let half_lon = (lon2 - lon1).to_radians() / 2.0;
    let a = half_lat.sin().powi(2) + p1.cos() * p2.cos() * half_lon.sin().powi(2);
    2.0 * EARTH_RADIUS_M * a.sqrt().min(1.0).asin()
}

/// Seconds per kilometre, or `None` while the distance is too short to be meaningful.
#[must_use]
pub fn average_pace_s_per_km(active_ms: u64, distance_m: f64) -> Option<u32> {
    const MIN_DISTANCE_M: f64 = 50.0;
    if active_ms == 0 || !distance_m.is_finite() || distance_m < MIN_DISTANCE_M {
        return None;
    }
    let pace = active_ms as f64 / distance_m;
    (pace < f64::from(u32::MAX)).then(|| pace.round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_degree_of_latitude() {
        assert!((haversine_m(0.0, 0.0, 1.0, 0.0) - 111_195.0).abs() < 1.0);
        assert_eq!(haversine_m(10.0, 20.0, 10.0, 20.0), 0.0);
    }

    #[test]
    fn pace_needs_distance() {
        assert_eq!(average_pace_s_per_km(300_000, 1000.0), Some(300));
        assert_eq!(average_pace_s_per_km(300_000, 0.0), None);
        assert_eq!(average_pace_s_per_km(0, 1000.0), None);
    }
}
