# Feature Catalog

Status: the Phase 1 features are built and their automated tests pass locally. They run on the production server since 2026-12-25. They are not accepted: the end-to-end scenarios were run only on an emulator with a stand-in for Google. On a real phone, only a sign-in with a real Google account up to the new-profile screen was tested. No Phase 1 task is ticked. "Phase 0 trial only" means that test screens or tests of a technical trial exist, without the feature. Complexity: S, M, L, XL, explained in [ROADMAP.md](ROADMAP.md#effort).

| ID | Feature | Priority | Depends on | Complexity | Phase | Status |
|---|---|---|---|---|---|---|
| F01 | Authentication and Onboarding | P0 | Phase 0 | M | 1 | Built, not accepted |
| F02 | User Profile | P0 | F01 | S | 1 | Built, not accepted |
| F03 | Friend System | P0 | F01, F02 | M | 1 | Built, not accepted |
| F04 | Private Photo Sharing | P0 | F02, F03 | L | 1 | Built, not accepted |
| F05 | Private Social Feed | P0 | F03, F04 | M | 1 | Built, not accepted |
| F06 | Workout Planner | P0 | F01 | M | 2 | Not started |
| F07 | Smart Reminders and Notifications | P0 | F06; F03 and F05 for remote notifications | L | 2 | Phase 0 trial only |
| F08 | Manual Activity Tracking | P0 | F01 | M | 2 | Phase 0 trial only |
| F09 | Gym Workout Tracker | P0 | F08 | L | 2 | Not started |
| F10 | Android Health Connect Integration | P0 | F08 | XL | 3 | Phase 0 trial only |
| F11 | Smartwatch Data Synchronization | P0 | F10 | S, plus device testing | 3 | Not started |
| F12 | Running GPS Tracker | P0 | F08 | XL | 4 | Phase 0 trial only |
| F13 | Fitness Analytics | P0 | F08, F09; extended by F10 and F12 | M | 2 | Not started |
| F14 | Goals and Habit Tracking | P0 | F08, F13 | S | 2 | Not started |
| F15 | Privacy and Settings | P0 | F01; grows with each feature | M | 1, completed in 5 | Phase 1 part built, not accepted |
| F16 | Fitness Journey | P1 | F04, F08 | M | 6 | Not started |
| F17 | Home Screen Widget | P1 | F04, F05, F13 | L | 6 | Not started |
| F18 | Fitness Groups | P1 | F03, F05 | L | 6 | Not started |
| F19 | Social Challenges | P1 | F14, F18 | M | 6 | Not started |
| F20 | Fitness Events | P1 | F07, F18 | M | 6 | Not started |
| F21 | Future Features | P2 | Decided individually | Not sized | 7 | Not started |

## Parts that ship across phases

- **F04**: `SELECTED_GROUP` visibility is rejected by the server until F18. Attaching an activity summary becomes possible once F08 exists.
- **F07**: local reminders come first and need no server. Friend and social notifications need Firebase Cloud Messaging.
- **F13**: Phase 2 covers manual and gym data. Imported data joins in Phase 3 and running data in Phase 4.
- **F15**: Phase 1 delivers post and profile privacy, blocked users, language, theme, content deletion and account deletion. Health Connect controls arrive with F10. Export is completed in Phase 5.

## F21 contents

Wear OS app, direct Garmin API, advanced training analytics, AI fitness assistant, virtual pets, annual recap, advanced widgets, premium themes, subscriptions, public event discovery and real-time group sessions. Each needs its own decision.

## Planned specification folders

Written: `001-project-foundation`, `002-authentication`, `003-friend-system` (with F02), `004-private-photo-sharing`, `005-private-social-feed` and `006-privacy-settings`, with the [shared design](../specs/phase-1-design.md) of Phase 1. The rest are created when their phase begins: `007-activity-tracking`, `008-gym-tracker`, `009-workout-planner`, `010-reminders`, `011-goals-analytics`, `012-health-connect` (with F11), `013-running-tracker`, `014-beta-readiness`.
