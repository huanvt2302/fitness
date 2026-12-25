---
description: "Tasks for reminders"
---

# Tasks: Reminders

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-2-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as the others of their group. A task is ticked only after its tests have run and passed.

## Before the workers start

The migration, types and commands come from T001 of [007](../007-activity-tracking/tasks.md).

## Core worker

- [ ] T001 Write tests, then implement `rebuild`, `show`, `answer`, settings in `crates/mobile-core/src/reminders.rs`
  - Depends on: T001 of 007. Covers: FR-001 to FR-004, FR-006, FR-007.
  - Accepted when: `tests/reminders.rs` covers each state, midnight, the limit of 100, `refresh_daily`, quiet hours and an unknown alarm. Also a workout at 23:00 with quiet hours over midnight, with and without a rebuild at 02:00; a workout at 23:50 whose reminder arrives at 00:05; and a shown and a snoozed reminder whose plan is then changed, with each button.

## Android worker

- [ ] T002 [P] Write tests, then implement buttons, private text, daily alarm, state and phone pages in `plugins/android-platform/`: `Alarms.kt`, `CoreBridge.kt`, `PlatformPlugin.kt`, `AndroidManifest.xml`, `src/lib.rs`, both `strings.xml`
  - Depends on: T001 of 007. Covers: FR-002, FR-004 to FR-007, FR-009.
  - Accepted when: `AlarmsTest.kt` covers one of two alarms, each button, an error of the core and an empty list with `refreshDaily`.
- [ ] T003 [P] Write tests, then implement the JNI functions and F07 commands in `apps/mobile/src-tauri/src/{bridge,jni,android,fitness_commands}.rs`
  - Depends on: T002. Covers: FR-004, FR-006, FR-008, FR-009.
  - Accepted when: `bridge.rs` tests cover no account, an unknown alarm and each answer.

## Screen worker

- [ ] T004 [P] Write tests, then build settings, help and the question for the permission in `features/plan/{Reminders,PlanEdit}.svelte`
  - Depends on: T001 of 007. Covers: FR-008 to FR-010.
  - Accepted when: Vitest covers allowed, refused and restricted, and that the plan is saved in each case.

## Check the whole feature

- [ ] T005 Run every scenario on an emulator in airplane mode, with a forced stop, 320 dp, 200% text, TalkBack, both languages and both themes. Write the results to `specs/010-reminders/validation.md`
  - Depends on: T001, T003, T004. Covers: all requirements.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T006 Update `docs/FEATURE_CATALOG.md`, `ROADMAP.md`, `DATABASE_SCHEMA.md`, `IPC_CONTRACTS.md`, `ANDROID_INTEGRATION.md`, `PRIVACY_MODEL.md` and `TEST_STRATEGY.md` for this feature. In the permission table of `ANDROID_INTEGRATION.md`, notifications are asked for as in FR-008
  - Depends on: T005. Covers: all requirements.
  - Accepted when: tables, commands and limits match the code.
- [ ] T007 Run `./scripts/check-all.sh`, the Android build and lint, and the Android `clippy` check
  - Depends on: T006. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
- [ ] T008 **Owner**: check 10 reminders and the battery settings on the OPPO phone (SC-003)
  - Depends on: T005. Covers: SC-003.
  - Accepted when: the delays are recorded in `docs/DEVICE_COMPATIBILITY.md`.
