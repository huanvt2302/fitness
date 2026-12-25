---
description: "Tasks for workout planner"
---

# Tasks: Workout Planner

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-2-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as the others of their group. A task is ticked only after its tests have run and passed.

## Before the workers start

The migration, types and commands come from T001 of [007](../007-activity-tracking/tasks.md).

## Core worker

- [ ] T001 Write tests, then implement `occurrences`, rest days and status; `reminders` uses them in `crates/domain/src/schedule.rs`
  - Depends on: T001 of 007. Covers: FR-004, FR-005, FR-008, FR-009.
  - Accepted when: existing tests pass; a property test compares plan and reminder dates, and kept dates occur outside the days and the end.
- [ ] T002 Write tests, then implement plan functions; `save_schedule` and `cancel_schedule` leave `reminders.rs` in `crates/mobile-core/src/plans.rs`
  - Depends on: T001. Covers: FR-001 to FR-007.
  - Accepted when: `tests/plans.rs` covers each branch of saving and ending, moves across the split, and links. Named cases: a plan that began today and is done is ended; new weekdays without today while today is done; a later workout moved to today and done, then the plan is ended; an end date in the past, with old marks unchanged; a split to once on next Friday and to a start next month; a plan that ended last month; RESTORE with a linked record.

## Android worker

- [ ] T003 [P] Write tests, then implement the F06 commands and `PLAN_CHANGED` in `apps/mobile/src-tauri/src/fitness_commands.rs`, `watch.rs`
  - Depends on: T001 of 007. Covers: FR-001 to FR-003.
  - Accepted when: alarms are replaced after each change.

## Screen worker

- [ ] T004 [P] Write tests, then build week, month, edit, and "Today" in `features/plan/{Plan,PlanEdit}.svelte`, `features/activity/Activity.svelte`, `lib/i18n/plan.ts`
  - Depends on: T001 of 007. Covers: FR-002 to FR-008.
  - Accepted when: Vitest covers each status, the labels of days, a month that begins on Sunday, and each entry of "More", with and without a linked record.

## Check the whole feature

- [ ] T005 Run every scenario on an emulator in airplane mode, with a forced stop, 320 dp, 200% text, TalkBack, both languages and both themes. Write the results to `specs/009-workout-planner/validation.md`
  - Depends on: T002, T003, T004. Covers: all requirements.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T006 Update `docs/FEATURE_CATALOG.md`, `ROADMAP.md`, `DATABASE_SCHEMA.md`, `IPC_CONTRACTS.md`, `ANDROID_INTEGRATION.md`, `PRIVACY_MODEL.md` and `TEST_STRATEGY.md` for this feature
  - Depends on: T005. Covers: all requirements.
  - Accepted when: tables, commands and limits match the code.
- [ ] T007 Run `./scripts/check-all.sh`, the Android build and lint, and the Android `clippy` check
  - Depends on: T006. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
