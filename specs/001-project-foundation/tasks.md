---
description: "Tasks for project foundation and technical validation"
---

# Tasks: Project Foundation and Technical Validation

**Input**: [Design documents](./)

**Status**: Approved 2026-12-25. Open: T030 (older Health Connect version), T038 (outdoor run on a phone, needs D4), T053 and T054. T050 and T051 were closed without T030 and T038, whose limits are recorded in `research.md`.

**Tests**: Required by the constitution. Test tasks come before the code they cover.

`[P]` marks a task that can run at the same time as others whose dependencies are met, because it touches different files. `[US1]` links a task to its user story. Every task belongs to Phase 0; **Covers** gives the requirement.

## Phase 1: Setup

Needs decisions D1, D2 and D3.

- [X] T001 Confirm the git baseline, Spec Kit setup and unchanged constitution in `.specify/`
  - Priority P1. Depends on: D1. Covers: FR-001.
  - Accepted when: `specify version` works, the `/speckit-` skills are listed, and the constitution has no unreviewed change.
- [X] T002 Install the tools in quickstart section 3 and record versions in `research.md`
  - Priority P1. Depends on: T001. Covers: FR-001.
  - Accepted when: Each command prints the recorded version in a new shell.
- [X] T003 Create `Cargo.toml`, `rust-toolchain.toml`, `pnpm-workspace.yaml` and `.gitignore`, and record each dependency, reason and license in `research.md`
  - Priority P1. Depends on: T002. Covers: FR-001.
  - Accepted when: Lock files are committed and no dependency lacks a reason.
- [X] T004 Create `crates/domain`, `crates/contracts` and `crates/mobile-core` with one passing test each
  - Priority P1. Depends on: T003. Covers: FR-012.
  - Accepted when: `cargo test --workspace` passes, and a check rejects a forbidden dependency in `domain`.

## Phase 2: Foundational

These block the stories.

- [X] T005 [P] Define `IpcError`, `ErrorCode`, `Page` and `AppStatus` in `crates/contracts/src/`
  - Priority P1. Depends on: T004. Covers: FR-002.
  - Accepted when: Serialization tests match `contracts/ipc.md`.
- [X] T006 [P] Define activity, duration, distance and recorder states in `crates/domain/src/`
  - Priority P1. Depends on: T004. Covers: FR-003, FR-008.
  - Accepted when: Unit tests cover valid ranges, missing values and every state change.
- [X] T007 Set up logging with redaction in `crates/mobile-core/src/redact.rs`
  - Priority P1. Depends on: T005. Covers: NFR-001.
  - Accepted when: A test shows that marked sensitive values do not appear in output.

## Phase 3: User Story 1 - Open a working app (P1), spikes S1 and S2

**Independent Test**: install on a clean emulator and open.

- [X] T008 [US1] Scaffold Tauri 2 and Svelte 5 in `apps/mobile/` for Android only
  - Priority P1. Depends on: T005. Covers: FR-001.
  - Accepted when: A development build opens on the emulator.
- [X] T009 [US1] Set capabilities and Content Security Policy in `apps/mobile/src-tauri/`
  - Priority P1. Depends on: T008. Covers: FR-002.
  - Accepted when: Remote navigation and an unlisted command are refused.
- [X] T010 [P] [US1] Write tests for the typed wrapper in `apps/mobile/src/lib/ipc/`
  - Priority P1. Depends on: T008. Covers: FR-002.
  - Accepted when: Tests fail before T011 and cover success, error and channel update.
- [X] T011 [US1] Compare `ts-rs` and `tauri-specta`, then add type generation and the wrapper in `apps/mobile/src/lib/ipc/`
  - Priority P1. Depends on: T010. Covers: FR-002.
  - Accepted when: A changed Rust field breaks the TypeScript check.
- [X] T012 [US1] Implement `app_status` and the first screen in English and Vietnamese in `apps/mobile/src/`
  - Priority P1. Depends on: T011. Covers: FR-002, NFR-004.
  - Accepted when: US1 scenarios 1 and 2 pass, with component tests.
