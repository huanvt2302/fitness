---
description: "Tasks for gym tracker"
---

# Tasks: Gym Tracker

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-2-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as the others of their group. A task is ticked only after its tests have run and passed.

## Before the workers start

The migration, types and commands come from T001 of [007](../007-activity-tracking/tasks.md).

## Core worker

- [ ] T001 Write tests, then implement limits, suggestion and record rules in `crates/domain/src/gym.rs`
  - Depends on: T001 of 007. Covers: FR-004, FR-005.
  - Accepted when: unit tests cover each branch and each tie.
- [ ] T002 Write tests, then implement exercises, routines, sets, rest and history in `crates/mobile-core/src/gym.rs`, `workouts.rs`
  - Depends on: T001. Covers: FR-001 to FR-009.
  - Accepted when: `tests/gym.rs` covers copied targets, limits, archiving, changes after the finish, a rest of 900 and 901 s, a paused workout and a reopened database.

## Android worker

- [ ] T003 [P] Write tests, then implement `restShow` and `restHide` with both alarms in `plugins/android-platform/`: `RestTimer.kt`, `PlatformPlugin.kt`, `src/lib.rs`, both `strings.xml`
  - Depends on: T001 of 007. Covers: FR-008, FR-010.
  - Accepted when: instrumented tests cover replacing, hiding, the first of two alarms, and a late one.
- [ ] T004 [P] Write tests, then implement the F09 commands, permission question and rest calls in `apps/mobile/src-tauri/src/fitness_commands.rs`
  - Depends on: T003. Covers: FR-008, FR-010.
  - Accepted when: the question comes only after the workout has started, not after a refused start, and a refused permission changes nothing.

## Screen worker

- [ ] T005 [P] Write tests, then build sets, rest bar, exercises, routines in `features/gym/`, `features/activity/Session.svelte`, `lib/i18n/gym.ts`
  - Depends on: T001 of 007. Covers: FR-001 to FR-008.
  - Accepted when: Vitest covers comma and point, quick taps, search without accents, the rest bar with its limit of 900 s, "Pause", "Resume", "Finish" and "Discard" in a gym workout, and that each key in the migration has both texts.

## Check the whole feature

- [ ] T006 Run every scenario on an emulator in airplane mode, with a forced stop, 320 dp, 200% text, TalkBack, both languages and both themes. Write the results to `specs/008-gym-tracker/validation.md`
  - Depends on: T002, T004, T005. Covers: all requirements.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T007 Update `docs/FEATURE_CATALOG.md`, `ROADMAP.md`, `DATABASE_SCHEMA.md`, `IPC_CONTRACTS.md`, `ANDROID_INTEGRATION.md`, `PRIVACY_MODEL.md` and `TEST_STRATEGY.md` for this feature
  - Depends on: T006. Covers: all requirements.
  - Accepted when: tables, commands and limits match the code.
- [ ] T008 Run `./scripts/check-all.sh`, the Android build and lint, and the Android `clippy` check
  - Depends on: T007. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
- [ ] T009 **Owner**: check the rest signal on a real phone with the screen off (SC-004)
  - Depends on: T006. Covers: SC-004.
  - Accepted when: the delays are recorded in `docs/DEVICE_COMPATIBILITY.md`.

## Changed by F32

The work for the guided workout, the quick log and optional repetitions is in the [tasks of F32](../030-guided-workout/tasks.md).
