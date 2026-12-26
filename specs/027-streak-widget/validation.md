# Validation: Companion on the Home Screen

2026-12-26, version 0.12.0, this Mac (Apple silicon).

## Checks

| Check | Result |
|---|---|
| Rust: formatting, domain check, clippy, cargo deny, generated types | Passed |
| Rust tests | 573 passed, 0 failed |
| Interface: types, lint, build, audit | Passed |
| Interface tests | 511 passed, 0 failed |
| Instrumented tests of the Android plugin, Android 17 emulator | 80 run: 79 passed, 1 skipped (Health Connect). 8 of them for the widget: texts in both languages, all 21 pictures, contrast of each color, small sizes |

The generated TypeScript types of 0.11.0 had been formatted by another tool by mistake, so the check of the CI would have failed. They are written by the generator again, and the local check now covers it.

## Emulator

- Added from the app through Android's own question, whose example shows the fox and an invented streak.
- Good weeks were recorded one after the other: at 1, 2, 4, 8 and 12 the widget changed to green, blue, violet, crimson and gold within two seconds. The animal grew with them, from fox to wolf.
- After all workouts were deleted, it was plain again, in light and dark.
- Resized to two cells and to one row, and with text at 200 %: one row then shows only the streak.
- After signing out both widgets showed only the name of the app.
- The screen of the companion shows the five colors in one row, in light and dark.

## Not tried

- The owner's phone and its home screen, TalkBack, Android 9 to 11, where the bar of the goal is left out on the widget with the companion.
- The end of a real week. The rule is tested with invented dates.
