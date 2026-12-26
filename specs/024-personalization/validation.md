# Validation: Personalization

2026-12-26, on the development Mac, version 0.9.0. All people and values were invented, and the AI service was a stand-in.

| Check | Result |
|---|---|
| All checks of `scripts/check-all.sh` | PASS: 566 Rust tests, 495 interface tests |
| All nine steps on an emulator, from goals to the result with the BMI | PASS, after a correction: every step was refused, because the interface sent fields that Rust does not know. A test now holds the exact request |
| Skipping steps, and closing the app at step 4 | PASS. The training screen offers to continue with step 4 |
| A ready-made plan in the calendar, without a connection to the server | PASS |
| Four training days | Corrected: the gentle plan trained the same muscles on two days in a row. All plans are now split from four days on, when there are weights. Checked by a test, not looked at again |
| AI plan with missing values | PASS. Only the missing steps are asked. The target muscle reached the stand-in |
| Changing values in Settings | PASS |
| Training is the first screen, and AI coaching has its own tab | PASS |
| 320 dp wide with 200% text: the new screens, and the coach and profile tabs | PASS. Nothing wider than the screen, no control below 48 dp |
| Light and dark | PASS, by looking at pictures |

## Not run

- On a phone. Version 0.9.0 was installed on the owner's phone and on the server on 2026-12-26, but not tried there by the developer.
- Connecting Health Connect from its step: it was already connected on the emulator. The step uses the same function as the Health Connect screen.
- Android's question about notifications, from the reminder step.
- A real AI service, and TalkBack.
- The limits for the BMI come from studies that name them as those used in Vietnam. The guideline of the Ministry of Health itself was not read.
