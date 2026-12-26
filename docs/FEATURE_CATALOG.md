# Feature Catalog

Status: F01 to F20 and two ideas of F21 are built, and their automated tests pass on the development Mac. None is accepted: Phases 2 to 7 were tried only on an emulator with invented data, and the scenarios of Phase 1 too, with a stand-in for Google. On a real phone, only a sign-in with a real Google account up to the new-profile screen was tested. The production server runs Phase 1 since 2026-12-25; nothing later is installed there or on a phone. No task of Phases 1 to 7 is ticked. Results: [Phases 2 to 7](../specs/validation-phases-2-to-7.md). Complexity: S, M, L, XL, explained in [ROADMAP.md](ROADMAP.md#effort).

| ID | Feature | Priority | Depends on | Complexity | Phase | Status |
|---|---|---|---|---|---|---|
| F01 | Authentication and Onboarding | P0 | Phase 0 | M | 1 | Built, not accepted |
| F02 | User Profile | P0 | F01 | S | 1 | Built, not accepted |
| F03 | Friend System | P0 | F01, F02 | M | 1 | Built, not accepted |
| F04 | Private Photo Sharing | P0 | F02, F03 | L | 1 | Built without the activity summary, not accepted |
| F05 | Private Social Feed | P0 | F03, F04 | M | 1 | Built, not accepted |
| F06 | Workout Planner | P0 | F01 | M | 2 | Built, not accepted |
| F07 | Smart Reminders and Notifications | P0 | F06; F03 and F05 for remote notifications | L | 2 | Built without remote notifications, not accepted |
| F08 | Manual Activity Tracking | P0 | F01 | M | 2 | Built, not accepted |
| F09 | Gym Workout Tracker | P0 | F08 | L | 2 | Built, not accepted |
| F10 | Android Health Connect Integration | P0 | F08 | XL | 3 | Built, not accepted |
| F11 | Smartwatch Data Synchronization | P0 | F10 | S, plus device testing | 3 | Built, not accepted |
| F12 | Running GPS Tracker | P0 | F08 | XL | 4 | Built, not accepted |
| F13 | Fitness Analytics | P0 | F08, F09; extended by F10 and F12 | M | 2 | Built, not accepted |
| F14 | Goals and Habit Tracking | P0 | F08, F13 | S | 2 | Built, not accepted |
| F15 | Privacy and Settings | P0 | F01; grows with each feature | M | 1, completed in 5 | Built, not accepted |
| F16 | Fitness Journey | P1 | F04, F08 | M | 6 | Built, not accepted |
| F17 | Home Screen Widget | P1 | F04, F05, F13 | L | 6 | Built, not accepted |
| F18 | Fitness Groups | P1 | F03, F05 | L | 6 | Built, not accepted |
| F19 | Social Challenges | P1 | F14, F18 | M | 6 | Built, not accepted |
| F20 | Fitness Events | P1 | F07, F18 | M | 6 | Built, not accepted |
| F21 | Future Features | P2 | Decided individually | Not sized | 7 | Two ideas built, not accepted. See below |
| F22 | AI Coaching | P2 | F07, F09 | L | 8 | Built, not accepted. Tried only with an invented AI service |
| F23 | UI Redesign | P1 | All screens | M | 9 | Built, not accepted. Tried on an emulator |
| F24 | Administration Website | P1 | F22 | S | 9 | Built, not accepted. Tried in a browser against local services |
| F25 | Personalization and Ready-made Plans | P1 | F06, F09, F22 | M | 10 | Built, not accepted. Tried on an emulator |
| F26 | Companion | P2 | F08, F25 | S | 11 | Built, not accepted. Tried on an emulator |
| F27 | Exercise Pictures | P1 | F09 | S | 11 | Built, not accepted. Tried on an emulator |
| F28 | Women and Men, Simpler Screens | P1 | F25, F27 | S | 12 | Built, not accepted. Tried on an emulator |
| F29 | Companion on the Home Screen, Colors of a Streak | P1 | F17, F26 | S | 13 | Built, not accepted. Tried on an emulator |
| F30 | Calmer Look for Posts | P1 | F04, F23 | S | 14 | Built, not accepted. Tried on an emulator |
| F31 | Workouts That Are Ready | P1 | F09, F25 | M | 15 | Built, not accepted. Tried on an emulator |
| F32 | Guided Workout and Quick Log | P1 | F09, F10, F31 | M | 16 | Built, not accepted. Tried on an emulator |

## Parts that ship across phases

- **F04**: sharing with a group came with F18. **Attaching an activity summary to a photo is not built**, although it belongs to the MVP. It needs new fields on the server, a preview and a consent step. [PRIVACY_MODEL.md](PRIVACY_MODEL.md#sharing-an-activity-summary) holds the rules.
- **F07**: reminders of the plan work without a server. News from friends and groups appears inside the app only. Messages while the app is closed need a Firebase project, which only the owner can provide.
- **F13**: manual, gym, imported and GPS records all count.
- **F15**: completed in Phase 5 with a saved file, restoring it, deleting all fitness records and a list of problems.

## F21 contents

Reasons are in the [design of Phase 7](../specs/phase-7-design.md#decision-for-each-idea). They are recommendations that were followed while the owner was away, and each can be reopened by the owner. The owner did so with the AI fitness assistant, which is now F22, and with virtual pets, which are now F26.

| Idea | Decision |
|---|---|
| Annual recap | Built, on the phone, without sharing |
| Advanced training analytics | A small part built: sets by muscle group, weight lifted, running pace, best 1, 5 and 10 km |
| Advanced widgets, Wear OS app | Later |
| Direct Garmin API, premium themes, subscriptions, public event discovery, real-time group sessions | Not planned |

## Specification folders

`001` to `006` belong to Phases 0 and 1. `007` to `011` are Phase 2, `012` Phase 3 (F10, F11), `013` Phase 4, `014` Phase 5, `015` to `019` Phase 6, `020` Phase 7, `021` Phase 8, `022` and `023` Phase 9, `024` Phase 10, `025` Phase 11. Each phase has one shared design, `specs/phase-<n>-design.md`.
