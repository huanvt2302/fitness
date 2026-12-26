# Validation: Guided Workout and Quick Log

2026-12-26, version 0.14.0, this Mac (Apple silicon).

| Check | Result |
|---|---|
| Rust: formatting, domain check, clippy, cargo deny, generated types | Passed |
| Rust tests | 596 passed, 0 failed |
| Interface: types, lint, build, audit | Passed |
| Interface tests | 545 passed, 0 failed |
| Android tests of the plugin, on an emulator with Android 17 | 80 run: 79 passed, 1 skipped, 0 failed |

A database of the version before, with an open and a finished workout, keeps every value (SC-003). An import of the same workout counts once, whichever comes first. Both are tests with invented records.

## Emulator, Android 17, with an invented person and no connection

- A guided workout: one tap for each set, the rest starts by itself, skip, undo, next exercise, pause, finish. An exercise that was passed over does not appear as completed.
- Screen locked during a rest: the notification "Rest is over" came with a vibration, and the app showed the next set after unlocking.
- Forced stop during a rest: after the start the same exercise, the same sets and the countdown at the time of the clock.
- "Keep screen on": the flag of the window was there only while the guided workout was in front, also after a restart.
- With notifications refused, the app vibrated by itself while it was in front.
- Quick log past midnight, with muscles, note and a chosen photo. Then changed, the photo removed, and a record deleted.
- 320 px with text at 150 %, without sideways scrolling. Light and dark, Vietnamese and English, each looked at on some of the screens. A test goes through every screen for accessibility.

## Found and corrected

- With large text the buttons covered the countdown. "Finish workout" and "Undo" no longer stay at the bottom edge, and the number has a largest size.
- A quick log could be saved while its photo was still being prepared, and then had no photo. The button waits now.

## Not tried

- Training with it on the owner's phone. Version 0.14.0 was installed there on 2026-12-26 at 22:26 and starts. How strong the vibration and the sound are on a real phone.
- A photo from the camera, and Health Connect with a real other app.
- Vibration without notifications before Android 13 while the app is not in front. Android does not allow it.
- TalkBack.
