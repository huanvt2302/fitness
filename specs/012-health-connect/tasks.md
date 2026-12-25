# Tasks: Health Connect and Watch Data

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [design](../phase-3-design.md)

Tests come before the code they cover and must fail first. `[P]` can run beside others whose dependencies are met. A task is ticked only after its tests have run and passed.

## Fixed first

- [ ] T001 Add types, commands and trait changes in `crates/contracts`, `crates/domain/src/health.rs` and `crates/mobile-core/src/health.rs`; generate `bindings.ts`
  - Accepted when: `export-types --check` passes and the workspace compiles with commands that answer `CAPABILITY_UNAVAILABLE`.
- [ ] T002 Add migration 0005 with a test from 0004 with imported data
  - Depends on: T001. Covers: FR-008.
  - Accepted when: Sessions and sources survive, an earlier import is connected, a new account is not, and deleting a session keeps its row without `session_id`. A session with notes and without an import row is still shown as imported.

## Core

- [ ] T003 [US2] Test, then build the import in `crates/mobile-core/src/health.rs`
  - Depends on: T002. Covers: FR-003 to FR-008, FR-013.
  - Accepted when: All scenarios of US2 except airplane mode, US1 3, 4 and 6, US5 1 and 2, and the edge cases of the import, with an answer without steps, pass with the fake.
- [ ] T004 [US3] Test, then build `crates/mobile-core/src/overlap.rs` and call it wherever a session is completed, changed or deleted
  - Depends on: T002. Covers: FR-009, FR-010.
  - Accepted when: US3 1 to 8 pass, also with import first and own record first, and no link points to a linked session after 200 random steps.
- [ ] T005 [US5] Test, then build status, connection, disconnection, deletion, steps and origin
  - Depends on: T003, T004. Covers: FR-011, FR-012, FR-014, FR-015, NFR-001.
  - Accepted when: US5 3 to 7 and US4 1 to 3 pass, `can_delete` is true for imports and `source`/`imported` is gone, a search of database and journal finds no deleted value, and the log test finds none.

## Kotlin and shell

- [ ] T006 [P] [US1] Extend `HealthReader.kt`, `PlatformPlugin.kt`, manifest and both rationale texts
  - Depends on: T001. Covers: FR-001, FR-013, FR-016.
  - Accepted when: `HealthReaderTest` passes on an Android 14 or later emulator with steps, device kind and a missing permission, only the four read permissions are declared, and Android Lint passes.
- [ ] T007 [US6] Connect the commands in `apps/mobile/src-tauri`, with permission entries
  - Depends on: T005, T006. Covers: FR-002, FR-016.
  - Accepted when: Every command answers in the app, leaving the front during an import is not shown as a withdrawn permission, and Clippy passes for the Android target.

## Screens

- [ ] T008 [P] [US1] Build `HealthScreen`, `health.svelte.ts`, texts, route and entries; remove `features/activity/{Health,HealthScreen}.svelte`
  - Depends on: T001. Covers: FR-001 to FR-003, FR-014 to FR-016, NFR-002.
  - Accepted when: Tests cover every state in the design, both dialogs, an automatic import after coming back, both events of US1 7 in either order, and both languages.
- [ ] T009 [P] [US4] Build `ActivityOrigin.svelte`, mount it in the activity details, and mark rows in lists
  - Depends on: T001. Covers: FR-010 to FR-012.
  - Accepted when: Tests cover a watch, missing facts, a removed source, separating, merging and an own session without relations.

## Check

- [ ] T010 Run all checks and the emulator scenario in airplane mode (E9, E10); write `validation.md`; update the documents named in the design
  - Depends on: T007 to T009. Covers: SC-001 to SC-004.
  - Accepted when: Results are recorded, with what was not run.
- [ ] T011 **Owner**: test with a real watch and with Android 9 to 13, and fill in `docs/DEVICE_COMPATIBILITY.md`
  - Depends on: T010. Until then no watch is called supported.
