#![allow(clippy::unwrap_used, clippy::expect_used)]
use fitness_domain::fitness::recorder::{
    RecorderLimits, RecorderState, Rejection, RunRecorder, Sample, SampleOutcome,
};
use proptest::prelude::*;

const WALL: i64 = 1_800_000_000_000;
/// Degrees of latitude in one metre, close enough for these tests.
const METRE: f64 = 1.0 / 111_195.0;

/// Invented coordinates in the ocean near 0,0.
fn at(second: u64, metres: f64) -> Sample {
    Sample {
        mono_ms: 1_000_000 + second * 1000,
        wall_ms: WALL + second as i64 * 1000,
        latitude: metres * METRE,
        longitude: 0.0,
        accuracy_m: Some(5.0),
        altitude_m: None,
    }
}
fn mono(second: u64) -> u64 {
    1_000_000 + second * 1000
}
fn wall(second: u64) -> i64 {
    WALL + second as i64 * 1000
}
fn started() -> RunRecorder {
    RunRecorder::start(mono(0), WALL, RecorderLimits::default())
}
fn near(value: Option<f64>, expected: f64) {
    let value = value.expect("distance");
    assert!((value - expected).abs() < 0.5, "{value} is not about {expected}");
}

#[test]
fn steady_run_adds_distance_and_pace() {
    let mut run = started();
    for s in 0..=400 {
        run.add(at(s, s as f64 * 3.0));
    }
    near(run.distance_m(), 1200.0);
    assert_eq!(run.active_ms(mono(400)), 400_000);
    assert_eq!(run.pace_s_per_km(mono(400)), Some(333));
}

#[test]
fn distance_is_unknown_before_a_signal() {
    let run = started();
    assert_eq!(run.distance_m(), None);
    assert_eq!(run.pace_s_per_km(mono(60)), None);
}

#[test]
fn paused_time_and_movement_do_not_count() {
    let mut run = started();
    for s in 0..=100 {
        run.add(at(s, s as f64 * 3.0));
    }
    run.pause(mono(100), wall(100)).unwrap();
    assert_eq!(run.add(at(150, 900.0)), SampleOutcome::Ignored);
    assert_eq!(run.active_ms(mono(400)), 100_000);
    run.resume(mono(400), wall(400)).unwrap();
    // Measured during the pause but delivered after it.
    assert_eq!(run.add(at(399, 1000.0)), SampleOutcome::Rejected(Rejection::OutOfOrder));
    for s in 401..=500 {
        run.add(at(s, 1000.0 + (s - 401) as f64 * 3.0));
    }
    run.finish(mono(500), wall(500)).unwrap();
    near(run.distance_m(), 300.0 + 297.0);
    assert_eq!(run.active_ms(mono(9999)), 200_000);
    assert_eq!(run.segment(), 1);
}

#[test]
fn signal_loss_adds_time_but_no_distance() {
    let mut run = started();
    for s in 0..=10 {
        run.add(at(s, s as f64 * 3.0));
    }
    assert_eq!(run.add(at(60, 180.0)), SampleOutcome::Accepted { segment: 1 });
    near(run.distance_m(), 30.0);
    assert_eq!(run.active_ms(mono(60)), 60_000);
}

#[test]
fn bad_samples_are_refused() {
    let mut run = started();
    run.add(at(0, 0.0));
    let mut poor = at(1, 3.0);
    poor.accuracy_m = Some(80.0);
    assert_eq!(run.add(poor), SampleOutcome::Rejected(Rejection::Inaccurate));
    poor.accuracy_m = None;
    assert_eq!(run.add(poor), SampleOutcome::Rejected(Rejection::Inaccurate));
    poor = at(2, 3.0);
    poor.latitude = f64::NAN;
    assert_eq!(run.add(poor), SampleOutcome::Rejected(Rejection::Inaccurate));
    assert_eq!(run.add(at(3, 500.0)), SampleOutcome::Rejected(Rejection::Implausible));
    assert_eq!(run.add(at(0, 0.0)), SampleOutcome::Rejected(Rejection::OutOfOrder));
    assert_eq!(run.rejected(), 5);
    near(run.distance_m(), 0.0);
}

