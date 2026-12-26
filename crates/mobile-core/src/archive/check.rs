//! The rules for the content of a file, the same for saving and for restoring. They accept everything that the
//! database can hold.

use std::{
    collections::{HashMap, HashSet},
    ops::RangeInclusive,
};

use fitness_contracts::{ActivityKind, SessionType, SourceKind};
use uuid::Uuid;

use super::format::{
    ActivityRow, Archive, CoachRow, ExerciseRow, GoalRow, HabitRow, OriginRow, PersonalRow, PlanRow,
    RemindersRow, RoutineRow, RunRow, StepsRow, WorkoutRow,
};
use crate::text;

pub const MAX_POINTS: u32 = 200_000;
const MAX_SPLITS: usize = 2_000;
const MAX_ACTIVE_MS: i64 = 48 * 60 * 60 * 1000;
const MAX_DISTANCE_M: f64 = 1_000_000.0;
/// The interface can count no further without errors.
const MAX_NUMBER: i64 = (1 << 53) - 1;

/// The number of readable points of each run.
pub type Points = HashMap<Uuid, u32>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Activities,
    Exercises,
    Routines,
    Plans,
    Goals,
    Habits,
    Steps,
    Reminders,
    DeletedImports,
    Coach,
    Personal,
}

/// What an export does about a fault. When restoring, any fault makes the file useless.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repair {
    LeaveOut,
    /// `superseded_by`, `occurrence` or `routine_id` points to nothing in the file.
    Unlink,
    /// An exercise in a workout or routine points to nothing.
    LeaveOutExercise(usize),
}

/// The record at this place of the list breaks a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fault {
    pub list: List,
    pub index: usize,
    pub repair: Repair,
}

fn is_time(ms: i64) -> bool {
    // The last moments of the year 9999 are missing in the library, and the first of the year 1 begin here.
    (-62_135_596_800_000..=jiff::Timestamp::MAX.as_millisecond()).contains(&ms)
}

fn is_date(text: &str) -> bool {
    text::date(text, "date").is_ok_and(|date| date.year() >= 1)
}

fn is_clock(text: &str) -> bool {
    text::time(text, "localTime").is_ok()
}

fn is_text(text: &str, length: RangeInclusive<usize>) -> bool {
    length.contains(&text.chars().count()) && !text.chars().any(|c| c.is_control() && c != '\n')
}

fn within<T: PartialOrd>(value: Option<T>, range: RangeInclusive<T>) -> bool {
    value.is_none_or(|value| range.contains(&value))
}

fn all<T>(items: &[T], rule: impl Fn(&T) -> bool) -> bool {
    items.iter().all(rule)
}

/// True if no value appears twice.
fn differ<'a>(values: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = HashSet::new();
    values.into_iter().all(|value| seen.insert(value))
}

fn activity(row: &ActivityRow, points: &Points) -> bool {
    let shift = i64::from(row.utc_offset_minutes).saturating_mul(60_000);
    let begins = row.started_at_ms;
    let longest = if row.source == SourceKind::Gps { f64::MAX } else { MAX_DISTANCE_M };
    [begins, row.ended_at_ms, begins.saturating_add(shift), row.created_at_ms, row.updated_at_ms]
        .into_iter()
        .all(is_time)
        && (-18 * 60..=18 * 60).contains(&row.utc_offset_minutes)
        && row.ended_at_ms >= begins
        && (0..=MAX_ACTIVE_MS).contains(&row.active_ms)
        && within(row.distance_m, 0.0..=longest)
        && within(row.avg_heart_rate_bpm, 20..=260)
        && row.title.as_deref().is_none_or(|title| is_text(title, 1..=100))
        && row.notes.as_deref().is_none_or(|notes| is_text(notes, 1..=2000))
        && (row.gym.is_empty() || row.source == SourceKind::Gym)
        && (row.run.is_none() || row.source == SourceKind::Gps)
        && (row.origin.is_none() || row.source == SourceKind::HealthConnect)
        && row.occurrence.as_ref().is_none_or(|plan| is_date(&plan.original_date))
        && session(row)
        && all(&row.gym, workout)
        && row.run.as_ref().is_none_or(|run| is_run(run, points.get(&row.id).copied().unwrap_or(0)))
        && row.origin.as_ref().is_none_or(origin)
}

