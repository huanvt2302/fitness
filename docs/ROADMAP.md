# Roadmap

Status: draft for approval, 2026-12-25.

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
| M2 Private photo slice | Phase 1 authorization matrix passes |
| M3 Offline fitness | Phase 2 airplane-mode scenario passes on a phone |
| M4 Health data | Idempotent import test passes with synthetic records |
| M5 GPS | Recorded device runs, with battery measurements |
| M6 Beta candidate | Release checklist complete |

## Effort

Sizes compare features with each other. The time shown is how long Claude Code needs to write the code, tests and documents, including one revision pass, estimated from expected output volume (S about 40,000 tokens, M 100,000, L 200,000, XL 350,000).

| Phase | Sizes | Writing time |
|---|---|---|
| 0, after approval | 8 spikes and scaffold, about L | about 25 minutes |
| 1 | F01 M, F02 S, F03 M, F04 L, F05 M, F15 M | about 1 hour 15 minutes |
| 2 | F06 M, F07 L, F08 M, F09 L, F13 M, F14 S | about 1 hour 30 minutes |
| 3 | F10 XL, F11 S | about 45 minutes |
| 4 | F12 XL | about 40 minutes |
| 5 | Hardening, about L | about 25 minutes |
| 6 | F16 M, F17 L, F18 L, F19 M, F20 M | about 1 hour 25 minutes |

These are not delivery dates. Build, emulator and test run times are not included because nothing has been built on this machine yet; Phase 0 measures them. The schedule will mostly be set by work that needs people: reviewing each specification, running on physical phones and watches, outdoor GPS runs, Google Play review, and legal review of the privacy policy.

## Risks

Likelihood and impact are judgments, not measurements.

| # | Risk | Likelihood | Impact | Response |
|---|---|---|---|---|
| R1 | Health Connect differs by Android version and by what each watch app writes | High | High | Spike S5, capability checks at run time, partial metrics everywhere, matrix of verified devices |
| R2 | A phone maker's battery manager stops GPS recording | High | High | Spike S6 on physical phones, samples saved as they arrive, recovery screen, per-brand guidance |
| R3 | The WebView or activity is destroyed during a run | High | High | The Android service owns recording and calls Rust directly; the UI only observes |
| R4 | Recording cannot restart by itself after the process is killed, because Android blocks location services started from the background | Medium | High | Save state, notify the user, resume when they open the app, mark the gap and never invent distance |
| R5 | GPS drains the battery | Medium | Medium | Measure in S6 and Phase 4, tune sampling, stop updates while paused |
| R6 | A Rust crate fails on Android or on 16 KB memory pages | Medium | High | Spikes S1 and S4, NDK 28 or newer, automated alignment check |
| R7 | Tauri 3 is in alpha, so Tauri 2 will need a migration later | Medium | Medium | Stay on stable 2.x, keep Tauri types out of domain crates |
| R8 | Type-binding tool for Tauri 2 is still a release candidate | Medium | Low | Generate types only, with a thin wrapper; compare in S2 |
| R9 | A private photo reaches the wrong person | Low | Very high | One authorization function, four-role tests on each endpoint, 60-second media links |
| R10 | Imported and recorded sessions overlap and inflate totals | High | Medium | Stable external IDs, overlap rule, user can undo a merge |
| R11 | Reminders arrive late because exact alarms are avoided | High | Low | Set expectations in the UI, measure in S7 |
| R12 | Google Play rejects or delays the release over health, location, foreground service or user content rules | Medium | High | Declarations drafted in Phase 1, demo videos, in-app and web deletion, report and block, moderation owner |
| R13 | Widgets refresh later than users expect | High | Low | P1 only; describe refresh as periodic |
| R14 | Free hosting limits interrupt a beta (free Supabase projects pause after a week of low activity) | Medium | Medium | Local stack for development, decide on a paid plan before the beta |
| R17 | The single home server loses power, internet or its disk, taking the API offline or losing social data | Medium | High | Copy backups to another place, restart after power loss, confirm before outside testers join |
| R15 | A phone is lost with all fitness history | Medium | High | Export in F15, decide on encrypted backup (D8) |
| R16 | 15 P0 features are a large MVP for a small team | High | High | Each phase is usable alone; a social-only or fitness-only beta remains possible |

## Open decisions

These need the product owner. Work proceeds on the recommendation where it can be changed later.

| # | Decision | Recommendation | Needed before |
|---|---|---|---|
| D1 | Install the missing tools, initialize Spec Kit and create a git repository | Approved by the owner on 2026-12-25 and done. See [quickstart.md](../specs/001-project-foundation/quickstart.md) | Done |
| D2 | Oldest supported Android version | Android 9 (API 28), the oldest that can run Health Connect; target API 37 | Phase 0 implementation |
| D3 | Permanent Android application ID | Owner provided the domain fluxion.vn on 2026-12-25. Proposed ID: `vn.fluxion.fitnesscircle`. It cannot change after the first Play release | Phase 0 implementation |
| D4 | Phones and watches available for testing | At least one Samsung or Xiaomi phone and one watch, since emulators cannot prove battery behavior | Spikes S5 and S6 |
| D5 | Hosting | Owner chose their own Mac mini for production on 2026-12-25. API and PostgreSQL run there ([PRODUCTION_SERVER.md](PRODUCTION_SERVER.md)). Still open: sign-in (Supabase Auth proposed) and photo storage (Cloudflare R2 proposed) | Phase 1 |
| D6 | Route display | Draw the route shape without map tiles. Tiles would send users' locations to a map provider and may cost money | Phase 4 |
| D7 | Reminder timing | Inexact alarms with a window of about 10 minutes, with no special permission | Phase 2 |
| D8 | Backup of personal fitness records | None in the MVP, with export available; consider user-held-key backup later | Phase 2 |
| D9 | Extra encryption of the local database | Rely on Android storage encryption and app isolation first; add SQLCipher if S4 shows acceptable cost | Phase 2 |
| D10 | Who reviews reported content, and how fast | Name one person before anyone outside the team joins | Phase 1 release to testers |
| D11 | Confirming users are adults | Self-declared date of birth check at sign-up, storing only the confirmation | Phase 1 |
| D12 | Countries for the beta | Name them, so that a lawyer can review health-data and privacy obligations. This has not been researched | Phase 5 |
