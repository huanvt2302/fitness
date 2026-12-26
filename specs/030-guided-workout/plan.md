# Implementation Plan: Guided Workout and Quick Log

| Question | Decision | Why |
|---|---|---|
| Two modes or a new kind of record | Both are an activity as before, with a `session_type` | History, totals, goals, plan, export and duplicates work without a second path |
| Source | Guided: `GYM`. Quick log: `MANUAL` with activity type `GYM` | A manual entry already wins over an import, and never pretends to be measured |
| A completed set without numbers | A row in `workout_sets` with `reps` NULL | "Done" is a fact. The planned number is not |
| When is an exercise completed | Calculated: done sets ≥ planned sets, or one set without a plan | Nothing can contradict the sets, also after a correction |
| The shown exercise | `open_timers.current_exercise_id` | Leaves with the open workout, and survives a restart |
| Repeated tap | The request names the number of the set. If that many are done, nothing is added | A lost answer cannot make a second set |
| Pause | Ends the rest | The person is away. A countdown would call them back |
| Photo | A BLOB in `workout_photos` | Deleted by the same cascade and transaction as the workout, never left behind. Prepared pictures have at most 2048 px and no metadata |
| Photo in a saved file | `fitness/photos/<id>.jpg` | Can be looked at without the app |
| File version | 2 only when a file has something new, otherwise 1 | An earlier app says "newer" and not "damaged", and still reads what it can |
| Keep screen on | A flag of Android's window, set by the plugin while the screen is in front | Needs no permission and cannot be forgotten, unlike a wake lock |
| Signal without notifications | Vibration by the plugin; new permission `VIBRATE`, which Android grants without a question | FR-006 for people who refused notifications |
| Earlier screen | Stays for detailed workouts and for open ones | Nobody loses a feature or an open workout |
| Coach | A guided workout without numbers is not offered for a review. The weight of the coach stays for next time | Its server knows only sets with repetitions |

Rules live in `domain::guided`, storage and commands in `mobile-core`, and the interface only shows what Rust answers. Commands: `guided_set_done`, `guided_show`, `quick_log_save`, `screen_keep_on`; `gym_start` takes a `sessionType`. The tables are in [data-model.md](./data-model.md).

Constitution: Rust writes the database, everything works offline, nothing leaves the phone, no check-in is required, missing values stay missing. All pass.