/// What only one kind of gym workout has.
fn session(row: &ActivityRow) -> bool {
    let kind_fits = match row.session_type {
        None => true,
        Some(SessionType::GuidedWorkout) => row.source == SourceKind::Gym,
        Some(SessionType::QuickLog) => {
            row.source == SourceKind::Manual && row.activity_type == ActivityKind::Gym
        }
    };
    let is_quick = row.session_type == Some(SessionType::QuickLog);
    kind_fits
        && (is_quick || (row.muscles.is_empty() && row.photo.is_none()))
        && row.muscles.iter().collect::<HashSet<_>>().len() == row.muscles.len()
        && row.photo.as_ref().is_none_or(|photo| photo.width > 0 && photo.height > 0)
}

fn targets(sets: Option<u32>, reps: Option<u32>, rest: Option<u32>) -> bool {
    within(sets, 1..=20) && within(reps, 1..=1000) && within(rest, 0..=900)
}

fn workout(row: &WorkoutRow) -> bool {
    targets(row.target_sets, row.target_reps, row.rest_seconds)
        && all(&row.sets, |set| {
            within(set.reps, 1..=1000)
                && (set.reps.is_some() || set.weight_g.is_none())
                && within(set.weight_g, 1..=1_000_000)
                && is_time(set.completed_at_ms)
        })
}

fn is_run(run: &RunRow, points: u32) -> bool {
    [run.gap_ms, run.no_signal_ms, run.rejected_points].iter().all(|n| (0..=MAX_NUMBER).contains(n))
        && run.route_deleted_at_ms.is_none_or(is_time)
        && run.points == points
        && points <= MAX_POINTS
        && run.splits.len() <= MAX_SPLITS
        && all(&run.splits, |split| {
            split.distance_m > 0.0
                && split.distance_m <= 1000.0
                && (0..=MAX_NUMBER).contains(&split.active_ms)
                && split.pace_s_per_km != Some(0)
        })
}

fn origin(row: &OriginRow) -> bool {
    row.source_device_kind.as_deref().is_none_or(|kind| crate::health::device_kind(kind).is_some())
}

fn exercise(row: &ExerciseRow) -> bool {
    is_text(&row.name, 1..=80)
        && row.archived_at_ms.is_none_or(is_time)
        && is_time(row.created_at_ms)
        && is_time(row.updated_at_ms)
}

fn routine(row: &RoutineRow) -> bool {
    is_text(&row.name, 1..=80)
        && row.archived_at_ms.is_none_or(is_time)
        && is_time(row.created_at_ms)
        && is_time(row.updated_at_ms)
        && all(&row.exercises, |e| targets(e.target_sets, e.target_reps, e.rest_seconds))
}

fn plan(row: &PlanRow) -> bool {
    is_text(&row.title, usize::from(!row.is_rest_day)..=100)
        && is_date(&row.start_date)
        && row.end_date.as_deref().is_none_or(is_date)
        && is_clock(&row.local_time)
        && (0..=127).contains(&row.weekday_mask)
        && within(row.planned_minutes, 1..=1440)
        && within(row.reminder_minutes_before, 0..=1440)
        && is_time(row.created_at_ms)
        && is_time(row.updated_at_ms)
        && all(&row.changes, |change| {
            is_date(&change.original_date)
                && change.new_date.as_deref().is_none_or(is_date)
                && change.new_local_time.as_deref().is_none_or(is_clock)
                && (change.new_date.is_some() || change.new_local_time.is_none())
        })
        && all(&row.done, |done| is_date(&done.original_date) && is_time(done.done_at_ms))
        && differ(row.changes.iter().map(|change| change.original_date.as_str()))
        && differ(row.done.iter().map(|done| done.original_date.as_str()))
}

fn goal(row: &GoalRow) -> bool {
    (1..=i64::from(u32::MAX)).contains(&row.target)
        && is_date(&row.effective_from)
        && row.effective_to.as_ref().is_none_or(|end| is_date(end) && *end > row.effective_from)
        && is_time(row.created_at_ms)
}

