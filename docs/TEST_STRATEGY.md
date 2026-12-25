# Test Strategy

Status: in use. The tables say what exists and what is missing, checked on 2026-12-25. On a real phone, only installing, starting and one sign-in with a real Google account up to the new-profile screen were checked ([DEVICE_COMPATIBILITY.md](DEVICE_COMPATIBILITY.md)). Photo upload over the internet and two people on two phones have not been tested.

## Levels

| Level | Covers now | Missing | Where | Runs |
|---|---|---|---|---|
| Domain | Duration, distance, pace, recorder, recurrence, text and age rules; property tests | Goals, with F14 | `crates/domain`, `cargo test` | CI |
| Phone core | SQLite, migrations, recovery, import, sessions, unsent posts, saved pictures, account deletion, log content. The server is a small stand-in | | `crates/mobile-core/tests` | CI |
| App shell | Channels, picture address, run recovery, opening the core for services | The commands themselves inside a WebView | `apps/mobile/src-tauri/src` | CI |
| API | Every route, access matrix, limits, uploads, jobs, deletion log, content of request logs. Real PostgreSQL and MinIO in Docker | A real backup and restore. The photo storage used in production, Versity S3 Gateway | `services/api/tests` | CI |
| Contracts | Generated TypeScript types match. Unknown fields are refused, and answers hold no health or route field | OpenAPI is not generated | `export-types --check`, `matrix.rs`, `posts.rs` | CI |
| Frontend | Screens, forms, states, translations, contrast, with real components and an invented core in jsdom | Layout, 320 dp, 200% text, TalkBack | Vitest, `svelte-check` | CI |
| Android app | Back after the app was left and opened again. Color of the status bar signs after a change of theme | Everything else of the activity | Instrumented tests in `gen/android/app`, on an emulator without a signed-in account | By hand |
| Android plugin | Keystore, pictures, picker and camera, Google sheet with an invented answer, alarms, health reader, recording service | Android versions other than the emulator's for the Phase 1 parts | Instrumented tests in `plugins/android-platform` | By hand on an emulator. CI runs only Android Lint |
| Real sign-in service | Sign-in, renewal, sign-out, erasing a user, with a stand-in for Google | Google itself. One sign-in was done by hand on a phone | `real_sign_in.rs`, `real_sign_in_service.rs`; ignored by default, need `services/dev/up.sh` | By hand |
| Physical | One sign-in with Google on one phone | The rest of Phase 1, GPS, battery, watch sync, manufacturer behavior | Written protocol | Phases 3, 4 and 5 |

An emulator can show correct logic. It cannot show battery use, real GPS quality or manufacturer power management.

## Private data in logs

Required by 002 (NFR-001, SC-006), 003 (NFR-004), 004 (NFR-001), 005 (NFR-002) and 006 (FR-024).

| Part | Automatic check | State |
|---|---|---|
| Phone core | `crates/mobile-core/tests/redaction.rs` searches the log of a whole visit for tokens, nonce, names, birth date, texts and codes | In CI |
| API, request lines | `services/api/tests/logs.rs` checks that nine requests log the route and not the IDs in it | In CI |
| API, a whole visit | Search for the email address, names, caption, comment, report details, invite code, links, tokens and IDs, during profile creation, posting, commenting, blocking, deletion, failures and jobs | `services/api/tests/log_of_a_visit.rs`, in CI. It failed as intended with two planted leaks. Log level info only |
| Sign-in service | `real_sign_in_service.rs` searches its tables after a deletion | By hand only. Fails unless the audit table is turned off, see [PRODUCTION_SERVER.md](PRODUCTION_SERVER.md#sign-in-service). Its container log has no automatic check |
| App shell and Kotlin | None | Missing |

## Authorization matrix

`services/api/tests/matrix.rs` runs every endpoint as the nine viewer types in [SECURITY_MODEL.md](SECURITY_MODEL.md#test-matrix), as a person without a profile and as a person being deleted. It fails if a route has no entry.

## End-to-end scenarios

The scenarios of Phase 1 were run by hand on an emulator with a stand-in for Google. Results are in `specs/002-authentication/validation.md` to `specs/006-privacy-settings/validation.md`.

| # | Scenario | From phase |
|---|---|---|
| E1 | Register and sign in | 1 |
| E2 | Add a friend | 1 |
| E3 | Accept the request | 1 |
| E4 | Publish an optional private photo | 1 |
| E5 | An authorized friend sees it | 1 |
| E6 | An unrelated user cannot reach it | 1 |
| E7 | Create a workout schedule | 2 |
| E8 | Complete a gym session offline | 2 |
| E9 | Import a Health Connect session | 3 |
| E10 | Repeat the import without duplicates | 3 |
| E11 | Record and finish a GPS run | 4 |
| E12 | Share a sanitized activity summary | 2, extended in 4 |
| E13 | Remove or block a friend, and access ends | 1 |
| E14 | Log out, and sensitive caches are cleared | 1 |

## Checks

`scripts/check-all.sh` runs everything that CI runs, except the Android build and lint. It needs Docker. By hand, run the instrumented tests and the ignored tests named above, and this check of Android-only Rust code, which CI only builds:

```bash
cargo clippy --locked -p fitness-app --target aarch64-linux-android -- -D warnings
```

## CI

GitHub Actions, in `.github/workflows/ci.yml`, for pull requests, `main` and once a week. Jobs run in parallel: Rust checks with the API tests, PostgreSQL and storage; frontend checks; contract comparison; Android debug build with lint and a 16 KB alignment check; dependency audit. Release signing keys stay outside the repository. No job publishes or deploys.

Not there yet: emulator tests, and a release build.

## Definition of done

A feature is done when its approved acceptance scenarios pass, required tests and checks pass, authorization and privacy rules are verified, offline and error states work, the Android build succeeds, documents are updated and known limits are recorded. A test that was not run is reported as not run.
