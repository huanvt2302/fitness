//! AI coaching and its administration (F22). The only personal fitness values that can leave the phone besides a
//! chosen summary, and only after the person agreed. Weights are grams.

use fitness_domain::{ValidationError, coach};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{MuscleGroup, Routine};

choice!(AiProvider { Google, Anthropic, Openai, Compatible });
choice!(CoachGoal { Fitness, Muscle, Strength, LoseWeight });
choice!(CoachLevel { Beginner, Intermediate, Advanced });
choice!(CoachEquipment { BodyWeight, Dumbbells, Gym });
choice!(CoachLanguage { En, Vi });

impl From<CoachEquipment> for coach::Equipment {
    fn from(value: CoachEquipment) -> Self {
        match value {
            CoachEquipment::BodyWeight => Self::BodyWeight,
            CoachEquipment::Dumbbells => Self::Dumbbells,
            CoachEquipment::Gym => Self::Gym,
        }
    }
}

request!(
    /// `weekdays`: 1 is Monday, in order. `muscles`: to train more, only for a plan.
    CoachProfile {
        height_cm: u32,
        weight_g: i64,
        goal: CoachGoal,
        level: CoachLevel,
        equipment: CoachEquipment,
        minutes: u32,
        weekdays: Vec<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        muscles: Option<Vec<MuscleGroup>>,
    }
);

impl CoachProfile {
    pub fn check(&self) -> Result<(), ValidationError> {
        if self.muscles.as_ref().is_some_and(|muscles| muscles.len() > 7) {
            return Err(ValidationError { field: "muscles", reason: "invalid" });
        }
        coach::check_profile(self.height_cm, self.weight_g, self.minutes, &self.weekdays)
    }
}

// Between phone and server

request!(
    /// `service` is the one that the person agreed to.
    CoachPlanBody { service: String, language: CoachLanguage, profile: CoachProfile }
);
request!(CoachSet { reps: u32, weight_g: Option<i64> });
request!(
    /// `exercise` is the key of a built-in one, or `custom-1` and so on. Without sets it was left out.
    /// `last_sets`: from the workout before with the same exercise.
    CoachDone {
        exercise: String,
        muscle_group: MuscleGroup,
        target_sets: Option<u32>,
        target_reps: Option<u32>,
        rest_seconds: Option<u32>,
        sets: Vec<CoachSet>,
        last_sets: Vec<CoachSet>,
    }
);
request!(
    /// Everything that is sent for a review. `planned` and `done`: gym workouts of the last 28 days.
    CoachReviewBody {
        service: String,
        language: CoachLanguage,
        profile: Option<CoachProfile>,
        minutes: u32,
        exercises: Vec<CoachDone>,
        planned: u32,
        done: u32,
    }
);

dto!(
    /// `service` is null while the AI is off. `used` and `limit` are requests of today.
    AiStatus { service: Option<String>, used: u32, limit: u32, is_admin: bool }
);

// Also sent back by the interface to save it.
request!(CoachTarget { exercise: String, sets: u32, reps: u32, rest_seconds: u32 });
request!(CoachDayDraft { weekday: u8, name: String, focus: String, exercises: Vec<CoachTarget> });
request!(CoachDraft { summary: String, progression: String, days: Vec<CoachDayDraft> });

impl CoachDraft {
    /// Rules K2 to K5 and K7. `None` when nothing useful is left.
    #[must_use]
    pub fn tidy(self, weekdays: &[u8], equipment: coach::Equipment, minutes: u32) -> Option<Self> {
        if self.days.len() < weekdays.len() {
            return None;
        }
        let days = self.days.into_iter().zip(weekdays).map(|(day, weekday)| {
            let mut exercises: Vec<CoachTarget> = Vec::new();
            for wanted in day.exercises {
                let is_new = exercises.iter().all(|e| e.exercise != wanted.exercise);
                if is_new && coach::fits(&wanted.exercise, equipment) {
                    let (sets, reps, rest_seconds) = coach::limit_target(
                        wanted.sets.into(),
                        wanted.reps.into(),
                        wanted.rest_seconds.into(),
                    );
                    exercises.push(CoachTarget { exercise: wanted.exercise, sets, reps, rest_seconds });
                }
            }
            let times: Vec<(u32, u32)> = exercises.iter().map(|e| (e.sets, e.rest_seconds)).collect();
            exercises.truncate(coach::exercises_that_fit(&times, minutes));
            let name = coach::plain_text(&day.name, coach::MAX_NAME);
            let focus = coach::plain_text(&day.focus, coach::MAX_FOCUS);
            (!exercises.is_empty() && !name.is_empty()).then_some(CoachDayDraft {
                weekday: *weekday,
                name,
                focus,
                exercises,
            })
        });
        Some(Self {
            days: days.collect::<Option<_>>()?,
            summary: coach::plain_text(&self.summary, coach::MAX_SUMMARY),
            progression: coach::plain_text(&self.progression, coach::MAX_SUMMARY),
        })
    }
}

