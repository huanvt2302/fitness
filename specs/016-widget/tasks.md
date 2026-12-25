---
description: "Tasks for home Screen Widget"
---

# Tasks: Home Screen Widget

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-6-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as the others of their group. A task is ticked only after its tests have run and passed.

## Before the workers start

Migrations, types and commands come from T001 of [017](../017-groups/tasks.md).

## Core worker

- [ ] T001 Write tests, then implement `settings`, `update` and `view` in `crates/mobile-core/src/widget.rs`
  - Depends on: T001 of 017. Covers: FR-001 to FR-004, FR-006.
  - Accepted when: `tests/widget.rs` covers each combination of choices, a paused goal, nothing planned, 7 and 8 days ahead, and a second account.

## Android worker

- [ ] T002 [P] Write tests, then implement `widgetRead` and the three commands in the shell, with `widget_refresh` after each change of the design
  - Depends on: T001 of 017. Covers: FR-004 to FR-006.
  - Accepted when: a test names every command of the list, and an error answers without values.
- [ ] T003 [P] Write instrumented tests, then build `FitnessWidget.kt` with its resources in both languages
  - Depends on: T001 of 017. Covers: FR-003, FR-005 to FR-009.
  - Accepted when: tests cover neutral, one line, both lines, an error after good data, and a very long title, on the oldest and newest emulator.

## Screen worker

- [ ] T004 [P] Write tests, then build `WidgetScreen.svelte` and its link in Settings
  - Depends on: T001 of 017. Covers: FR-001.
  - Accepted when: Vitest covers both switches off at first, `canAdd` true and false, and an error.

## Check the whole feature

- [ ] T005 Run every scenario on an emulator with local services, with two accounts and signed out, in airplane mode where it applies, with a forced stop, 320 dp, 200% text, TalkBack, both languages and both themes. Write the results to `specs/016-widget/validation.md`
  - Depends on: T001 to T004. Covers: all requirements.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T006 Update `FEATURE_CATALOG.md`, `ROADMAP.md`, `ANDROID_INTEGRATION.md` (J14), `IPC_CONTRACTS.md`, `PRIVACY_MODEL.md` and `DEVICE_COMPATIBILITY.md` in `docs/` for this feature, and `TEST_STRATEGY.md`
  - Depends on: T005. Covers: all requirements.
  - Accepted when: tables, routes, commands and limits match the code.
- [ ] T007 Run `./scripts/check-all.sh`, the Android build and lint, and `cargo clippy --locked -p fitness-app --target aarch64-linux-android -- -D warnings`
  - Depends on: T006. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