fn habit(row: &HabitRow) -> bool {
    is_text(&row.name, 1..=80)
        && (1..=7).contains(&row.days_per_week)
        && row.archived_at_ms.is_none_or(is_time)
        && is_time(row.created_at_ms)
        && is_time(row.updated_at_ms)
        && all(&row.days, |day| is_date(day))
        && differ(row.days.iter().map(String::as_str))
}

fn steps(row: &StepsRow) -> bool {
    is_date(&row.local_date) && (0..=i64::from(u32::MAX)).contains(&row.steps) && is_time(row.updated_at_ms)
}

fn reminders(row: &RemindersRow) -> bool {
    match (&row.quiet_from, &row.quiet_until) {
        (None, None) => true,
        (Some(from), Some(until)) => is_clock(from) && is_clock(until) && from != until,
        _ => false,
    }
}

fn personal(row: &PersonalRow) -> bool {
    row.profile.age.is_none()
        && row.birth_year.is_none_or(|year| (1900..=2200).contains(&year))
        && row.profile.workout_time.as_ref().is_none_or(|time| is_clock(time))
        && row.profile.check().is_ok()
}

fn coach(row: &CoachRow) -> bool {
    let texts = |list: &[String]| list.len() <= 10 && all(list, |text| is_text(text, 0..=1000));
    row.profile.as_ref().is_none_or(|profile| profile.check().is_ok())
        && row.plan.as_ref().is_none_or(|plan| {
            is_text(&plan.summary, 0..=1000)
                && is_text(&plan.progression, 0..=1000)
                && is_date(&plan.start_date)
                && is_date(&plan.end_date)
                && is_clock(&plan.local_time)
                && is_time(plan.created_at_ms)
                && plan.days.len() <= 7
                && all(&plan.days, |day| {
                    let exercises: HashSet<Uuid> = day.weights.iter().map(|w| w.exercise_id).collect();
                    (1..=7).contains(&day.weekday)
                        && is_text(&day.focus, 0..=200)
                        && exercises.len() == day.weights.len()
                        && all(&day.weights, |weight| (1..=1_000_000).contains(&weight.weight_g))
                })
                && plan.days.iter().map(|day| day.routine_id).collect::<HashSet<_>>().len() == plan.days.len()
        })
        && all(&row.workouts, |workout| {
            workout.review.is_some() == workout.reviewed_at_ms.is_some()
                && workout.reviewed_at_ms.is_none_or(is_time)
                && workout.applied_at_ms.is_none_or(is_time)
                && workout.review.as_ref().is_none_or(|review| {
                    is_text(&review.summary, 1..=1000)
                        && texts(&review.went_well)
                        && texts(&review.to_improve)
                        && review.changes.len() <= 100
                        && all(&review.changes, |change| {
                            fitness_domain::coach::is_built_in(&change.exercise)
                                && targets(Some(change.sets), Some(change.reps), Some(change.rest_seconds))
                                && within(change.weight_g, 1..=1_000_000)
                                && is_text(&change.reason, 0..=300)
                        })
                })
        })
        && row.workouts.iter().map(|w| w.session_id).collect::<HashSet<_>>().len() == row.workouts.len()
}

struct Check<'a> {
    faults: Vec<Fault>,
    ids: HashSet<Uuid>,
    built_in: &'a HashSet<Uuid>,
}

impl Check<'_> {
    fn add(&mut self, list: List, index: usize, repair: Repair) {
        self.faults.push(Fault { list, index, repair });
    }

    /// Records of one list, each with its own rule and the IDs in it.
    fn list<T>(&mut self, list: List, rows: &[T], rule: impl Fn(&T) -> bool, ids: impl Fn(&T) -> Vec<Uuid>) {
        for (index, row) in rows.iter().enumerate() {
            let own = ids(row);
            let is_new = own.iter().all(|id| self.ids.insert(*id) && !self.built_in.contains(id));
            if !is_new || !rule(row) {
                self.add(list, index, Repair::LeaveOut);
            }
        }
    }

    /// One record for each key.
    fn once<'a>(&mut self, list: List, keys: impl Iterator<Item = (usize, &'a str)>) {
        let mut seen = HashSet::new();
        for (index, key) in keys {
            if !seen.insert(key) {
                self.add(list, index, Repair::LeaveOut);
            }
        }
    }
}