dto!(CoachChange {
    exercise: String,
    sets: u32,
    reps: u32,
    rest_seconds: u32,
    weight_g: Option<i64>,
    reason: String,
});
dto!(CoachReview {
    summary: String,
    went_well: Vec<String>,
    to_improve: Vec<String>,
    changes: Vec<CoachChange>,
});

impl CoachReview {
    /// Rules K4, K6 and K7. `None` when it says nothing.
    #[must_use]
    pub fn tidy(self, workout: &CoachReviewBody) -> Option<Self> {
        let mut changes: Vec<CoachChange> = Vec::new();
        for wanted in self.changes {
            let Some(done) = workout.exercises.iter().find(|e| e.exercise == wanted.exercise) else {
                continue;
            };
            let is_new = changes.iter().all(|c| c.exercise != wanted.exercise);
            if !is_new || !coach::is_built_in(&wanted.exercise) {
                continue;
            }
            let (sets, reps, rest_seconds) =
                coach::limit_target(wanted.sets.into(), wanted.reps.into(), wanted.rest_seconds.into());
            let heaviest = done.sets.iter().filter_map(|set| set.weight_g).max();
            changes.push(CoachChange {
                sets,
                reps,
                rest_seconds,
                weight_g: coach::limit_weight(wanted.weight_g, heaviest),
                reason: coach::plain_text(&wanted.reason, coach::MAX_REASON),
                exercise: wanted.exercise,
            });
        }
        let summary = coach::plain_text(&self.summary, coach::MAX_SUMMARY);
        (!summary.is_empty()).then(|| Self {
            summary,
            went_well: coach::plain_points(&self.went_well),
            to_improve: coach::plain_points(&self.to_improve),
            changes,
        })
    }
}

// On the phone

request!(CoachAgreeRequest { service: String, after_each_workout: bool });
request!(CoachAskPlanRequest { language: CoachLanguage });
request!(
    /// `weeks`: 4, 8 or 12.
    CoachSavePlanRequest { draft: CoachDraft, start_date: String, local_time: String, weeks: u32 }
);
request!(CoachWorkoutRequest { session_id: Uuid });
request!(CoachAskReviewRequest { session_id: Uuid, language: CoachLanguage });

dto!(CoachAgreement { service: String, after_each_workout: bool });
dto!(
    /// The weight for the next workout.
    CoachWeight { exercise_id: Uuid, weight_g: i64 }
);
answers! { CoachPlanDay { weekday: u8, focus: String, routine: Routine, weights: Vec<CoachWeight> } }
answers! { CoachPlan {
    summary: String,
    progression: String,
    start_date: String,
    end_date: String,
    local_time: String,
    days: Vec<CoachPlanDay>,
} }
dto!(CoachWorkout { session_id: Uuid, title: Option<String>, date: String, is_reviewed: bool });
answers! {
    /// Everything about the coach that is on this phone. `workouts`: the last 5 gym workouts, newest first.
    CoachView {
        agreement: Option<CoachAgreement>,
        profile: Option<CoachProfile>,
        plan: Option<CoachPlan>,
        planned: u32,
        done: u32,
        workouts: Vec<CoachWorkout>,
    }
}
dto!(
    /// `sent`: exactly what a request for a review sends. `can_use`: the workout belongs to the present plan.
    CoachWorkoutReview {
        sent: CoachReviewBody,
        review: Option<CoachReview>,
        can_use: bool,
        is_used: bool,
    }
);

// Administration