- [X] T013 [US1] Check 16 KB alignment, and record size, memory, startup and build time in `research.md`
  - Priority P1. Depends on: T012. Covers: NFR-002, NFR-003.
  - Accepted when: S1 and S2 have results and decisions.

## Phase 4: User Story 7 - Trust each change (P1)

**Independent Test**: add one deliberate fault of each kind.

- [X] T014 [US7] Define `check`, `lint`, `test` and `build` scripts in `package.json`
  - Priority P1. Depends on: T012. Covers: FR-012.
  - Accepted when: Each works from the repository root.
- [X] T015 [US7] Create `.github/workflows/ci.yml` with separate jobs for Rust, frontend, contracts, dependency audit and Android build
  - Priority P1. Depends on: T014. Covers: FR-012.
  - Accepted when: Every job's commands pass locally. A hosted run needs a GitHub repository.
- [X] T016 [US7] Test every gate with a deliberate fault and record the outcome in `research.md`
  - Priority P1. Depends on: T015. Covers: FR-012.
  - Accepted when: SC-007 is met.

## Phase 5: User Story 2 - Keep records on the phone (P1), spike S4

**Independent Test**: save in airplane mode, force-stop, reopen.

- [X] T017 [US2] Write storage tests in `crates/mobile-core/tests/storage.rs`
  - Priority P1. Depends on: T006. Covers: FR-003, FR-004.
  - Accepted when: Tests fail first and cover migration, account separation and full storage.
- [X] T018 [US2] Add migrations for the Phase 0 tables in `crates/mobile-core/migrations/`
  - Priority P1. Depends on: T017. Covers: FR-003.
  - Accepted when: Schema matches `data-model.md`, and an older test database migrates.
- [X] T019 [US2] Implement the single writer, reader pool and account file selection in `crates/mobile-core/src/storage/`
  - Priority P1. Depends on: T018. Covers: FR-003, FR-004.
  - Accepted when: T017 passes.
- [X] T020 [US2] Add `activity_create` and `activity_list` with a test screen in `apps/mobile/`
  - Priority P1. Depends on: T012, T019. Covers: FR-003.
  - Accepted when: US2 scenario 1 passes on the emulator.
- [X] T021 [US2] Exclude app data from Android backup in the manifest in `apps/mobile/src-tauri/gen/android/`
  - Priority P1. Depends on: T008. Covers: NFR-001.
  - Accepted when: A backup test contains no database.
- [X] T022 [US2] Run S4: 20 forced stops, 100,000 points, and plain against SQLCipher. Record in `research.md`
  - Priority P1. Depends on: T020. Covers: FR-003, FR-013.
  - Accepted when: SC-003 is met and D9 has evidence.

## Phase 6: Native bridge, spike S3

Shared by User Stories 3, 4 and 5.

- [X] T023 Create `plugins/android-platform/` with its permission set and a capability check
  - Priority P1. Depends on: T008. Covers: FR-002.
  - Accepted when: Rust receives a typed value and a typed error.
- [X] T024 Implement Keystore storage in `plugins/android-platform/android/src/main/java/`
  - Priority P1. Depends on: T023. Covers: NFR-001.
  - Accepted when: An instrumented test reads a secret after restart, and the stored file is unreadable text.
- [X] T025 Test permission results during activity recreation, and record S3 in `research.md`
  - Priority P1. Depends on: T024. Covers: FR-005, FR-013.
  - Accepted when: Grant, refusal and permanent refusal each return once.

## Phase 7: User Story 3 - Read permitted health data (P2), spike S5

**Independent Test**: import synthetic records three times.

- [X] T026 [P] [US3] Write import tests in `crates/mobile-core/tests/health_import.rs` with a fake source
  - Priority P2. Depends on: T019. Covers: FR-006.
  - Accepted when: Tests fail first and cover repeat, update, delete, partial data and expired token.
