# Implementation Plan: Authentication and Onboarding

**Branch**: `002-authentication` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

## Summary

The mobile core speaks to the sign-in service and keeps the session. The API checks each token and stores the profile. The interface shows forms and errors, and decides nothing. Decisions, routes, error names and file owners are in the [shared design](../phase-1-design.md) and are not repeated here.

## Technical Context

**Language/Version**: as in [001-project-foundation](../001-project-foundation/plan.md)

**New dependency**: `reqwest` in `crates/mobile-core`, set up as the shared design describes under "Phone core". Version, license and Android support are checked in T001

**Storage**: one SQLite file per account, the `active-account` file, the Android secret store, and the `profiles` table. No new migration is needed

**Testing**: `cargo test`, PostgreSQL in a container, Vitest, instrumented Android tests, the local services in `services/dev/`

**Constraints**: offline start, one session renewal at a time, no secret in logs or in the interface

**Scale/Scope**: six screens, two API routes, seven commands

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Text and age rules are called from `crates/domain/src/social.rs`. The interface only shows the field and reason it receives |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | The existing `SecretStore.kt` is enough |
| IV Privacy-first | Pass | The birth date stays on the phone. Requests never print their values |
| V Offline-first | Pass | A stored session opens local records without a connection |
| VI Explicit authorization | Pass | `/me` takes the account from the token, never from the request. Tests are listed below |
| VII Testable logic | Pass | Clock, secret storage and service address are passed in |
| VIII Minimal dependencies | Pass | One HTTP client, needed by all of Phase 1 |
| IX Modular monolith | Pass | Two routes in the existing API |
| X Approval first | Exception | See Complexity Tracking |

## How the Shared Design Is Used

| Need | Section of the [shared design](../phase-1-design.md) |
|---|---|
| Service, codes, moving old records, draft terms | Decisions P1, P2, P12, P15 |
| `POST /me`, `GET /me`, token rules, limits | API |
| Calls to the sign-in service and its errors | Sign-in protocol |
| Accounts, session, HTTP client, sign-out | Phone core |
| Signed-out screens | Screens |

Differences and gaps are the [open points](spec.md#open-points) in the specification. O1 is a contradiction and must be settled before T004. O3, O4, O6 and O10 change the core and must be settled before T007 to T010.

### States

`SessionState` in `crates/contracts/src/lib.rs` decides which screens open.

| State | Screens | Reached when |
|---|---|---|
| `SIGNED_OUT` | Welcome, sign up, sign in, code, forgotten password | No stored session, sign-out, or a session refused by the service |
| `NEEDS_PROFILE` | New profile, with sign-out | The server answered that there is no profile |
| `SIGNED_IN` | The four tabs | A profile is known, or a stored session exists and the server cannot be asked |

### Commands

`auth_sign_up`, `auth_verify_email`, `auth_request_code`, `auth_sign_in`, `auth_reset_password` and `auth_sign_out` are already listed in [IPC_CONTRACTS.md](../../docs/IPC_CONTRACTS.md#commands). `profile_create` is new (O11). `app_status` reports the state. Their types exist in `crates/contracts/src/social.rs`.

## Files

```text
services/api/src/auth.rs                        token check
services/api/src/people.rs                      POST /me, GET /me
services/api/tests/people.rs                    profile and access tests
crates/mobile-core/src/api.rs                   HTTP client
crates/mobile-core/src/session.rs               sign-in service, session
crates/mobile-core/src/accounts.rs              open account, move of old records
crates/mobile-core/tests/{session,accounts}.rs
apps/mobile/src-tauri/src/core.rs               holds the open account, if any
apps/mobile/src-tauri/src/{bridge,jni}.rs       Android services without an account
apps/mobile/src-tauri/src/auth_commands.rs      commands
apps/mobile/src-tauri/{build.rs,capabilities/main.json}
apps/mobile/src/App.svelte                      chooses screens from the state
apps/mobile/src/features/auth/                  screens and their tests
apps/mobile/src/lib/i18n/index.ts               text in both languages
```

Contracts, domain rules, migrations and `services/api/tests/common/` are fixed before work starts and are only read here. `people.rs`, `api.rs`, `App.svelte` and the translations are shared with the other Phase 1 features, so changes to them run one at a time.

## Risks

| Risk | Response |
|---|---|
| Moving old records fails halfway and data is lost | Close the database first, rename instead of copying, and test a stop at each step (SC-004) |
| The app is killed between receiving and saving a renewed session. The old one may then be refused | Save before use. Test against the real local service, which decides how long an old token still works |
| `Core::get` opens a fixed account today, and Android services call it | Change `core.rs` and `bridge.rs` together, and run the Phase 0 recording tests again |
| The HTTP client works on the computer but not on Android | Build for Android and call the local service from an emulator before the screens are built |
| Hosted email limits or settings differ from the local service | Record as not tested until the owner has chosen a service |
| The age check trusts the person and the phone's date | Accepted. Stated in the specification |

## Tests

| Level | What is tested |
|---|---|
| Domain | Exists in `crates/domain/tests/social.rs`: password, code, username and age limits, 29 February |
| API | Token: missing, expired, wrong issuer, wrong audience, wrong key. Profile: created, repeated, name taken, two at once, adulthood missing. `/me` as signed out, without a profile, with a profile, and being deleted |
| Mobile core | A small fake service in the test. Every error in the shared design's table, offline, slow and failing answers, one renewal for many requests, killed between steps, sign-out online and offline, unfinished run, two accounts, move of old records |
| Contracts | Generated types match. No birth date in any type sent to the API |
| Interface | Each form: valid, wrong field, offline, repeated tap, values kept, focus on the first wrong field. Both languages |
| Emulator with the local services | Scenarios E1 and E14 of the [test strategy](../../docs/TEST_STRATEGY.md#end-to-end-scenarios), force-stop at each screen, airplane mode, recording after the interface closes |
| Manual | TalkBack, 320 dp width with 200% text, keyboard open, rotation, in both languages |

The people-based viewers of the social test matrix do not apply to `/me`, because it never returns another person's data. The route list still needs an entry for each `/me` route.

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: this specification, plan and task list were not reviewed by the owner before building | The owner's instruction of 2026-12-25 to implement Phase 1 is taken as approval, as the shared design records | Waiting for a review of each document, which was proposed before the owner gave the instruction |