dto!(AiUse { requests: u32, people: u32, input_tokens: i64, output_tokens: i64 });
dto!(
    /// `key_end`: the last characters of the saved key, empty for a short one, null without one that can be read.
    /// `has_secret`: the server can store a key.
    /// `is_key_readable` is false after the server's secret was changed.
    AiSettings {
        has_secret: bool,
        is_on: bool,
        provider: AiProvider,
        address: String,
        model: String,
        key_end: Option<String>,
        is_key_readable: bool,
        daily_limit: u32,
        today: AiUse,
        month: AiUse,
    }
);
request!(
    /// `address` only for COMPATIBLE, else empty. Without `api_key` the saved one stays.
    AiSettingsRequest {
        is_on: bool,
        provider: AiProvider,
        address: String,
        model: String,
        api_key: Option<String>,
        daily_limit: u32,
    }
);
request!(AiModelsRequest { provider: AiProvider, address: String, api_key: Option<String> });
dto!(AiModel { id: String, name: String });
dto!(
    /// How long the answer took.
    AiTest { ms: u32 }
);

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(weekdays: &[u8], equipment: CoachEquipment) -> CoachProfile {
        CoachProfile {
            height_cm: 170,
            weight_g: 65_000,
            goal: CoachGoal::Fitness,
            level: CoachLevel::Beginner,
            equipment,
            minutes: 45,
            weekdays: weekdays.to_vec(),
            muscles: None,
        }
    }

    fn day(exercises: &[&str]) -> CoachDayDraft {
        let target =
            |e: &&str| CoachTarget { exercise: (*e).to_owned(), sets: 50, reps: 10, rest_seconds: 60 };
        CoachDayDraft {
            weekday: 9,
            name: "Day\n1".into(),
            focus: "Legs".into(),
            exercises: exercises.iter().map(target).collect(),
        }
    }

    fn draft(days: Vec<CoachDayDraft>) -> CoachDraft {
        CoachDraft { summary: "Start light.".into(), progression: String::new(), days }
    }

    #[test]
    fn a_plan_is_corrected_or_refused() {
        let mine = profile(&[2, 5], CoachEquipment::Dumbbells);
        let first = day(&["goblet-squat", "goblet-squat", "deadlift", "invented", "push-up"]);
        let plan = draft(vec![first, day(&["lunge"]), day(&["crunch"])])
            .tidy(&mine.weekdays, mine.equipment.into(), mine.minutes)
            .unwrap();
        let keys =
            |n: usize| -> Vec<&str> { plan.days[n].exercises.iter().map(|e| e.exercise.as_str()).collect() };
        assert_eq!((plan.days.len(), plan.days[0].weekday, plan.days[1].weekday), (2, 2, 5));
        assert_eq!((keys(0), keys(1)), (vec!["goblet-squat", "push-up"], vec!["lunge"]));
        assert_eq!((plan.days[0].name.as_str(), plan.days[0].exercises[0].sets), ("Day 1", 6));
        // A second pass, as on the phone, changes nothing.
        assert_eq!(plan.clone().tidy(&mine.weekdays, mine.equipment.into(), mine.minutes), Some(plan));
        assert_eq!(
            draft(vec![day(&["lunge"])]).tidy(&mine.weekdays, mine.equipment.into(), mine.minutes),
            None
        );
        assert_eq!(
            draft(vec![day(&["lunge"]), day(&["deadlift"])]).tidy(
                &mine.weekdays,
                mine.equipment.into(),
                mine.minutes
            ),
            None
        );
    }

    #[test]
    fn a_review_only_changes_what_was_in_the_workout() {
        let done = |exercise: &str, weight_g| CoachDone {
            exercise: exercise.into(),
            muscle_group: MuscleGroup::Legs,
            target_sets: Some(3),
            target_reps: Some(8),
            rest_seconds: Some(90),
            sets: vec![CoachSet { reps: 8, weight_g }],
            last_sets: Vec::new(),
        };
        let body = CoachReviewBody {
            service: "Google".into(),
            language: CoachLanguage::En,
            profile: None,
            minutes: 40,
            exercises: vec![done("back-squat", Some(60_000)), done("push-up", None), done("custom-1", None)],
            planned: 4,
            done: 3,
        };
        let change = |exercise: &str| CoachChange {
            exercise: exercise.into(),
            sets: 4,
            reps: 8,
            rest_seconds: 90,
            weight_g: Some(200_000),
            reason: "More".into(),
        };
        let keys = ["back-squat", "back-squat", "push-up", "custom-1", "deadlift"];
        let review = CoachReview {
            summary: "Good".into(),
            went_well: Vec::new(),
            to_improve: Vec::new(),
            changes: keys.map(change).into(),
        };
        let tidy = review.clone().tidy(&body).unwrap();
        let left: Vec<_> = tidy.changes.iter().map(|c| (c.exercise.as_str(), c.weight_g)).collect();
        assert_eq!(left, [("back-squat", Some(63_000)), ("push-up", None)]);
        assert_eq!(CoachReview { summary: " \n".into(), ..review }.tidy(&body), None);
    }

    #[test]
    fn a_request_never_prints_its_values() {
        let request = AiModelsRequest {
            provider: AiProvider::Google,
            address: String::new(),
            api_key: Some("secret-key".into()),
        };
        assert_eq!(format!("{request:?}"), "AiModelsRequest");
    }
}
