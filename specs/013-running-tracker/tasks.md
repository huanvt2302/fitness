---
description: "Tasks for the running tracker"
---

# Tasks: Running GPS Tracker

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-4-design.md)

**Tests**: Required by the constitution. Tests come before the code they cover, and must fail first.

`[P]` marks a task that can run beside others whose dependencies are met. A task is ticked only after its tests have run and passed. Results of checks go to `specs/013-running-tracker/validation.md`.

**Needs first**: Phases 2 and 3, merged. T001 compares the table "Joins with Phases 2 and 3" of the design with what was built.

## Phase 1: Shared base

- [ ] T001 Compare the joins with the code of Phases 2 and 3, and correct names in the design where they differ
  - Depends on: none. Covers: FR-016, FR-019.
  - Accepted when: Every row of the table names an existing function, command or screen.
- [ ] T002 Add types and commands in `crates/contracts/src/{lib,running,fitness,typescript}.rs`, generate `bindings.ts`, and add `crates/mobile-core/migrations/0006_running.sql`
  - Depends on: T001. Covers: FR-007, FR-017.
  - Accepted when: `export-types --check` passes, a test finds no `latitude` or `longitude` in the generated types, and the migration runs on a copy with an old finished and an old open run.

## Phase 2: Core

- [ ] T003 [P] Write tests, then extend `crates/domain/src/fitness/recorder.rs` with G1 to G14
  - Depends on: T002. Covers: FR-004 to FR-007, FR-009; SC-003.
  - Accepted when: The earlier recorder tests still pass, each limit is tested on both sides, the property test runs 1,000 cases, and a saved state of the trial with 2.4 km loads, goes on and finishes without splits. Also: pause, 20 minutes, finish gives `gap_ms` 0 and no mark; a wrong first point of 100 m at 3 m/s adds nothing, and one of 40 m at most 40 m; standing for 60 s and then one position 500 m away adds nothing.
- [ ] T004 [P] Write tests, then add `crates/domain/src/fitness/route.rs`
  - Depends on: T002. Covers: FR-015, FR-018.
  - Accepted when: Tests cover a loop past the start, a gap, one point, a run within 200 m, the 180th meridian, 100,000 points, and that no output value depends on where on earth the run was moved along the same latitude.
- [ ] T005 [P] Write tests, then add `crates/domain/src/fitness/readiness.rs`
  - Depends on: T002. Covers: FR-001, FR-014.
  - Accepted when: Each problem, each warning and each maker has a test.
- [ ] T006 Write tests, then extend `crates/mobile-core/src/runs.rs` with G15 to G19, keeping Phase 3's call of `overlap::resolve`
  - Depends on: T003. Covers: FR-003, FR-008, FR-009, FR-013, FR-016.
  - Accepted when: Tests cover a restart within a kilometre, 24 hours, an import before and after the run, a reviewed session, a manual entry that stays counted, resuming, finishing and discarding from each state, a run paused for 3 days whose title can then be changed, and a start with a known, a skipped and an unknown occurrence.
- [ ] T007 Write tests, then add `crates/mobile-core/src/running.rs` with G20 and G21, and use the pace of G9 in `activities.rs` and `progress.rs`
  - Depends on: T004, T006. Covers: FR-015, FR-017 to FR-019.
  - Accepted when: Tests cover pages, a bad cursor, unknown, unfinished and imported sessions, the same pace in the list, the detail and the record of the fastest run, and after deleting a route no column of any table holds its coordinates while totals and splits are equal.
- [ ] T008 Add a run to `crates/mobile-core/tests/redaction.rs`
  - Depends on: T006. Covers: FR-017; SC-004.
  - Accepted when: The test fails with a planted coordinate and passes without it.

## Phase 3: Android and shell

