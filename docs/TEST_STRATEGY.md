# Test Strategy

Status: proposed. No tests exist yet.

## Levels

| Level | Covers | Tool | Runs |
|---|---|---|---|
| Domain | Duration, distance, pace, goals, recurrence, overlap, friendship states, visibility | `cargo test`, with property tests for calculations | Every change |
| Storage | SQLite schema, migrations, recovery | `cargo test` with temporary databases | Every change |
| API | Endpoints, authorization matrix, migrations, uploads, deletion | `cargo test` with a real PostgreSQL in Docker | Every change |
| Contracts | Generated types match; no health or route field in the API schema | CI comparison | Every change |
| Frontend | Components, forms, states, translations | Vitest, Svelte checks | Every change |
| Android plugin | Kotlin adapters, permission results | JUnit, Android Lint | Every change |
| On device | Health Connect, picker, camera, alarms, service lifecycle, process loss | Instrumented tests on an emulator | Before merging native changes |
| Physical | GPS, battery, watch sync, manufacturer behavior | Written protocol | Phases 0, 3, 4 and 5 |

An emulator can show correct logic. It cannot show battery use, real GPS quality or manufacturer power management.

## Authorization matrix

Every social endpoint runs against the nine viewer types in [SECURITY_MODEL.md](SECURITY_MODEL.md#test-matrix). A test lists all API routes and fails if a route has no matrix entry.

## End-to-end scenarios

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

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm check && pnpm lint && pnpm test && pnpm build
```

Android-only Rust code is also checked with Clippy for `aarch64-linux-android`.

## CI plan

GitHub Actions, once a GitHub repository exists. Jobs run in parallel: Rust checks; frontend checks; API tests with PostgreSQL; contract comparison; Android debug build with lint and a 16 KB alignment check; dependency audit. Emulator tests run for native changes and nightly. Release signing keys stay outside the repository. No job publishes or deploys.

## Definition of done

A feature is done when its approved acceptance scenarios pass, required tests and checks pass, authorization and privacy rules are verified, offline and error states work, the Android build succeeds, documents are updated and known limits are recorded. A test that was not run is reported as not run.
