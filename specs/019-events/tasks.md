---
description: "Tasks for group Events"
---

# Tasks: Group Events

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-6-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as the others of their group. A task is ticked only after its tests have run and passed.

## Before the workers start

Migrations, types and commands come from T001 of [017](../017-groups/tasks.md). Group rules come from T002 of 017.

## Server worker

- [ ] T001 [P] Write tests, then implement `services/api/src/events.rs`
  - Depends on: T001 of 017 and T002 of 017. Covers: FR-001 to FR-005, FR-008, FR-009.
  - Accepted when: the matrix has all routes, and tests cover an event that has begun, moving, cancelling, the creator leaving, and the end of the 30 days.

## Core worker

- [ ] T002 [P] Write tests, then implement `event_save`, `event_delete` and `event_answer`
  - Depends on: T001 of 017. Covers: FR-001 to FR-003.
  - Accepted when: tests with a pretend server cover a repeated request with the same ID, offline and 404.

## Android worker

- [ ] T003 [P] Implement the event commands
  - Depends on: T001 of 017. Covers: FR-001 to FR-003.
  - Accepted when: each command answers, and the log holds no text.

## Screen worker

- [ ] T004 [P] Write tests, then build `Event.svelte` and `EventEdit.svelte`, and fill the plan form from an event
  - Depends on: T001 of 017. Covers: FR-001 to FR-003, FR-006, FR-007.
  - Accepted when: Vitest covers creator, owner and member, an event that has begun, offline, two time zones, and that nothing is saved before "Save".

## Check the whole feature

- [ ] T005 Run every scenario on an emulator with local services, with the accounts of the specification and the Phase 1 app beside them, in airplane mode where it applies, with a forced stop, 320 dp, 200% text, TalkBack, both languages and both themes. Write the results to `specs/019-events/validation.md`
  - Depends on: T001 to T004. Covers: all requirements.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T006 Update `FEATURE_CATALOG.md` (private only), `ROADMAP.md`, `DATABASE_SCHEMA.md`, `API_DESIGN.md`, `IPC_CONTRACTS.md` and `PRIVACY_MODEL.md` in `docs/` for this feature, and `TEST_STRATEGY.md`
  - Depends on: T005. Covers: all requirements.
  - Accepted when: tables, routes, commands and limits match the code.
- [ ] T007 Run `./scripts/check-all.sh`, the Android build and lint, and `cargo clippy --locked -p fitness-app --target aarch64-linux-android -- -D warnings`
  - Depends on: T006. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
