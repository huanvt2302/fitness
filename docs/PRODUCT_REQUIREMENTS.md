# FitnessCircle: Product Requirements

Status: draft for approval, 2026-12-25. This is the overview. Detailed requirements live in `specs/`, one folder per feature, and take precedence once approved.

## Vision

A private Android app that helps adults keep an active lifestyle, record their activity, and share selected moments with close friends when they want to.

## Who it is for

| Audience | Main need |
|---|---|
| Gym users | Log sets quickly, offline, and see progress |
| Runners, walkers and cyclists | Record a run on the phone, or import from a watch |
| Students and young adults building a habit | Plan a realistic week and get useful reminders |
| Small groups of friends | Share photos and achievements without a public audience |

The beta is for people aged 18 and over. Supporting minors needs its own approved safety plan.

## What users can do in the MVP

1. Plan workouts and rest days, and receive reminders without internet.
2. Record workouts manually, set by set in the gym, or by GPS for runs.
3. Import supported exercise sessions, steps, distance and heart rate from Health Connect.
4. See daily, weekly and monthly summaries and compare them with their own goals.
5. Add friends, keep a close-friends list, block and report.
6. Publish a photo to only themselves, friends or close friends, with or without an activity summary. **The summary is not built yet.**
7. Export their data, delete health records, delete content and delete their account.

## Rules that shape every feature

- Sharing a photo and tracking an activity never depend on each other.
- No check-in, gym photo, location proof or attendance verification exists.
- Finishing a workout never creates a post.
- Nothing from a health record or route is attached to a post automatically.
- New posts are visible only to their author until the author picks another audience.
- Refusing a permission disables only the function that needs it.
- Rest days carry no penalty, and goals can be paused or changed without losing history.

## Scope

| In the MVP (P0) | After the MVP (P1) | Later (P2) |
|---|---|---|
| F01 to F15 | F16 to F20 | F21, F22, F23, F24, F25, F26, F27, F28, F29, F30, F31, F32 |

Not planned: iOS, desktop, a public web app, a Wear OS app, public discovery, popularity rankings, algorithmic recommendations, advertising, payments and subscriptions, live group sessions, a direct connection to Garmin. The reasons for the last two are in the [design of Phase 7](../specs/phase-7-design.md#decision-for-each-idea).

## Quality requirements

- **Offline**: planning, recording and reviewing personal activity work without a connection.
- **Privacy**: raw health measurements and routes never leave the device. See [PRIVACY_MODEL.md](PRIVACY_MODEL.md).
- **Security**: the server authorizes every social read and write. See [SECURITY_MODEL.md](SECURITY_MODEL.md).
- **Accessibility**: labels, text scaling, contrast, touch targets and TalkBack are part of each feature's acceptance.
- **Languages**: English and Vietnamese, with light and dark themes.
- **Performance**: startup, memory, battery and APK size targets are set from measurements in Phase 0. No figure is promised before then.

## Known consequence to accept or change

Personal fitness records are stored only on the phone. A user who loses or resets the phone loses that history unless they saved a file with it, which the app can restore. This follows from the local-by-default rule. The file is made by hand and is not encrypted. The decisions are D8 and D9 in [ROADMAP.md](ROADMAP.md#open-decisions).

## How we will judge the MVP

- All P0 acceptance scenarios and the 14 end-to-end scenarios in [TEST_STRATEGY.md](TEST_STRATEGY.md) pass.
- No unauthorized access is found by the authorization test matrix.
- Importing the same Health Connect data twice creates no duplicate session.
- A GPS run recorded with the screen off completes on every device listed as verified.
- Beta targets for retention and satisfaction are not set. They need a baseline from the first beta group.
