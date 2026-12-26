# Roadmap

Status: all phases are built. On 2026-12-25 the owner approved Phases 0 and 1, and then asked for all remaining phases, and on 2026-12-26 for AI coaching (Phase 8), a new look (Phase 9) and personalization (Phase 10). The production server runs the API of version 0.9.0. No phase has met its exit condition completely, because each needs real phones or people. [What was tested](../specs/validation-phases-2-to-7.md) says what is missing.

## Phases

| Phase | Delivers | Exit condition |
|---|---|---|
| 0. Foundation and validation | Planning documents, then app scaffold and eight technical spikes | Every spike has a recorded pass, or a decision about its fallback |
| 1. Private social network | F01, F02, F03, F04, F05, first part of F15 | Two test users share a photo; an unrelated user and a blocked user cannot reach it |
| 2. Personal fitness | F08, F09, F06, F07, F13, F14 | A gym session is planned, reminded, recorded and summarized in airplane mode |
| 3. Health integration | F10, F11 | Repeated import creates no duplicates; permissions can be revoked safely |
| 4. Running tracker | F12 | A run with the screen off completes on tested phones and survives interruption |
| 5. Quality and beta | Rest of F15, security, battery, accessibility, Play readiness | [Definition of done](TEST_STRATEGY.md#definition-of-done) met for every P0 feature |
| 6. Social engagement | F16 to F20 | Chosen from beta feedback |
| 7. Expansion | F21 | Individual decisions |
| 8. AI coaching | F22 | The owner has made a plan and had workouts reviewed with a real AI service |
| 9. UI redesign and administration website | F23, F24 | The owner has used the new look on their phone and accepts it, and has set up the AI on the website |
| 10. Personalization | F25 | The owner has gone through the steps on their phone and trained with a plan from them |
| 11. Companion and exercise pictures | F26, F27 | The owner has seen the animal grow on their phone, and accepts the pictures |
| 12. Women and men, simpler screens | F28 | The owner finds their way on their phone, and accepts the pictures |
| 13. Companion on the home screen | F29 | The owner has the widget on their phone and has seen it change its color |
| 14. Calmer look for posts | F30 | The owner has written a post on their phone and finds the look good |
| 15. Workouts that are ready | F31 | The owner has started a suggested workout on their phone, after changing it to their wishes |
| 16. Guided workout and quick log | F32 | The owner has trained with the guided workout on their phone, with the screen locked during a rest, and has written down one workout afterwards |

| Phase | Built | Missing for the exit condition |
|---|---|---|
| 0 | Yes | An outdoor run, an older Health Connect version, a hosted CI run |
| 1 | Yes, in production | Two people on two phones, a photo upload over the internet |
| 2 | Yes | The airplane-mode scenario passed on an emulator, not on a phone |
| 3 | Yes | A real watch. Repeated imports and withdrawn permissions were tested automatically |
| 4 | Yes | A run outdoors with the screen off, and battery use |
| 5 | Yes | TalkBack, Android 9 to 13, legal texts, a release key, the Google Play account. The activity summary of F04 is not built |
| 6 | Yes, before any beta feedback, because the owner asked for it | A group of real people |
| 7 | Two ideas | The owner's view of the decisions |
| 8 | Yes, in the repository | A real AI service, which needs the owner's own key. A phone. A lawyer's view of the transfer |

Phase 2 starts with F08 because F09, F13 and F14 read the activity records it defines.

## Dependency order

```mermaid
graph LR
  P0[Phase 0 spikes] --> F01 --> F02 --> F03 --> F04 --> F05
  F01 --> F08 --> F09 --> F13 --> F14
  F01 --> F06 --> F07
  F08 --> F10 --> F11
  F08 --> F12
  F10 --> F13
  F12 --> F13
  F05 --> F07
  F03 --> F18 --> F19
  F18 --> F20
  F04 --> F16
  F05 --> F17
```

After F01, the social track (F02 to F05) and the fitness track (F06, F08 onward) do not depend on each other. The numbered phase order is kept so that one track is reviewable at a time.

## Milestones

| Milestone | Evidence |
|---|---|
| M0 Plan approved | Product owner approves these documents and ratifies the constitution |
| M1 Architecture confirmed | Spike results in `specs/001-project-foundation/research.md`, decision records marked accepted or replaced |
| M2 Private photo slice | Phase 1 authorization matrix passes. It passed locally on 2026-12-25 |
| M3 Offline fitness | Phase 2 airplane-mode scenario passes on a phone. It passed on an emulator on 2026-12-25 |
| M4 Health data | Idempotent import test passes with synthetic records. It passed locally on 2026-12-26 |
| M5 GPS | Recorded device runs, with battery measurements |
| M6 Beta candidate | Release checklist complete |

## Effort

Sizes compare features with each other. The time shown is the estimate made before building, of how long Claude Code needs to write the code, tests and documents, including one revision pass, estimated from expected output volume (S about 40,000 tokens, M 100,000, L 200,000, XL 350,000).

| Phase | Sizes | Writing time |
|---|---|---|
| 0, after approval | 8 spikes and scaffold, about L | about 25 minutes |
| 1 | F01 M, F02 S, F03 M, F04 L, F05 M, F15 M | about 1 hour 15 minutes |
| 2 | F06 M, F07 L, F08 M, F09 L, F13 M, F14 S | about 1 hour 30 minutes |
| 3 | F10 XL, F11 S | about 45 minutes |
| 4 | F12 XL | about 40 minutes |
| 5 | Hardening, about L | about 25 minutes |
| 6 | F16 M, F17 L, F18 L, F19 M, F20 M | about 1 hour 25 minutes |

These are not delivery dates. Build, emulator and test run times are not included. For scale: the first Android build took about 3 minutes, and all local checks take about 1 minute. The schedule will mostly be set by work that needs people: reviewing each specification, running on physical phones and watches, outdoor GPS runs, Google Play review, and legal review of the privacy policy.

## Risks

Likelihood and impact are judgments, not measurements.

| # | Risk | Likelihood | Impact | Response |
|---|---|---|---|---|
| R1 | Health Connect differs by Android version and by what each watch app writes | High | High | Spike S5, capability checks at run time, partial metrics everywhere, matrix of verified devices |
| R2 | A phone maker's battery manager stops GPS recording | High | High | Spike S6 on physical phones, samples saved as they arrive, recovery screen, per-brand guidance |
| R3 | The WebView or activity is destroyed during a run | High | High | The Android service owns recording and calls Rust directly; the UI only observes |
| R4 | Recording cannot restart by itself after the process is killed, because Android blocks location services started from the background | Medium | High | Save state, notify the user, resume when they open the app, mark the gap and never invent distance |
| R5 | GPS drains the battery | Medium | Medium | Measure in S6 and Phase 4, tune sampling, stop updates while paused |
| R6 | A Rust crate fails on Android or on 16 KB memory pages. S1 and S4 passed | Low | High | Spikes S1 and S4, NDK 28 or newer, automated alignment check |
| R7 | Tauri 3 is in alpha, so Tauri 2 will need a migration later | Medium | Medium | Stay on stable 2.x, keep Tauri types out of domain crates |
| R8 | Type-binding tool for Tauri 2 is still a release candidate. Avoided by using `ts-rs` | Low | Low | Generate types only, with a thin wrapper; compare in S2 |
| R9 | A private photo reaches the wrong person | Low | Very high | One authorization function, four-role tests on each endpoint, 60-second media links |
| R10 | Imported and recorded sessions overlap and inflate totals | High | Medium | Stable external IDs, overlap rule, user can undo a merge |
| R11 | Reminders arrive late because exact alarms are avoided | High | Low | Set expectations in the UI. S7 led to a second alarm that works in deep sleep |
| R12 | Google Play rejects or delays the release over health, location, foreground service or user content rules | Medium | High | Declarations drafted in Phase 1, demo videos, in-app and web deletion, report and block, moderation owner |
| R13 | Widgets refresh later than users expect | High | Low | The widget names weekday and date, never "today", because its text can be an hour old |
| R14 | The self-run sign-in service needs updates and correct settings, and a mistake locks everyone out or keeps personal data | Medium | High | Pinned version, settings listed in [PRODUCTION_SERVER.md](PRODUCTION_SERVER.md#sign-in-service), a test against the real service |
| R17 | The single home server loses power, internet or its disk, taking the API offline or losing social data | Medium | High | Copy backups to another place, restart after power loss, confirm before outside testers join |
| R18 | Android recreates the screen and the app loses its window, as found in S1 | Low | High | Fixed with one window per screen; repeat the test after each Tauri update |
| R19 | The interface fails on phones with an old WebView | Medium | Medium | Update message since Phase 0; test an Android 9 phone |
| R15 | A phone is lost with all fitness history | Medium | High | A person can save a file and restore it since Phase 5. Whoever never saves one still loses everything; the screen says so |
| R16 | 15 P0 features are a large MVP for a small team | High | High | Each phase is usable alone; a social-only or fitness-only beta remains possible |
| R20 | The AI gives bad advice, costs too much, or its service keeps health data | Medium | High | Fixed limits for every number, no change without a tap, a daily limit for each person, an agreement for each service, a switch that turns it off for everyone |

## Open decisions

These need the product owner. Work proceeds on the recommendation where it can be changed later.

| # | Decision | Recommendation | Needed before |
|---|---|---|---|
| D1 | Install the missing tools, initialize Spec Kit and create a git repository | Approved by the owner on 2026-12-25 and done. See [quickstart.md](../specs/001-project-foundation/quickstart.md) | Done |
| D2 | Oldest supported Android version | Approved 2026-12-25: Android 9 (API 28), the oldest that can run Health Connect; target API 37 | Done |
| D3 | Permanent Android application ID | Approved 2026-12-25: `vn.fluxion.fitnesscircle`. It cannot change after the first Play release | Done |
| D4 | Phones and watches available for testing | An OPPO Find X8 is connected since 2026-12-25; no watch yet. At least one Samsung or Xiaomi phone and one watch, since emulators cannot prove battery behavior | Phase 4; S5 and S6 are complete only on emulators |
| D5 | Hosting | Owner chose their own Mac mini for production on 2026-12-25. Decided the same day: sign-in with Google only, through a self-run copy of Supabase Auth, and photo storage, both on that Mac mini. API, PostgreSQL, sign-in and photo storage run there ([PRODUCTION_SERVER.md](PRODUCTION_SERVER.md)) | Done |
| D6 | Route display | Built as recommended: the shape of the route without map tiles, so no location reaches a map provider. The owner has not confirmed it separately | Before testers join |
| D7 | Reminder timing | Built as recommended: inexact alarms, with no special permission. S7 measured delays of up to about 8 minutes in deep sleep; the trials later showed 1.5 to 3 minutes | Before testers join |
| D8 | Backup of personal fitness records | Built: no automatic backup. A person saves a file and can restore it. The file is not encrypted, and the screen says so | Before testers join |
| D9 | Extra encryption of the local database | **Built without it, against the earlier recommendation.** A lost key would destroy the only copy of all records, while Android already encrypts its storage. Adding it later needs a conversion of existing data, so it is best decided before anyone keeps real records | Before testers join |
| D10 | Who reviews reported content, and how fast | Name one person before anyone outside the team joins | Phase 1 release to testers |
| D11 | Confirming users are adults | Built as recommended: self-declared date of birth check at sign-up, storing only the confirmation. The owner has not confirmed it separately | Phase 1 release to testers |
| D12 | Countries for the beta | Name them, so that a lawyer can review health-data and privacy obligations. This has not been researched | Phase 5 |
| D13 | What happens after a server backup is restored, because blocks, removed friends, narrowed audiences and left groups since the backup are lost | Set every post to "Only me", and since Phase 6 also delete all members of groups except owners, all challenges, events and notifications, before the API starts. Then tell people to check their friends and blocks. This does not protect new posts from a friend whose removal was lost. The alternative, a list of blocks outside the database, would record who blocked whom | Phase 1 release to testers |
| D14 | May the widget show the newest photo of a friend | No. The home screen can be seen by others | Any time |
| D15 | May a number shared in a challenge include workouts from a watch | No. It would send data from Health Connect to the server, which needs a check of Google's policy and legal review | Any time |
| D16 | Notifications while the app is closed | Needs a Firebase project of the owner. Without it, news appears only inside the app | Any time |
| D17 | Which AI service the coach uses, and who may use it | Google or Anthropic with a paid plan and a spending limit there. Only the owner until a lawyer has seen the transfer of height, weight and workouts | Before testers join |