/// Every broken rule. `built_in`: the exercises that every phone has.
pub fn check(archive: &Archive, points: &Points, built_in: &HashSet<Uuid>) -> Vec<Fault> {
    let mut check = Check { faults: Vec::new(), ids: HashSet::new(), built_in };
    check.list(List::Exercises, &archive.exercises, exercise, |row| vec![row.id]);
    check.list(List::Routines, &archive.routines, routine, |row| {
        std::iter::once(row.id).chain(row.exercises.iter().map(|e| e.id)).collect()
    });
    check.list(List::Plans, &archive.plans, plan, |row| vec![row.id]);
    check.list(
        List::Activities,
        &archive.activities,
        |row| activity(row, points),
        |row| {
            let sets = row.gym.iter().flat_map(|w| w.sets.iter().map(|set| set.id));
            let photo = row.photo.iter().map(|photo| photo.id);
            std::iter::once(row.id).chain(row.gym.iter().map(|w| w.id)).chain(sets).chain(photo).collect()
        },
    );
    check.list(List::Goals, &archive.goals, goal, |row| vec![row.id]);
    check.list(List::Habits, &archive.habits, habit, |row| vec![row.id]);
    check.list(List::Steps, &archive.steps, steps, |_| Vec::new());
    check.list(List::DeletedImports, &archive.deleted_imports, origin, |_| Vec::new());
    if archive.reminders.as_ref().is_some_and(|row| !reminders(row)) {
        check.add(List::Reminders, 0, Repair::LeaveOut);
    }
    if archive.coach.as_ref().is_some_and(|row| !coach(row)) {
        check.add(List::Coach, 0, Repair::LeaveOut);
    }
    if archive.personal.as_ref().is_some_and(|row| !personal(row)) {
        check.add(List::Personal, 0, Repair::LeaveOut);
    }
    check.once(List::Steps, archive.steps.iter().map(|row| row.local_date.as_str()).enumerate());
    let kinds: Vec<String> = archive.goals.iter().map(|goal| format!("{:?}", goal.kind)).collect();
    let current = archive.goals.iter().zip(&kinds).enumerate().filter(|(_, (g, _))| g.effective_to.is_none());
    check.once(List::Goals, current.map(|(index, (_, kind))| (index, kind.as_str())));
    let imported: Vec<&str> =
        archive.activities.iter().filter_map(|a| Some(a.origin.as_ref()?.external_id.as_str())).collect();
    let of_activities = archive.activities.iter().enumerate();
    check.once(
        List::Activities,
        of_activities.filter_map(|(index, a)| Some((index, a.origin.as_ref()?.external_id.as_str()))),
    );
    let imported: HashSet<&str> = imported.into_iter().collect();
    let deleted = || archive.deleted_imports.iter().map(|row| row.external_id.as_str()).enumerate();
    check.once(List::DeletedImports, deleted());
    for (index, _) in deleted().filter(|(_, id)| imported.contains(id)) {
        check.add(List::DeletedImports, index, Repair::LeaveOut);
    }
    links(archive, &mut check);
    if super::coach::linked(archive, built_in) != archive.coach {
        check.add(List::Coach, 0, Repair::Unlink);
    }
    check.faults
}

