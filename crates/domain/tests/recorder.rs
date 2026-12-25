#![allow(clippy::unwrap_used, clippy::expect_used)]
use fitness_domain::fitness::recorder::{
    RecorderLimits, RecorderState, Rejection, RunRecorder, Sample, SampleOutcome, Split,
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

fn run_to(run: &mut RunRecorder, seconds: std::ops::RangeInclusive<u64>, from_m: f64) {
    let first = *seconds.start();
    for s in seconds {
        run.add(at(s, from_m + (s - first) as f64 * 3.0));
    }
}
fn finished(mut run: RunRecorder, second: u64) -> (RunRecorder, Vec<Split>) {
    run.finish(mono(second), wall(second)).unwrap();
    let splits = run.take_splits();
    (run, splits)
}

#[test]
fn kilometres_are_measured_while_running() {
    let mut run = started();
    run_to(&mut run, 0..=400, 0.0);
    let first = run.take_splits();
    assert_eq!(first.len(), 1);
    // 1000 m at 3 m/s, inside the step from 999 to 1002 m.
    assert!(first[0].active_ms.abs_diff(333_333) <= 5, "{first:?}");
    assert_eq!((first[0].position, first[0].distance_m, first[0].pace_s_per_km), (1, 1000.0, Some(333)));
    assert_eq!(run.last_split(), Some(first[0]));
    let (run, rest) = finished(run, 400);
    assert_eq!((rest.len(), rest[0].position, rest[0].has_gap), (1, 2, false));
    near(Some(rest[0].distance_m), 200.0);
    assert_eq!(first[0].active_ms + rest[0].active_ms, run.active_ms(0));
}

#[test]
fn a_run_without_distance_has_no_kilometres() {
    let mut run = started();
    run.add(at(1, 0.0));
    assert_eq!(finished(run, 20).1, []);
}

#[test]
fn time_without_a_signal_does_not_slow_the_pace() {
    let mut run = started();
    run_to(&mut run, 0..=100, 0.0);
    // The gap is still open, and left out of the average already.
    run.heartbeat(mono(140), wall(140));
    assert_eq!(run.pace_s_per_km(mono(140)), Some(333));
    assert_eq!(run.no_signal_ms(), 0);
    run.heartbeat(mono(190), wall(190));
    run_to(&mut run, 200..=300, 5000.0);
    let (run, splits) = finished(run, 300);
    assert_eq!((run.no_signal_ms(), run.gap_ms(), run.active_ms(0)), (100_000, 0, 300_000));
    assert_eq!(run.pace_s_per_km(0), Some(333));
    assert_eq!((splits[0].active_ms, splits[0].pace_s_per_km, splits[0].has_gap), (300_000, Some(333), true));
}

#[test]
fn waiting_for_the_first_position_is_a_gap_of_the_signal() {
    let mut run = started();
    run.heartbeat(mono(40), wall(40));
    run_to(&mut run, 45..=100, 0.0);
    assert_eq!((run.no_signal_ms(), run.segment()), (45_000, 0));
    // Also at the end, but a short one is nothing.
    run.pause(mono(120), wall(120)).unwrap();
    assert_eq!(run.no_signal_ms(), 45_000);
    run.resume(mono(200), wall(200)).unwrap();
    let run = finished(run, 240).0;
    assert_eq!((run.no_signal_ms(), run.active_ms(0)), (85_000, 160_000));
}

#[test]
fn a_silence_is_lost_time_and_does_not_count() {
    let mut run = started();
    run_to(&mut run, 0..=100, 0.0);
    assert!(!run.is_silent(mono(160)));
    assert!(run.is_silent(mono(161)));
    // The display stops too.
    assert_eq!(run.active_ms(mono(500)), 100_000);
    assert_eq!(run.add(at(700, 9000.0)), SampleOutcome::Accepted { segment: 1 });
    assert_eq!(run.state(), RecorderState::Recording);
    assert_eq!((run.gap_ms(), run.active_ms(mono(700))), (600_000, 100_000));
    near(run.distance_m(), 300.0);
    run_to(&mut run, 701..=750, 9003.0);
    let (run, splits) = finished(run, 750);
    assert_eq!((run.active_ms(0), run.no_signal_ms()), (150_000, 0));
    assert!(splits[0].has_gap);
}

#[test]
fn a_silence_ends_with_any_sign_of_life() {
    for end in ["heartbeat", "pause", "finish"] {
        let mut run = started();
        run_to(&mut run, 0..=10, 0.0);
        match end {
            "heartbeat" => run.heartbeat(mono(200), wall(200)),
            "pause" => run.pause(mono(200), wall(200)).unwrap(),
            _ => run.finish(mono(200), wall(200)).unwrap(),
        }
        assert_eq!((run.gap_ms(), run.active_ms(mono(200))), (190_000, 10_000), "{end}");
    }
}

#[test]
fn finishing_a_paused_run_ends_it_at_the_pause() {
    let mut run = started();
    run_to(&mut run, 0..=100, 0.0);
    run.pause(mono(100), wall(100)).unwrap();
    let (run, splits) = finished(run, 90_000);
    assert_eq!((run.active_ms(0), run.gap_ms(), run.last_wall_ms()), (100_000, 0, wall(100)));
    assert!(!splits[0].has_gap);
}

#[test]
fn a_wrong_position_after_standing_does_not_count() {
    let mut run = started();
    run.add(at(0, 0.0));
    for s in 1..=60 {
        assert_eq!(run.add(at(s, 1.0)), SampleOutcome::Stationary);
    }
    // 61 seconds after the last saved point 700 m would be possible, but not one second after the last signal.
    assert_eq!(run.add(at(61, 700.0)), SampleOutcome::Rejected(Rejection::Implausible));
    assert_eq!(run.add(at(62, 1.0)), SampleOutcome::Stationary);
    near(run.distance_m(), 0.0);
}

#[test]
fn a_wrong_first_point_costs_seconds() {
    let mut run = started();
    run.add(at(0, 5000.0));
    for s in 1..5 {
        assert_eq!(run.add(at(s, s as f64 * 3.0)), SampleOutcome::Rejected(Rejection::Implausible));
    }
    assert_eq!(run.add(at(5, 15.0)), SampleOutcome::Accepted { segment: 1 });
    near(run.distance_m(), 0.0);
    run_to(&mut run, 6..=60, 18.0);
    near(run.distance_m(), 165.0);
    assert!(finished(run, 60).1[0].has_gap);
}

#[test]
fn a_poor_accuracy_needs_a_longer_step() {
    let mut run = started();
    let poor = |second, metres| Sample { accuracy_m: Some(20.0), ..at(second, metres) };
    run.add(poor(0, 0.0));
    assert_eq!(run.add(poor(2, 9.0)), SampleOutcome::Stationary);
    assert_eq!(run.add(poor(4, 11.0)), SampleOutcome::Accepted { segment: 0 });
    near(run.distance_m(), 11.0);
}

#[test]
fn the_current_pace_follows_the_last_seconds() {
    let mut run = started();
    run_to(&mut run, 0..=14, 0.0);
    assert_eq!(run.current_pace_s_per_km(mono(14)), None);
    run_to(&mut run, 15..=60, 45.0);
    assert_eq!(run.current_pace_s_per_km(mono(60)), Some(335));
    // Twice as fast for half a minute.
    for s in 61..=95 {
        run.add(at(s, 180.0 + (s - 60) as f64 * 6.0));
    }
    assert_eq!(run.current_pace_s_per_km(mono(95)), Some(165));
    assert_eq!(run.current_pace_s_per_km(mono(130)), None);
    for s in 96..=130 {
        run.add(at(s, 390.0));
    }
    assert_eq!(run.current_pace_s_per_km(mono(130)), None);
    run.pause(mono(130), wall(130)).unwrap();
    assert_eq!(run.current_pace_s_per_km(mono(130)), None);
}

#[test]
fn a_distance_stays_known_without_a_signal() {
    let mut run = started();
    run.add(at(0, 0.0));
    run.pause(mono(1), wall(1)).unwrap();
    run.resume(mono(2), wall(2)).unwrap();
    assert_eq!(run.distance_m(), Some(0.0));
}

#[test]
fn a_finished_run_keeps_no_position_in_its_state() {
    let mut run = started();
    run_to(&mut run, 0..=100, 0.0);
    assert!(serde_json::to_string(&run).unwrap().contains("latitude"));
    let saved = serde_json::to_string(&finished(run, 100).0).unwrap();
    assert!(!saved.contains("latitude") && !saved.contains("longitude"), "{saved}");
}

/// Saved by the first version of the app, before kilometres were measured.
#[test]
fn a_run_of_the_first_version_can_be_continued() {
    let old = format!(
        r#"{{"state":"RECORDING","limits":{{"max_accuracy_m":30.0,"max_speed_m_s":12.5,"max_signal_gap_ms":30000,
        "min_step_m":3.0}},"started_wall_ms":{WALL},"segment":0,"banked_active_ms":0,"running_since_mono_ms":{0},
        "last_mono_ms":{1},"last_wall_ms":{2},"anchor":null,"last_signal_mono_ms":null,"distance_m":900.0,
        "accepted":300,"rejected":0,"gap_ms":0}}"#,
        mono(0),
        mono(300),
        wall(300)
    );
    let mut run: RunRecorder = serde_json::from_str(&old).unwrap();
    run.interrupt().unwrap();
    run.resume(mono(400), wall(400)).unwrap();
    run_to(&mut run, 401..=500, 0.0);
    let (run, splits) = finished(run, 500);
    near(run.distance_m(), 1197.0);
    assert_eq!(splits, []);
}

