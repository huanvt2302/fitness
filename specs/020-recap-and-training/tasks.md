---
description: "Tasks for the year recap and training details"
---

# Tasks: Year Recap and Training Details

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-7-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as others whose dependencies are met. A task is ticked only after its tests have run and passed.

**Needs first**: Phases 2 to 4, merged.

## Before the workers start

- [ ] T001 Compare the tables, types and functions named in the design with the built Phases 2 to 4, and correct names there. Then add `crates/contracts/src/training.rs` and the commands, and generate `bindings.ts`
  - Depends on: none. Covers: FR-001.
  - Accepted when: the four queries run on the real migrations, and `export-types --check` passes.

## Core worker

- [ ] T002 Write tests, then implement Y1 to Y7 in `crates/domain/src/training.rs`, sharing the functions of `progress.rs`
  - Depends on: T001. Covers: FR-002, FR-003, FR-005.
  - Accepted when: tests cover New Year, the first month, a future date, each tie, one month only, and sets with and without a weight.
- [ ] T003 [P] Write tests, then implement A1 to A6 in the same module
  - Depends on: T001. Covers: FR-004, FR-005.
  - Accepted when: tests cover the scenarios of stories 2 and 3, splits that do not follow each other, and a last split of less than 1 km.
- [ ] T004 Write tests, then add `recap_get` and `training_get` in `crates/mobile-core/src/training.rs`, the commands in the shell, `build.rs` and `capabilities/main.json`
  - Depends on: T002, T003. Covers: FR-001 to FR-005, NFR-001; SC-001.
  - Accepted when: 500 invented records match a second calculation, an unknown year is `NOT_FOUND`, signed out is refused, and `redaction.rs` finds no value in the log.

## Screen worker

- [ ] T005 [P] Write tests, then build `Recap.svelte`, its texts, route and link
  - Depends on: T001. Covers: FR-002, FR-005 to FR-009.
  - Accepted when: Vitest covers each state of the design, the change of the year, and a year that disappeared.
- [ ] T006 [P] Write tests, then build `Training.svelte`, its texts, route and link
  - Depends on: T001. Covers: FR-005 to FR-007, FR-009.
  - Accepted when: Vitest covers each section with and without data, and "Not available" beside 0.

## Check the whole feature

- [ ] T007 Run every scenario on an emulator in airplane mode, at 320 dp, 200% text, with TalkBack, both languages and both themes. Measure SC-002. Write `specs/020-recap-and-training/validation.md`
  - Depends on: T004, T005, T006. Covers: all requirements; SC-002, SC-003.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T008 Update `docs/FEATURE_CATALOG.md` (F21 with the decision for each idea), `ROADMAP.md`, `PRODUCT_REQUIREMENTS.md` (not planned: payments, AI assistant, pets), `IPC_CONTRACTS.md` and `TEST_STRATEGY.md`
  - Depends on: T007. Covers: all requirements.
  - Accepted when: the documents match the code and the design.
- [ ] T009 Run `./scripts/check-all.sh`, the Android build and lint, and the Android `clippy` check
  - Depends on: T008. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
