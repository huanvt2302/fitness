---
description: "Tasks for authentication and onboarding"
---

# Tasks: Authentication and Onboarding

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-1-design.md)

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement Phase 1; not reviewed line by line.

**Tests**: Required by the constitution. Test tasks come before the code they cover, and must fail first.

`[P]` marks a task that can run beside others whose dependencies are met, because it touches different files. `[US1]` links a task to its user story. O1 to O11 are the [open points](spec.md#open-points).

## Phase 1: Setup

- [ ] T001 Add `reqwest` as the shared design describes to `crates/mobile-core/Cargo.toml`, and record reason, version and license in `specs/002-authentication/plan.md`
  - Covers: NFR-007.
  - Accepted when: `cargo deny check` passes with `deny.toml`, and the core builds for `aarch64-linux-android`.
- [ ] T002 Add the build settings for the API and the sign-in service to `apps/mobile/src-tauri/build.rs` and `apps/mobile/src-tauri/src/core.rs`
  - Depends on: T001. Covers: FR-006, NFR-007.
  - Accepted when: A build without them starts and answers `CAPABILITY_UNAVAILABLE` at sign-in, and a release build refuses an unencrypted address.

## Phase 2: Foundational

These block the stories.

- [ ] T003 [P] Write profile and access tests in `services/api/tests/people.rs`
  - Covers: FR-014, FR-016, FR-017, FR-019, FR-027, FR-028.
  - Accepted when: Tests fail first and cover every API case in the plan, including two people who ask for one username at the same moment.
- [ ] T004 Implement `POST /me` and `GET /me` in `services/api/src/people.rs`, and any change to the token check in `services/api/src/auth.rs`
  - Depends on: T003, a decision on O1 and O2. Covers: FR-014, FR-016, FR-017, FR-019, FR-027, FR-028.
  - Accepted when: T003 passes.
- [ ] T005 [P] Write session tests with a fake service in `crates/mobile-core/tests/session.rs`
  - Depends on: T001. Covers: FR-002, FR-006 to FR-012, FR-029, NFR-002.
  - Accepted when: Tests fail first and cover each service error, offline, slow answers, 20 requests with one renewal, and a stop before and after saving a renewed session.
- [ ] T006 [P] Write account tests in `crates/mobile-core/tests/accounts.rs`
  - Covers: FR-020 to FR-025.
  - Accepted when: Tests fail first and cover two accounts, the move of old records with a stop at each step, an old unfinished run, sign-out online and offline, and refusal during a run.
- [ ] T007 Implement the HTTP client in `crates/mobile-core/src/api.rs`
  - Depends on: T005. Covers: FR-010, NFR-001, NFR-007.
  - Accepted when: Its tests in T005 pass, and an emulator reaches the local API.
- [ ] T008 Implement the sign-in service calls and the session in `crates/mobile-core/src/session.rs`
  - Depends on: T007, a decision on O4. Covers: FR-001 to FR-004, FR-006 to FR-012, NFR-002.
  - Accepted when: T005 passes.
- [ ] T009 Implement account opening, the move of old records and sign-out in `crates/mobile-core/src/accounts.rs`
  - Depends on: T006, T008, a decision on O6, O7 and O10. Covers: FR-011, FR-020, FR-021, FR-023 to FR-025.
  - Accepted when: T006 passes.
- [ ] T010 Make the open account optional in `apps/mobile/src-tauri/src/core.rs` and `apps/mobile/src-tauri/src/bridge.rs`, with tests in `bridge.rs`
  - Depends on: T009, a decision on O3. Covers: FR-013, FR-020, FR-022.
  - Accepted when: An Android service gets no run when nobody is signed in, uses the signed-in account without a window, and the Phase 0 recording tests pass.
- [ ] T011 Add the seven commands in `apps/mobile/src-tauri/src/auth_commands.rs`, `apps/mobile/src-tauri/src/lib.rs`, `apps/mobile/src-tauri/build.rs` and `apps/mobile/src-tauri/capabilities/main.json`
  - Depends on: T004, T010. Covers: FR-029, NFR-001, NFR-002.
  - Accepted when: `app_status` reports all three states, and no reply contains a token.

**Checkpoint**: the whole flow works through commands, without screens.

## Phase 3: User Story 1 - Create an account with an email code (P1)

- [ ] T012 [US1] Write tests for the welcome, sign-up and code screens in `apps/mobile/src/features/auth/SignUp.test.ts` and `apps/mobile/src/features/auth/Code.test.ts`
  - Depends on: T011. Covers: FR-001 to FR-005, FR-030 to FR-033, NFR-005.
  - Accepted when: Tests fail first and cover offline, repeated taps, kept values, spoken errors and focus on the first wrong field.
- [ ] T013 [US1] Build the welcome, sign-up and code screens in `apps/mobile/src/features/auth/`, choose screens from the state in `apps/mobile/src/App.svelte`, and add text to `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: T012. Covers: FR-001 to FR-005, FR-030 to FR-033, NFR-003 to NFR-006.
  - Accepted when: T012 passes, and US1 scenarios 1 to 8 pass on an emulator with the local services.

## Phase 4: User Story 2 - Sign in and stay signed in (P1)

- [ ] T014 [US2] Write tests, then build the sign-in screen, in `apps/mobile/src/features/auth/SignIn.test.ts`, `apps/mobile/src/features/auth/SignIn.svelte` and `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: T013. Covers: FR-006, FR-007, FR-011, FR-030 to FR-033, NFR-003 to NFR-006.
  - Accepted when: Tests pass, and US2 scenarios 1 to 10 pass.
- [ ] T015 [US2] Test 20 forced restarts and the renewal against the real local service, and record the result in `specs/002-authentication/plan.md`
  - Depends on: T014. Covers: FR-008 to FR-010.
  - Accepted when: SC-002 and SC-003 are met, including a stop while a renewed session is saved.

## Phase 5: User Story 3 - Create a profile as an adult (P1)

- [ ] T016 [US3] Write tests, then build the new-profile screen with the draft terms, in `apps/mobile/src/features/auth/NewProfile.test.ts`, `apps/mobile/src/features/auth/NewProfile.svelte`, `apps/mobile/src/features/auth/Terms.svelte` and `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: T013. Covers: FR-013 to FR-019, FR-030 to FR-033, NFR-003 to NFR-006.
  - Accepted when: Tests pass, US3 scenarios 1 to 8 pass, and a captured request contains no birth date.

## Phase 6: User Story 4 - Keep each account's records apart (P1)

- [ ] T017 [US4] Test two accounts and an update from the Phase 0 build on an emulator, and record the result in `specs/002-authentication/plan.md`
  - Depends on: T014, T016. Covers: FR-020 to FR-022.
  - Accepted when: US4 scenarios 1 to 7 pass, with sign-out called as a command because its screen comes in T018, and SC-004 is met in `crates/mobile-core/tests/accounts.rs`.

## Phase 7: User Story 5 - Sign out (P2)

- [ ] T018 [US5] Write tests, then add sign-out with its confirmation, in `apps/mobile/src/features/auth/SignOut.test.ts`, `apps/mobile/src/features/auth/SignOut.svelte` and `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: T016. Covers: FR-023 to FR-026, FR-030, FR-032, NFR-003 to NFR-006.
  - Accepted when: Tests pass, US5 scenarios 1 to 5 and US3 scenario 9 pass, and sign-out is reachable from the new-profile screen and the signed-in screens.

## Phase 8: User Story 6 - Replace a forgotten password (P2)

- [ ] T019 [US6] Write tests, then build the forgotten-password screens, in `apps/mobile/src/features/auth/ResetPassword.test.ts`, `apps/mobile/src/features/auth/ResetPassword.svelte` and `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: T014. Covers: FR-003, FR-004, FR-012, FR-030 to FR-033, NFR-003 to NFR-006.
  - Accepted when: Tests pass, and US6 scenarios 1 to 5 pass, including a second try after a weak password.

## Phase 9: Checks across stories

- [ ] T020 [P] Extend `crates/mobile-core/tests/redaction.rs`, and search phone and server logs after the full test run
  - Depends on: T019. Covers: FR-015, NFR-001, NFR-002.
  - Accepted when: SC-005 and SC-006 are met.
- [ ] T021 Check every screen in both languages with TalkBack, at 320 dp width with 200% text, with the keyboard open and after rotation, and record the result in `specs/002-authentication/plan.md`
  - Depends on: T018, T019. Covers: NFR-003 to NFR-006, FR-031.
  - Accepted when: SC-007, SC-008 and SC-009 are met, or each exception is listed.
- [ ] T022 [P] Update `docs/IPC_CONTRACTS.md`, `docs/API_DESIGN.md`, `docs/SECURITY_MODEL.md` and `docs/FEATURE_CATALOG.md` with what was built
  - Depends on: T019. Covers: FR-002, FR-013, FR-028.
  - Accepted when: The documents name `profile_create`, the `/me` rules and the settled open points.
- [ ] T023 Run all checks in `docs/TEST_STRATEGY.md` and scenarios E1 and E14, and report what was not run
  - Depends on: T015, T017, T020, T021, T022. Covers: all requirements.
  - Accepted when: Each check passes or is listed as an exception. The hosted sign-in service is reported as not tested until one is chosen.

## Dependencies and order

- Setup, then Foundational, then the stories in the order above.
- T003 and T004 touch only `services/api/`, so they can run beside T005 to T009.
- User Stories 2 and 3 can run in parallel after T013, except for `apps/mobile/src/lib/i18n/index.ts`, which one task changes at a time.
- F02 to F05 can start their API work after T004 and their screens after T016.

## Smallest useful result

T001 to T017 let an adult sign up, stay signed in and keep their records. Sign-out and password reset must follow before anyone other than the owner uses the app.
