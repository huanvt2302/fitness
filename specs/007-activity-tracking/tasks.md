---
description: "Tasks for activity tracking"
---

# Tasks: Activity Tracking

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-2-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as the others of their group. A task is ticked only after its tests have run and passed.

## Before the workers start

- [ ] T001 Add the migration, types, commands, `Now` and bindings of the design in `crates/mobile-core/migrations/0004_personal_fitness.sql`, `crates/mobile-core/src/clock.rs`, `crates/contracts/src/` and `apps/mobile/src/lib/ipc/bindings.ts`
  - Depends on: none. Covers: all Phase 2 features.
  - Accepted when: a database of version 3 with records is migrated and keeps them, `pnpm types:check` passes, and unknown fields are refused.

## Core worker

- [ ] T002 Write tests, then implement the stopwatch rules 1 to 6, `check_entry` and the new condition of `is_same_activity` in `crates/domain/src/stopwatch.rs`, `activity.rs`, `health.rs`
  - Depends on: T001. Covers: FR-002, FR-003.
  - Accepted when: unit and property tests cover both clocks going back and forward, a restart, pauses at the end and 48 hours. One case is exact: begun at monotonic 300 s, another boot count, read at 600 s after 8 hours by the clock gives 8 hours and `uncertain`. Another: an unknown boot count falls back to `mono < since_mono`. Two own records are never the same activity.
- [ ] T003 Write tests, then implement activity and timer functions, with `ConflictIn("activity", "open")` in `runs.rs` in `crates/mobile-core/src/activities.rs`, `workouts.rs`
  - Depends on: T002. Covers: FR-001 to FR-008.
  - Accepted when: `tests/activities.rs` and `tests/workouts.rs` cover each `EditScope`, repeated finish, a reopened database, overlap and links, two overlapping own records that both count, a refused offset for `WORDS` and `NOTES`, and a new title for a run that lasted 3 days.

## Android worker

- [ ] T004 [P] Write tests, then implement the F08 commands and what follows them in `apps/mobile/src-tauri/src/fitness_commands.rs`, `build.rs`, `capabilities/main.json`, and `bootCount` in `plugins/android-platform/`
  - Depends on: T001. Covers: FR-001, FR-002, FR-006, FR-007.
  - Accepted when: each command answers, an unlisted one is refused, and `bootCount` is above 0 on an emulator.

## Screen worker

- [ ] T005 [P] Write tests, then build the Activity tab, `TimerStart`, `Session` for a timer, `Activities`, `ActivityView`, `ActivityEdit`, `RunScreen`, `HealthScreen` in `features/activity/`, `lib/router.svelte.ts`, `Shell.svelte`, `lib/i18n/activity.ts`, `fields.ts`
  - Depends on: T001. Covers: FR-005, FR-009, FR-010.
  - Accepted when: Vitest covers each state, kept text after an error, the uncertain time, that `test.*` texts are gone, and the offset rules in a zone with summer time: a record before the change, only the title changed, and a record from another zone.

## Check the whole feature

- [ ] T006 Run every scenario on an emulator in airplane mode, with a forced stop, 320 dp, 200% text, TalkBack, both languages and both themes. Write the results to `specs/007-activity-tracking/validation.md`
  - Depends on: T003, T004, T005. Covers: all requirements.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T007 Update `docs/FEATURE_CATALOG.md`, `ROADMAP.md`, `DATABASE_SCHEMA.md`, `IPC_CONTRACTS.md`, `ANDROID_INTEGRATION.md`, `PRIVACY_MODEL.md` and `TEST_STRATEGY.md` for this feature. Before the others: write the decision on D9 into `ROADMAP.md` (D9) and `SECURITY_MODEL.md`, as an open question for the owner with the cost of a later change
  - Depends on: T006. Covers: all requirements.
  - Accepted when: tables, commands and limits match the code.
- [ ] T008 Run `./scripts/check-all.sh`, the Android build and lint, and the Android `clippy` check
  - Depends on: T007. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