#[derive(Debug, Clone)]
enum Step {
    Move(u64, f64, f32),
    Silence(u64),
    Pause(u64),
    Restart(u64),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        20 => (1u64..5, -5.0f64..40.0, 0.0f32..35.0).prop_map(|(wait, m, accuracy)| Step::Move(wait, m, accuracy)),
        1 => (20u64..200).prop_map(Step::Silence),
        1 => (1u64..200).prop_map(Step::Pause),
        1 => (1u64..200).prop_map(Step::Restart),
    ]
}

proptest! {
    #[test]
    fn kilometres_add_up_to_the_run(steps in prop::collection::vec(step(), 1..400)) {
        let mut run = started();
        let (mut second, mut metres) = (0, 0.0);
        let mut splits = Vec::new();
        for step in steps {
            match step {
                Step::Move(wait, more, accuracy) => {
                    second += wait;
                    metres += more;
                    run.add(Sample { accuracy_m: Some(accuracy), ..at(second, metres) });
                }
                Step::Silence(wait) => second += wait,
                Step::Pause(wait) => {
                    run.pause(mono(second), wall(second)).unwrap();
                    second += wait;
                    run.resume(mono(second), wall(second)).unwrap();
                }
                Step::Restart(wait) => {
                    run = serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
                    run.interrupt().unwrap();
                    second += wait;
                    run.resume(mono(second), wall(second)).unwrap();
                }
            }
            splits.extend(run.take_splits());
        }
        run.finish(mono(second), wall(second)).unwrap();
        splits.extend(run.take_splits());
        let distance = run.distance_m().unwrap_or(0.0);
        let sum: f64 = splits.iter().map(|split| split.distance_m).sum();
        prop_assert!((sum - distance).abs() < 0.01, "{sum} {distance}");
        prop_assert!(splits.iter().zip(1u32..).all(|(split, position)| split.position == position));
        prop_assert!(run.no_signal_ms() <= run.active_ms(0));
        prop_assert!(run.active_ms(0) + run.gap_ms() <= second * 1000);
        if distance > 0.0 && sum % 1000.0 != 0.0 {
            let time: u64 = splits.iter().map(|split| split.active_ms).sum();
            prop_assert!(time.abs_diff(run.active_ms(0)) <= splits.len() as u64);
        }
    }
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
