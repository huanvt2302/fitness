# Validation: Workouts That Are Ready

2026-12-26, version 0.13.0, this Mac (Apple silicon).

| Check | Result |
|---|---|
| Rust: formatting, domain check, clippy, cargo deny, generated types | Passed |
| Rust tests | 580 passed, 0 failed |
| Interface: types, lint, build, audit | Passed |
| Interface tests | 522 passed, 0 failed |

A first full run stopped because the disk was full. Outdated build results were deleted, and the whole run was repeated.

## Emulator, Android 17, with an invented person on the local server

- Without any values: a whole workout with body weight, and the missing values by name. With values: other exercises for a gym.
- Sets changed, an exercise removed, another workout chosen, the workout started with these changes. After it ended, the other day came first, and the lifted weight was suggested.
- Dragging with a finger in a routine: to the next place, past the edge of the screen to the end, and a tap on the lines.
- Light and dark, and 320 px with text at 150 %, without sideways scrolling.

## Not tried

- The handles in the ready workout were looked at in a browser with copied answers, not on the emulator, because a workout was open there. They are the same part as in the routine, and a test covers the order that is sent.
- TalkBack. A trainer has not reviewed the exercises.
- The owner's phone.
