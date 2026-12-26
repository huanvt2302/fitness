# Data Model: Guided Workout and Quick Log

Migration `0014_guided_workout.sql`. It only adds and widens, so every earlier record stays valid.

| Table | Change |
|---|---|
| `activity_sessions` | `session_type`: `GUIDED_WORKOUT`, `QUICK_LOG` or NULL |
| `workout_sets` | Made again with `reps` NULL allowed. `weight_g` only together with `reps`. All rows are copied |
| `open_timers` | `current_exercise_id`, NULL when the exercise is removed |
| `session_muscles` (new) | `session_id`, `muscle_group`: what a quick log names. No row: not told |
| `workout_photos` (new) | `session_id`, `width`, `height`, `jpeg`: at most one for each quick log |

| Type | `source` | `activity_type` | Exercises and sets | Muscles, photo |
|---|---|---|---|---|
| `GUIDED_WORKOUT` | `GYM` | `GYM` | Yes, sets usually without numbers | No |
| `QUICK_LOG` | `MANUAL` | `GYM` | None | Optional |
| none | any | any | As before | No |

## What readers do with a set without repetitions

| Reader | Behavior |
|---|---|
| Sets for each muscle and week | Counted as a set, and as one without a weight |
| Lifted amount, records, history of an exercise, suggestion for next time | Left out |
| Coach | Left out. An exercise with only such sets is not sent, because an empty list would mean "not done" |
| Saved file | `reps` is missing. In the table for a spreadsheet the cell is empty |

## Saved file

New optional fields: `sessionType`, `muscles`, `photo` (width and height). Version 2 when any of them or a set without repetitions is in the file, otherwise 1. Both can be restored.