- [ ] T009 [P] Add `recordingCheck`, `APPROXIMATE` and the page `LOCATION` in `PlatformPlugin.kt` and `plugins/android-platform/src/lib.rs`
  - Depends on: T002. Covers: FR-001, FR-002, FR-014.
  - Accepted when: Instrumented tests pass with location on, off and without a receiver.
- [ ] T010 [P] Extend `RecordingService.kt` with K1 to K10, the manifest, both string files, and the call in `RescheduleReceiver`
  - Depends on: T002. Covers: FR-010 to FR-013, FR-017.
  - Accepted when: Instrumented tests show each row of the notification table, no digit on the locked version, the finish action only while paused, and that a service without a session ends.
- [ ] T011 Add the commands, one path for all checks, S1 and S2 in `apps/mobile/src-tauri/src/{run_commands,bridge,watch,lib}.rs`, with `build.rs` and `capabilities/main.json`
  - Depends on: T005, T007, T009, T010. Covers: FR-001 to FR-003, FR-010, FR-013.
  - Accepted when: Shell tests pass, every refusal has its field and leaves no run, a run whose service ends while the app is open is restarted, or paused after two failed restarts, reminders are rebuilt after start, finish and discard, and Clippy passes for the Android target.

## Phase 4: Screens

- [ ] T012 [P] Add `lib/run.svelte.ts`, routes, texts and `RunBar.svelte`, and connect them in `Shell.svelte` and the Activity tab
  - Depends on: T002. Covers: FR-020, FR-021.
  - Accepted when: Both languages have the same keys, the bar shows on every tab and while signed out, and the trial's `Run.svelte` is gone.
- [ ] T013 Build `RunScreen.svelte` and `BatteryHelp.svelte` with tests
  - Depends on: T012. Covers: FR-001, FR-002, FR-006, FR-013, FR-014, FR-020, FR-021; SC-005.
  - Accepted when: Each state of the design's table has a test, and scenarios US1 1 to 10 and US2 1, 2, 8 to 14 and US5 7 pass with the invented core.
- [ ] T014 [P] Build `Runs.svelte`, `RunDetail.svelte` in `activity-view`, and `RouteShape.svelte`, with tests
  - Depends on: T012. Covers: FR-015, FR-018, FR-019, FR-021.
  - Accepted when: Each route state has a test, a run without splits has no section "Kilometres", lines are never joined, and opening a run again hides both ends.

## Phase 5: Integration

- [ ] T015 Run `scripts/check-all.sh`, the instrumented tests and the Android build
  - Depends on: T008, T011, T013, T014. Covers: all.
  - Accepted when: Everything passes, or each exception is listed.
- [ ] T016 Run the scenarios of the specification on an emulator with invented coordinates, and write `validation.md`
  - Depends on: T015. Covers: SC-001, SC-002; E11.
  - Accepted when: Each scenario is marked PASS, PARTLY, FAIL or NOT RUN with a reason, and failures are corrected.
- [ ] T017 Update `docs/DATABASE_SCHEMA.md`, `IPC_CONTRACTS.md`, `ANDROID_INTEGRATION.md` (with `WAKE_LOCK`; its GPS part moves to `GPS_TRACKING.md`), `PRIVACY_MODEL.md`, `FEATURE_CATALOG.md`, `ROADMAP.md` (D6) and `TEST_STRATEGY.md`
  - Depends on: T016. Covers: all.
  - Accepted when: No document describes the trial as the current state, and F12 reads "Built, not accepted".

## Phase 6: Only the owner

- [ ] T018 Run the [field protocol](./field-protocol.md) on the OPPO Find X8, and record it in `docs/DEVICE_COMPATIBILITY.md`. This also closes T038 of Phase 0
  - Depends on: T016. Covers: SC-006, FR-010, FR-014.
- [ ] T019 Repeat it on a Samsung or Xiaomi phone (D4)
  - Depends on: T018. Covers: SC-006.
- [ ] T020 Adjust the limits and the interval with the results, and repeat T015
  - Depends on: T018. Covers: FR-005, FR-012.