- [X] T027 [P] [US3] Implement availability, permissions and reads in `plugins/android-platform/android/src/main/java/`
  - Priority P2. Depends on: T025. Covers: FR-005.
  - Accepted when: Instrumented tests pass on an emulator.
- [X] T028 [US3] Implement import with its token in one transaction in `crates/mobile-core/src/health.rs`
  - Priority P2. Depends on: T026. Covers: FR-006.
  - Accepted when: T026 passes.
- [X] T029 [US3] Add health commands and the status screen in `apps/mobile/`
  - Priority P2. Depends on: T027, T028. Covers: FR-005.
  - Accepted when: All US3 scenarios pass.
- [ ] T030 [US3] Run S5 on Android 14 or later and one earlier version, and record it in `research.md`
  - Priority P2. Depends on: T029. Covers: FR-013.
  - Accepted when: SC-004 is met.

## Phase 8: User Story 4 - Keep recording with the screen off (P2), spike S6

**Independent Test**: replay a route, then record outdoors on a phone.

- [X] T031 [P] [US4] Write recorder tests in `crates/domain/tests/recorder.rs`
  - Priority P2. Depends on: T006. Covers: FR-008.
  - Accepted when: Tests fail first and cover pause, gap, bad samples and clock change.
- [X] T032 [US4] Implement filtering, distance, duration and gaps in `crates/domain/src/fitness/`
  - Priority P2. Depends on: T031. Covers: FR-008.
  - Accepted when: T031 passes, and no distance is added across a gap.
- [X] T033 [US4] Implement the recorder service in `crates/mobile-core/src/runs.rs`, able to start without Tauri
  - Priority P2. Depends on: T019, T032. Covers: FR-007, FR-008.
  - Accepted when: A host test recovers an interrupted session.
- [X] T034 [US4] Add panic-safe JNI entry points in `apps/mobile/src-tauri/src/jni.rs`
  - Priority P2. Depends on: T023, T033. Covers: FR-007.
  - Accepted when: A deliberate panic returns an error code and the service survives.
- [X] T035 [US4] Implement the foreground service and notification in `plugins/android-platform/android/src/main/java/`
  - Priority P2. Depends on: T034. Covers: FR-007.
  - Accepted when: It starts only from a tap and stops on finish.
- [X] T036 [US4] Add run commands, `run_progress` and a test screen in `apps/mobile/`
  - Priority P2. Depends on: T012, T035. Covers: FR-007, FR-008.
  - Accepted when: The screen returns to the correct state after recreation.
- [X] T037 [US4] Run emulator tests with the screen off, the activity destroyed and the process killed
  - Priority P2. Depends on: T036. Covers: FR-008.
  - Accepted when: US4 scenarios 1 to 4 pass on the emulator with a replayed route.
- [ ] T038 [US4] Run a 30-minute outdoor test on a physical phone and record battery use in `research.md`. Needs D4
  - Priority P2. Depends on: T037. Covers: FR-013, NFR-002.
  - Accepted when: SC-005 is met, or reported as not tested.

## Phase 9: User Story 5 - Receive a reminder offline (P3), spike S7

**Independent Test**: schedule in airplane mode and restart.

- [X] T039 [P] [US5] Write occurrence tests in `crates/domain/tests/schedule.rs`
  - Priority P3. Depends on: T006. Covers: FR-009.
  - Accepted when: Tests fail first and cover rest days, time-zone and daylight-saving changes.
- [X] T040 [US5] Implement occurrence calculation in `crates/domain/src/schedule.rs`
  - Priority P3. Depends on: T039. Covers: FR-009.
  - Accepted when: T039 passes.
- [X] T041 [US5] Test whether the official notification plugin meets US5, and otherwise implement `alarmsReplace` in `plugins/android-platform/android/src/main/java/`
  - Priority P3. Depends on: T025, T040, T019. Covers: FR-009.
  - Accepted when: The choice is recorded with its evidence.
