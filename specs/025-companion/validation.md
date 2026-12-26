# Validation: Companion and Exercise Pictures

2026-12-26, version 0.10.0, this Mac (Apple silicon).

## Checks

| Check | Result |
|---|---|
| `cargo fmt`, `check-domain.sh`, `clippy -D warnings`, `cargo deny` | Passed |
| Rust tests of the workspace | 571 passed, 0 failed |
| `svelte-check`, `eslint`, `prettier`, `vite build`, `pnpm audit` | Passed |
| Interface tests | 504 passed, 0 failed. They include that all 21 forms and all 40 built-in exercises have their pictures |

## Pictures

All 21 animals and all 40 exercises were looked at by the developer, for limbs, grip, equipment and technique. None had to be made again. No trainer has looked at them. Together they take about 1 MB in the app.

## Emulator

- With a BMI of 24.9 and three weeks of two training days, the core gave level 4 and the second raccoon.
- The card showed that the animal had grown. After the animal was looked at, the note was gone, also after a restart of the app.
- The two positions of an exercise fade into each other. With the animations of the phone turned off, they stand side by side.
- The pictures appear in the list of exercises, in a ready-made plan, and in a running workout.
- Dark theme: the pictures lie on white tiles.
- 320 px wide with text at 200 %: nothing runs out of the screen on the training screen, the companion, the list, an exercise and the workout, and no target is smaller than 48 px.

## Not tried

- A physical phone, TalkBack, and a real change from one animal to the next over weeks. The rules for that are tested in `domain` with invented weeks.

## Installed

2026-12-26, at the owner's request: API `fda18b9` on the server at 12:47 (UTC+7), healthy, no migration needed. Version 0.10.0 (10000) over the old one on the owner's phone at 12:49. The app was not opened or tested there by the developer.
