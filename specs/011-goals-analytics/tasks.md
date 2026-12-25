---
description: "Tasks for goals and analytics"
---

# Tasks: Goals and Analytics

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-2-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as the others of their group. A task is ticked only after its tests have run and passed.

## Before the workers start

The migration, types and commands come from T001 of [007](../007-activity-tracking/tasks.md).

## Core worker

- [ ] T001 Write tests, then implement weeks, months, streak, records and goal weeks as calculations on plain values in `crates/domain/src/progress.rs`
  - Depends on: T001 of 007. Covers: FR-002, FR-004, FR-005, FR-006.
  - Accepted when: unit tests cover New Year, an empty current week, ties and paused weeks.
- [ ] T002 Write tests, then implement `analytics_get`, goals and habits in `crates/mobile-core/src/{progress,goals}.rs`
  - Depends on: T001. Covers: FR-001 to FR-007.
  - Accepted when: `tests/progress.rs` and `tests/goals.rs` compare 200 invented records with a simple second calculation, and cover each goal change.

## Android worker

- [ ] T003 [P] Write tests, then implement the F13 and F14 commands in `apps/mobile/src-tauri/src/fitness_commands.rs`
  - Depends on: T001 of 007. Covers: FR-006, FR-007.
  - Accepted when: each command answers.

## Screen worker

- [ ] T004 [P] Write tests, then build charts, Progress, Goals in `lib/components/BarChart.svelte`, `features/progress/`, `features/gym/ExerciseView.svelte`, `lib/i18n/progress.ts`
  - Depends on: T001 of 007. Covers: FR-003, FR-004, FR-006 to FR-009.
  - Accepted when: Vitest covers missing against zero, all zero, one bar, the table and the label.

## Check the whole feature

- [ ] T005 Run every scenario on an emulator in airplane mode, with a forced stop, 320 dp, 200% text, TalkBack, both languages and both themes. Write the results to `specs/011-goals-analytics/validation.md`
  - Depends on: T002, T003, T004. Covers: all requirements.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T006 Update `docs/FEATURE_CATALOG.md`, `ROADMAP.md`, `DATABASE_SCHEMA.md`, `IPC_CONTRACTS.md`, `ANDROID_INTEGRATION.md`, `PRIVACY_MODEL.md` and `TEST_STRATEGY.md` for this feature
  - Depends on: T005. Covers: all requirements.
  - Accepted when: tables, commands and limits match the code.
- [ ] T007 Run `./scripts/check-all.sh`, the Android build and lint, and the Android `clippy` check
  - Depends on: T006. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
