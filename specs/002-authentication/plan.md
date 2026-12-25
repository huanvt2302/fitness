# Implementation Plan: Authentication and Onboarding

**Branch**: `002-phase-1-private-social` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

## Summary

Kotlin asks Android for a Google identity token. The mobile core exchanges it at the sign-in service and keeps the session. The API checks each token and stores the profile. The interface shows one button, one form and the errors, and decides nothing. Decisions, routes, error names and file owners are in the [shared design](../phase-1-design.md) and are not repeated here.

## Technical Context

**Language/Version**: as in [001-project-foundation](../001-project-foundation/plan.md)

**New dependencies**, each checked for version, license and Android support in T001 or T011:

| Dependency | Where | Reason |
|---|---|---|
| `reqwest` | `crates/mobile-core` | The one HTTP client of the phone, set up as the design describes under "Phone core" |
| Android Credential Manager with its Google Play services part, and Google's identity token type | `plugins/android-platform` | The only supported way to ask Android for a Google identity token |

**Storage**: one SQLite file per account, the `active-account` file, the Android secret store, and the `profiles` table. No migration beyond the two `0002` files

**Testing**: `cargo test`, PostgreSQL in a container, Vitest, instrumented Android tests, the local services in `services/dev/`

**Constraints**: offline start, one session renewal at a time, no secret in logs or in the interface

**Scale/Scope**: three screens or dialogs (welcome, new profile, sign-out), two API routes, three new commands

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Text and age rules are called from `crates/domain/src/social.rs`. The interface only shows the field and reason it receives |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | Kotlin shows Google's sheet, returns the token and clears the remembered choice. The nonce, the exchange and the session are Rust |
| IV Privacy-first | Pass | The birth date stays on the phone. Requests never print their values |
| V Offline-first | Pass | A stored session opens local records without a connection |
| VI Explicit authorization | Pass | `/me` takes the account from the token, never from the request. Both routes are in the shared access matrix |
| VII Testable logic | Pass | Clock, secret storage, Google and service address are passed in |
| VIII Minimal dependencies | Pass | The two above, each with a reason |
| IX Modular monolith | Pass | Two routes in the existing API |
| X Approval first | Exception | See [Complexity Tracking](#complexity-tracking) |

## How the shared design is used

| Need | Part of the [shared design](../phase-1-design.md) |
|---|---|
| Google only, service, moving old records, draft terms | P1, P2, P12, P15 |
| `POST /me`, `GET /me`, token rules, limits | "API", R6, R8, R9, R15 |
| Calls to the sign-in service and its errors | "Sign-in protocol", R1, R2 |
| Accounts, session, HTTP client, sign-out | "Phone core", R3, R4, R5, R7, R29 |
| Signed-out screens | "Screens" |

### States

`SessionState` in `crates/contracts/src/lib.rs` decides which screens open.

| State | Screens | Reached when |
|---|---|---|
| `SIGNED_OUT` | Welcome | No stored session, sign-out, a session refused by the service, or an account being deleted |
| `NEEDS_PROFILE` | New profile, with sign-out | `GET /me` answered 404 |
| `SIGNED_IN` | The four tabs | A profile is known, or a stored session exists and the server cannot be asked |

### Commands

| Command | Request | Answer |
|---|---|---|
| `auth_sign_in_google` | none | `SessionState`, or `null` when the person closed Google's sheet |
| `auth_sign_out` | none | none; 409 with field `run`/`unfinished` during a run |
| `profile_create` | `CreateProfileRequest` | `MyProfile` |

`app_status` reports the state. The types are in `crates/contracts/src/social.rs`.

### Choices this plan makes

The design does not settle these two small points.

| Point | Choice |
|---|---|
| `POST /me` with other values when a profile exists | 409 without a field. The app then loads the existing profile |
| Another account signs in during an unfinished run | The same answer as for sign-out: 409 with field `run`/`unfinished` |

## Files

```text
services/api/src/auth.rs                        token check
services/api/src/people.rs                      POST /me, GET /me
services/api/tests/people.rs                    profile and access tests
crates/mobile-core/src/api.rs                   HTTP client
crates/mobile-core/src/session.rs               sign-in service, session
crates/mobile-core/src/accounts.rs              open account, move of old records, sign-out
crates/mobile-core/tests/{session,accounts}.rs
plugins/android-platform/android/.../platform/  Google sheet, clearing the choice
plugins/android-platform/src/lib.rs
apps/mobile/src-tauri/src/core.rs               holds the open account, if any
apps/mobile/src-tauri/src/{bridge,jni}.rs       Android services without an account
apps/mobile/src-tauri/src/auth_commands.rs      commands
apps/mobile/src-tauri/{build.rs,capabilities/main.json}
apps/mobile/src/App.svelte                      chooses screens from the state
apps/mobile/src/features/auth/                  Welcome, NewProfile, Terms, SignOut and their tests
apps/mobile/src/lib/i18n/index.ts               text in both languages
```

Contracts, domain rules, migrations and `services/api/tests/common/` are fixed before work starts and are only read here. `people.rs`, `api.rs`, `App.svelte` and the translations are shared with the other Phase 1 features, so changes to them run one at a time.

## Risks

| Risk | Response |
|---|---|
| Moving old records fails halfway and data is lost | Close the database after a WAL checkpoint, rename instead of copying, and test a stop at each step (SC-004) |
| The app is killed between receiving and saving a renewed session. The old one may then be refused | Save before use. Test against the real local service, which decides how long an old token still works |
| `Core::get` opens a fixed account today, and Android services call it | Change `core.rs` and `bridge.rs` together, and run the Phase 0 recording tests again |
| The HTTP client works on the computer but not on Android | Build for Android and call the local service from an emulator before the screens are built |
| Google sign-in behaves differently from the local stand-in | Only SC-010 proves the real path. It is reported as not tested until the owner has provided a client ID |
| The stand-in for Google reaches a release build | Compiled only with `debug_assertions`; a release build is searched for its file name |
| The age check trusts the person and the phone's date | Accepted. Stated in the specification |

## Tests

| Level | What is tested |
|---|---|
| Domain | Exists in `crates/domain/tests/social.rs`: username and age limits, 29 February |
| API | Token: missing, expired, wrong issuer, wrong audience, wrong key. Profile: created, repeated, other values, name taken, two at once, adulthood missing, unknown terms. Both routes signed out, without a profile, with a profile, and being deleted |
| Mobile core | A small fake service in the test. Every refusal in R2 and several unknown answers, offline, slow and failing answers, one renewal for many requests, killed between steps, sign-out online and offline, unfinished run, session ended during a run, two accounts, move of old records |
| Contracts | Generated types match. No birth date in any type sent to the API |
| Interface | Welcome and new profile: closed sheet, not available, offline, repeated tap, wrong field, values kept, focus on the first wrong field. Both languages |
| Android plugin | Result, closed sheet and "not available" are passed on correctly |
| Emulator with the local services | Scenarios E1 and E14 of the [test strategy](../../docs/TEST_STRATEGY.md#end-to-end-scenarios), force-stop at each screen, airplane mode, recording after the interface closes |
| Manual | Real Google sign-in on a phone, TalkBack, 320 dp width with 200% text, keyboard open, rotation, in both languages |

The nine viewers of the social matrix do not change the answer of `/me`, because it never returns another person's data. Both routes still have an entry in `services/api/tests/matrix.rs` (R31).

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification, plan and task list before building | The owner's instruction of 2026-12-25, "implement phase 1", stands in for the separate review. The shared design records it, and the owner can change any part later | Waiting for a review of each document, which would go against that instruction |