- [X] T042 [US5] Run S7 with 20 alarms, idle mode, restart and time-zone change, and record delays in `research.md`
  - Priority P3. Depends on: T041. Covers: FR-009, FR-013.
  - Accepted when: US5 scenarios pass with none lost or duplicated.

## Phase 10: User Story 6 - Keep a photo private (P2), spike S8

**Independent Test**: run the access test with three accounts.

- [X] T043 [P] [US6] Create `services/api/` with `GET /health`, configuration and structured errors
  - Priority P2. Depends on: T005. Covers: FR-010.
  - Accepted when: The service starts locally and logs no secret.
- [X] T044 [US6] Configure local PostgreSQL and S3-compatible storage with a private bucket in `services/api/compose.test.yml` (planned as the local Supabase stack, changed after D5)
  - Priority P2. Depends on: T043. Covers: FR-010.
  - Accepted when: An unsigned request to the bucket is refused.
- [X] T045 [US6] Add migrations and `can_view_post` in `services/api/migrations/`
  - Priority P2. Depends on: T044. Covers: FR-010.
  - Accepted when: A test covers all nine viewer types.
- [X] T046 [US6] Write endpoint tests in `services/api/tests/media.rs`
  - Priority P2. Depends on: T045. Covers: FR-010, FR-011.
  - Accepted when: Tests fail first and cover access, expiry, EXIF, wrong type, size and repeated upload.
- [X] T047 [US6] Implement token verification in `services/api/src/auth.rs`
  - Priority P2. Depends on: T046. Covers: FR-010.
  - Accepted when: Expired, altered and wrong-audience tokens are refused.
- [X] T048 [US6] Implement upload, completion and retrieval in `services/api/src/media.rs`
  - Priority P2. Depends on: T047. Covers: FR-010, FR-011.
  - Accepted when: T046 passes.
- [X] T049 [US6] Add the API tests to `.github/workflows/ci.yml` and record S8 in `research.md`
  - Priority P2. Depends on: T015, T048. Covers: FR-012, FR-013.
  - Accepted when: SC-006 is met.

## Phase 11: Close the phase

- [X] T050 Update decision records, architecture and the risk list with the spike results in `docs/`
  - Priority P1. Depends on: T013, T016, T022, T025, T030, T038, T042, T049. Covers: FR-013.
  - Accepted when: SC-001 is met, and every decision is accepted or replaced.
- [X] T051 Remove spike-only code and commands, and correct `quickstart.md` by following it from the start
  - Priority P1. Depends on: T050. Covers: FR-001.
  - Accepted when: SC-002 is met, and `spike_` does not appear in the code.
- [X] T052 Run all checks, then `/speckit-converge`, and report remaining gaps to the product owner
  - Priority P1. Depends on: T051. Covers: FR-012.
  - Accepted when: All checks pass or each exception is listed.

## Dependencies and order

- Setup, then Foundational, then User Story 1. If S1 fails, stop and ask the product owner.
- User Story 7 and User Story 2 follow User Story 1. User Story 2's storage tests can begin after T006.
- The native bridge must finish before User Stories 3 and 5, and T023 before User Story 4.
- User Story 6 needs only T005, so it can run beside the Android work.
- User Story 4 comes before any F12 design. User Story 5 is the least urgent.

## Safe parallel work

- T005 and T006
- T026 and T027
- T031 and T039, once T006 is done
- T043 to T048 beside User Stories 2 to 5, since they touch only `services/api/`

`apps/mobile/`, `research.md` and `ci.yml` are shared, so tasks that change them run one at a time.

## Smallest useful result

T001 to T022 give an installable app with typed calls, local storage and checks. Phase 1 can be specified then, but S8 must pass before private photo work begins.

## Phase 12: Convergence

- [ ] T053 Run the workflow on GitHub after the owner allows the push, and correct any difference from local runs, per FR-012 (partial)
- [ ] T054 Check Android libraries from Gradle for known vulnerabilities in `.github/workflows/ci.yml`, per FR-012 (partial)
