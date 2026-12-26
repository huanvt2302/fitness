# Implementation Plan: Personalization

**Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

| Question | Decision | Why |
|---|---|---|
| Where values live | One row `personal_profile` replaces `coach_profile` | One truth for ready-made plans and the AI coach |
| Age | The year of birth is stored | The age stays right next year, and a date of birth is not needed |
| BMI limits | 18.5 / 23 / 25 | The limits for Asian adults (WHO 2000), which studies name as those of Vietnam's Ministry of Health |
| Ready-made plans | Five patterns in `domain::personal`, filled for equipment, minutes and target muscles | Works offline, and each combination can be tested |
| Saving a plan | The same command as for a plan of the AI | Same limits, one active plan, and the coach can review its workouts |
| Steps | Each step is a screen on the router's stack | Android's back gesture leads to the step before |
| Navigation | Training, AI coach, Feed, Profile. Friends open from the feed and the profile | Training first; five places do not fit on 320 px |
| Muscles for the AI | An optional field of the request | An older app still works with the new server. The server has to be updated before the phone |

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | The interface only shows and sends |
| III Privacy | Pass | On the phone only; everything optional; the sending screen lists each value |
| IX Modular monolith | Pass | One module in `domain`, one in `mobile-core` |

No new dependency and no new Android permission.