fn links(archive: &Archive, check: &mut Check<'_>) {
    let exercises: HashSet<Uuid> =
        archive.exercises.iter().map(|e| e.id).chain(check.built_in.iter().copied()).collect();
    let routines: HashSet<Uuid> = archive.routines.iter().map(|r| r.id).collect();
    let plans: HashSet<Uuid> = archive.plans.iter().map(|p| p.id).collect();
    let counted: HashSet<Uuid> =
        archive.activities.iter().filter(|a| a.superseded_by.is_none()).map(|a| a.id).collect();
    for (index, row) in archive.routines.iter().enumerate() {
        for (place, exercise) in row.exercises.iter().enumerate() {
            if !exercises.contains(&exercise.exercise_id) {
                check.add(List::Routines, index, Repair::LeaveOutExercise(place));
            }
        }
    }
    for (index, row) in archive.plans.iter().enumerate() {
        let is_gym = row.activity_type == ActivityKind::Gym;
        if row.routine_id.is_some_and(|id| !routines.contains(&id) || !is_gym) {
            check.add(List::Plans, index, Repair::Unlink);
        }
    }
    for (index, row) in archive.activities.iter().enumerate() {
        let known = row.superseded_by.is_none_or(|id| counted.contains(&id))
            && row.occurrence.as_ref().is_none_or(|plan| plans.contains(&plan.schedule_id));
        if !known {
            check.add(List::Activities, index, Repair::Unlink);
        }
        for (place, workout) in row.gym.iter().enumerate() {
            if !exercises.contains(&workout.exercise_id) {
                check.add(List::Activities, index, Repair::LeaveOutExercise(place));
            }
        }
    }
}

/// Leaves out what breaks a rule, until nothing does. Answers with the number of records left out.
pub fn repair(archive: &mut Archive, points: &Points, built_in: &HashSet<Uuid>) -> u32 {
    let mut left_out = 0;
    loop {
        let mut faults = check(archive, points, built_in);
        if faults.is_empty() {
            return left_out;
        }
        // From the end, so that the places of the others stay right. Leaving out a record goes last.
        faults.sort_by_key(|fault| {
            let place = match fault.repair {
                Repair::LeaveOutExercise(place) => Some(place),
                _ => None,
            };
            (std::cmp::Reverse(fault.index), fault.repair == Repair::LeaveOut, std::cmp::Reverse(place))
        });
        let mut gone = Vec::new();
        for fault in faults {
            match fault.repair {
                Repair::LeaveOut if !gone.contains(&(fault.list as u8, fault.index)) => {
                    gone.push((fault.list as u8, fault.index));
                    leave_out(archive, fault.list, fault.index);
                    left_out += 1;
                }
                Repair::LeaveOut => {}
                Repair::Unlink if fault.list == List::Coach => {
                    archive.coach = super::coach::linked(archive, built_in);
                }
                Repair::Unlink => unlink(archive, fault),
                Repair::LeaveOutExercise(place) => match fault.list {
                    List::Routines => drop(archive.routines[fault.index].exercises.remove(place)),
                    _ => drop(archive.activities[fault.index].gym.remove(place)),
                },
            }
        }
    }
}

fn leave_out(archive: &mut Archive, list: List, index: usize) {
    match list {
        List::Activities => drop(archive.activities.remove(index)),
        List::Exercises => drop(archive.exercises.remove(index)),
        List::Routines => drop(archive.routines.remove(index)),
        List::Plans => drop(archive.plans.remove(index)),
        List::Goals => drop(archive.goals.remove(index)),
        List::Habits => drop(archive.habits.remove(index)),
        List::Steps => drop(archive.steps.remove(index)),
        List::Reminders => archive.reminders = None,
        List::DeletedImports => drop(archive.deleted_imports.remove(index)),
        List::Coach => archive.coach = None,
        List::Personal => archive.personal = None,
    }
}

/// `check` finds the same fault again if only the other link was wrong, so both are looked at here.
fn unlink(archive: &mut Archive, fault: Fault) {
    if fault.list == List::Plans {
        archive.plans[fault.index].routine_id = None;
        return;
    }
    let plans: HashSet<Uuid> = archive.plans.iter().map(|plan| plan.id).collect();
    let counted: HashSet<Uuid> =
        archive.activities.iter().filter(|a| a.superseded_by.is_none()).map(|a| a.id).collect();
    let row = &mut archive.activities[fault.index];
    if row.occurrence.as_ref().is_some_and(|plan| !plans.contains(&plan.schedule_id)) {
        row.occurrence = None;
    }
    if row.superseded_by.is_some_and(|id| !counted.contains(&id)) {
        row.superseded_by = None;
        row.overlap_reviewed = false;
    }
}