#[test]
fn a_wrong_first_point_does_not_block_the_run() {
    let mut run = started();
    run.add(at(0, 5000.0));
    for s in 1..=60 {
        run.add(at(s, s as f64 * 3.0));
    }
    assert!(run.distance_m().unwrap() > 60.0);
    assert!(run.distance_m().unwrap() < 180.0);
}

#[test]
fn standing_still_adds_nothing() {
    let mut run = started();
    for s in 0..=300 {
        run.add(at(s, if s % 2 == 0 { 0.0 } else { 2.0 }));
    }
    near(run.distance_m(), 0.0);
    assert!(run.has_recent_signal(mono(300)));
}

#[test]
fn slow_walk_is_still_counted() {
    let mut run = started();
    for s in 0..=300 {
        run.add(at(s, s as f64));
    }
    near(run.distance_m(), 300.0);
}

#[test]
fn clock_change_does_not_affect_duration() {
    let mut run = started();
    for s in 0..=100 {
        let mut sample = at(s, s as f64 * 3.0);
        if s > 50 {
            sample.wall_ms -= 7_200_000;
        }
        run.add(sample);
    }
    assert_eq!(run.active_ms(mono(100)), 100_000);
}

#[test]
fn recovery_marks_the_gap_after_a_reboot() {
    let mut run = started();
    for s in 0..=100 {
        run.add(at(s, s as f64 * 3.0));
    }
    let saved = serde_json::to_string(&run).unwrap();
    let mut run: RunRecorder = serde_json::from_str(&saved).unwrap();
    run.interrupt().unwrap();
    assert_eq!(run.active_ms(mono(5000)), 100_000);
    // The monotonic clock restarted with the phone.
    run.resume(500, wall(700)).unwrap();
    assert_eq!(run.gap_ms(), 600_000);
    let mut next = at(0, 2000.0);
    next.mono_ms = 1500;
    assert_eq!(run.add(next), SampleOutcome::Accepted { segment: 1 });
    near(run.distance_m(), 300.0);
    assert_eq!(run.active_ms(1500), 101_000);
}

#[test]
fn interrupted_run_can_be_saved_as_it_was() {
    let mut run = started();
    run.heartbeat(mono(30), wall(30));
    run.interrupt().unwrap();
    run.finish(mono(9000), wall(9000)).unwrap();
    assert_eq!(run.active_ms(mono(9000)), 30_000);
    assert_eq!(run.last_wall_ms(), wall(30));
}

#[test]
fn every_invalid_transition_is_refused() {
    let mut run = started();
    assert!(run.resume(mono(1), wall(1)).is_err());
    run.pause(mono(1), wall(1)).unwrap();
    assert!(run.pause(mono(2), wall(2)).is_err());
    run.finish(mono(3), wall(3)).unwrap();
    assert_eq!(run.state(), RecorderState::Completed);
    assert!(run.pause(mono(4), wall(4)).is_err());
    assert!(run.resume(mono(4), wall(4)).is_err());
    assert!(run.finish(mono(4), wall(4)).is_err());
    assert!(run.interrupt().is_err());
    assert!(run.discard().is_err());
}

proptest! {
    #[test]
    fn distance_never_exceeds_the_speed_limit(
        steps in prop::collection::vec((1u64..40, -500.0f64..500.0, 0.0f32..60.0), 1..200)
    ) {
        let mut run = started();
        let (mut second, mut before) = (0, 0.0);
        for (wait, metres, accuracy) in steps {
            second += wait;
            let mut sample = at(second, metres);
            sample.accuracy_m = Some(accuracy);
            run.add(sample);
            let now = run.distance_m().unwrap_or(0.0);
            prop_assert!(now >= before);
            before = now;
        }
        prop_assert!(before <= 12.5 * second as f64 + 0.001);
        prop_assert_eq!(run.active_ms(mono(second)), second * 1000);
    }
}
