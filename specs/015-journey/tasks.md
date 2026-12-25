---
description: "Tasks for fitness Journey"
---

# Tasks: Fitness Journey

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-6-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as the others of their group. A task is ticked only after its tests have run and passed.

## Before the workers start

Migrations, types and commands come from T001 of [017](../017-groups/tasks.md).

## Core worker

- [ ] T001 Write tests, then implement `milestones` and the months in `crates/domain/src/journey.rs`
  - Depends on: T001 of 017. Covers: FR-001 to FR-004.
  - Accepted when: unit tests cover each value of W2, one run with several distances, a deleted record, New Year and equal start times.
- [ ] T002 Write tests, then implement `journey_get`, `journey_read_photos` and the deletion of `own_posts` in `crates/mobile-core`
  - Depends on: T001 of 017, T001. Covers: FR-001, FR-002, FR-005, FR-006, FR-008.
  - Accepted when: `tests/journey.rs` compares 200 invented records with a second calculation, breaks the reading after page 3, and finds no row after sign-out.

## Android worker

- [ ] T003 [P] Implement both commands in `social_commands.rs`
  - Depends on: T001 of 017. Covers: FR-006, FR-009.
  - Accepted when: each command answers, and a recorded log of both holds no value.

## Screen worker

- [ ] T004 [P] Write tests, then build `Journey.svelte`, its texts and the links from Profile and Progress
  - Depends on: T001 of 017. Covers: FR-001, FR-006, FR-007.
  - Accepted when: Vitest covers empty, offline, earlier months, a picture that is not saved, and both languages.

## Check the whole feature

- [ ] T005 Run every scenario on an emulator with local services, with two accounts and signed out, in airplane mode where it applies, with a forced stop, 320 dp, 200% text, TalkBack, both languages and both themes. Write the results to `specs/015-journey/validation.md`
  - Depends on: T001 to T004. Covers: all requirements.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T006 Update `FEATURE_CATALOG.md`, `ROADMAP.md`, `DATABASE_SCHEMA.md`, `IPC_CONTRACTS.md` and `PRIVACY_MODEL.md` in `docs/` for this feature, and `TEST_STRATEGY.md`
  - Depends on: T005. Covers: all requirements.
  - Accepted when: tables, routes, commands and limits match the code.
- [ ] T007 Run `./scripts/check-all.sh`, the Android build and lint, and `cargo clippy --locked -p fitness-app --target aarch64-linux-android -- -D warnings`
  - Depends on: T006. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
