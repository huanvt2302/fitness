---
description: "Tasks for private Challenges"
---

# Tasks: Private Challenges

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-6-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as the others of their group. A task is ticked only after its tests have run and passed.

## Before the workers start

Migrations, types and commands come from T001 of [017](../017-groups/tasks.md). Group rules come from T002 of 017.

## Core worker, before the others

- [ ] T001 Write tests, then implement `ChallengeKind`, `check_dates`, `is_open_on` and `may_be_open_at` in `crates/domain/src/challenge.rs`
  - Depends on: T001 of 017. Covers: FR-001.
  - Accepted when: unit tests cover each limit and the open days in the zones UTC-12 and UTC+14.

## Server worker

- [ ] T002 [P] Write tests, then implement `services/api/src/challenges.rs`
  - Depends on: T001 of 017 and T002 of 017, T001. Covers: FR-001, FR-002, FR-005, FR-007, FR-010, FR-011.
  - Accepted when: the matrix has all routes, a body with `heartRate` is refused, and tests cover the end of the 30 days and a member who leaves.

## Core worker

- [ ] T003 [P] Write tests, then implement `challenge_preview`, `challenge_share` and the other commands
  - Depends on: T001 of 017, T001. Covers: FR-003, FR-004, FR-006, FR-007.
  - Accepted when: 100 invented sets of records match a second calculation, a changed value sends nothing, and the recorded request holds one number.

## Android worker

- [ ] T004 [P] Implement the challenge commands
  - Depends on: T001 of 017. Covers: FR-003.
  - Accepted when: each command answers, and the log holds no value.

## Screen worker

- [ ] T005 [P] Write tests, then build `Challenge.svelte` and `ChallengeNew.svelte`
  - Depends on: T001 of 017. Covers: FR-003, FR-006 to FR-009.
  - Accepted when: Vitest covers before, open, shared, changed, closed and offline, and the order by name.

## Check the whole feature

- [ ] T006 Run every scenario on an emulator with local services, with the accounts of the specification and the Phase 1 app beside them, in airplane mode where it applies, with a forced stop, 320 dp, 200% text, TalkBack, both languages and both themes. Write the results to `specs/018-challenges/validation.md`
  - Depends on: T001 to T005. Covers: all requirements.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T007 Update `FEATURE_CATALOG.md`, `ROADMAP.md`, `DATABASE_SCHEMA.md`, `API_DESIGN.md`, `IPC_CONTRACTS.md`, `PRIVACY_MODEL.md` and `SECURITY_MODEL.md` in `docs/` for this feature, and `TEST_STRATEGY.md`
  - Depends on: T006. Covers: all requirements.
  - Accepted when: tables, routes, commands and limits match the code.
- [ ] T008 Run `./scripts/check-all.sh`, the Android build and lint, and `cargo clippy --locked -p fitness-app --target aarch64-linux-android -- -D warnings`
  - Depends on: T007. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
