# Implementation Plan: Workouts That Are Ready

| Question | Decision | Why |
|---|---|---|
| Where is it chosen | `domain::personal::workouts`, the suggested ready-made plan of F25 for each kind of day | One set of rules for a plan and for a single workout |
| Which day | The one that shares the fewest exercises with the last gym workout | Alternates without storing anything, also after a changed workout |
| With a plan | Its days instead. Today's first, then the one done longest ago | The plan has the targets and weights of the person |
| Commands | New `gym_suggest`, only reads. `gym_start` takes changed exercises and a title. `gym_exercise_add` takes a list with targets | One write for the whole workout, so it is never half filled |
| Own changes | Copied into the workout like a routine. The routine is still linked, so a review by the coach works | History does not change with the plan |
| Screen | `gym-ready`, between the button and the workout | The clock should not run while someone reads |

No migration, no new permission, no change of the server. Constitution: I, III and IX pass.
