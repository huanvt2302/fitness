---
description: "Tasks for authentication and onboarding"
---

# Tasks: Authentication and Onboarding

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-1-design.md)

**Tests**: Required by the constitution. Test tasks come before the code they cover, and must fail first.

`[P]` marks a task that can run beside others whose dependencies are met, because it touches different files. `[US1]` links a task to its user story. **Covers** gives the requirements. R1 to R31 are the settled rules of the design. A task is ticked only after its tests have run and passed. Results of checks are written to `specs/002-authentication/validation.md`.

## Phase 1: Setup

- [ ] T001 Add `reqwest` as the shared design describes to `crates/mobile-core/Cargo.toml`, and record version and license in `specs/002-authentication/plan.md`
  - Depends on: none. Covers: NFR-007.
  - Accepted when: `cargo deny check` passes, and the core builds for `aarch64-linux-android`.
- [ ] T002 Add the build settings for the API, the sign-in service and the Google client ID to `apps/mobile/src-tauri/build.rs` and `apps/mobile/src-tauri/src/core.rs`
  - Depends on: T001. Covers: FR-006, NFR-007.
  - Accepted when: A build without them starts and answers `CAPABILITY_UNAVAILABLE` at sign-in, and a release build refuses an unencrypted address.

## Phase 2: Foundational

These block the stories.

- [ ] T003 [P] Write profile and access tests in `services/api/tests/people.rs`
  - Depends on: none. Covers: FR-013, FR-015, FR-016, FR-018, FR-027, FR-028.
  - Accepted when: Tests fail first and cover every API case in the plan, including two people who ask for one username at the same moment.
- [ ] T004 Implement `POST /me` and `GET /me` in `services/api/src/people.rs`
  - Depends on: T003. Covers: FR-013, FR-015, FR-016, FR-018, FR-027, FR-028.
  - Accepted when: T003 passes, with 404 for no profile, 409 `account`/`deleting`, and 422 `termsVersion`/`unknown`.
- [ ] T005 [P] Write session tests with a fake service in `crates/mobile-core/tests/session.rs`
  - Depends on: T001. Covers: FR-002, FR-005 to FR-010, FR-012, FR-028, FR-029, NFR-002.
  - Accepted when: Tests fail first and cover a fresh nonce for each attempt, each refusal in R2, an unknown answer, 502 without problem details, offline, slow answers, 20 requests with one renewal, and a stop before and after saving a renewed session.
- [ ] T006 [P] Write account tests in `crates/mobile-core/tests/accounts.rs`
  - Depends on: T001. Covers: FR-010, FR-011, FR-019 to FR-024.
  - Accepted when: Tests fail first and cover two accounts, the move of old records with a stop at each step, sign-out online and offline, refusal during a run, a session that ends during a run, and unsent posts kept for the same account and deleted before another.
- [ ] T007 Implement the HTTP client in `crates/mobile-core/src/api.rs`
  - Depends on: T005. Covers: FR-006, FR-009, NFR-001, NFR-007.
  - Accepted when: Its tests in T005 pass, and an emulator reaches the local API.
- [ ] T008 Implement the sign-in service calls and the session in `crates/mobile-core/src/session.rs`
  - Depends on: T007. Covers: FR-002, FR-005 to FR-010, FR-012, FR-028, NFR-002.
  - Accepted when: T005 passes, also against the local service in `services/dev/`.
- [ ] T009 Implement account opening, the move of old records, sign-out and the end of a session in `crates/mobile-core/src/accounts.rs`
  - Depends on: T006, T008. Covers: FR-010, FR-011, FR-019, FR-020, FR-022 to FR-024.
  - Accepted when: T006 passes, and SC-004 is met there.
- [ ] T010 Make the open account optional in `apps/mobile/src-tauri/src/core.rs` and `apps/mobile/src-tauri/src/bridge.rs`, with tests in `bridge.rs`
  - Depends on: T009. Covers: FR-011, FR-019, FR-021.
  - Accepted when: An Android service gets no run when no account is open, uses the open account without a window, and the Phase 0 recording tests pass.
- [ ] T011 [P] Show Google's sheet and clear the remembered choice in `plugins/android-platform/android/` and `plugins/android-platform/src/lib.rs`, with an instrumented test
  - Depends on: none. Covers: FR-003, FR-004, FR-026.
  - Accepted when: The result, a closed sheet and "not available" are told apart, no token is logged, and version and license of the new libraries are recorded in `specs/002-authentication/plan.md`.
- [ ] T012 Add `auth_sign_in_google`, `auth_sign_out` and `profile_create` in `apps/mobile/src-tauri/src/auth_commands.rs`, `apps/mobile/src-tauri/build.rs` and `apps/mobile/src-tauri/capabilities/main.json`, with the debug stand-in for Google
  - Depends on: T002, T004, T010, T011. Covers: FR-001, FR-003, FR-004, FR-026, FR-029, NFR-001, NFR-002, NFR-008.
  - Accepted when: `app_status` reports all three states, a closed sheet gives `null`, no reply contains a token, and a release build does not contain the stand-in.

**Checkpoint**: the whole flow works through commands, without screens.

## Phase 3: User Story 1 - Sign in with Google (P1)

- [ ] T013 [US1] Write tests, then build the welcome screen in `apps/mobile/src/features/auth/`, choose screens from the state in `apps/mobile/src/App.svelte`, and add text to `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: T012. Covers: FR-001 to FR-004, FR-006, FR-010, FR-028, FR-030, FR-032, NFR-003 to NFR-006.
  - Accepted when: Tests cover each message, a closed sheet and repeated taps, and US1 scenarios pass on an emulator with the local services.

## Phase 4: User Story 2 - Stay signed in (P1)

- [ ] T014 [US2] Test 20 forced restarts and the renewal against the local service, and record the result
  - Depends on: T013. Covers: FR-007 to FR-011.
  - Accepted when: US2 scenarios pass, and SC-002 and SC-003 are met, including a stop while a renewed session is saved.

## Phase 5: User Story 3 - Create a profile as an adult (P1)

- [ ] T015 [US3] Write tests, then build the new-profile screen with the draft terms in `apps/mobile/src/features/auth/` and `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: T013. Covers: FR-012 to FR-018, FR-029 to FR-032, NFR-003 to NFR-006.
  - Accepted when: Tests pass, US3 scenarios 1 to 8 and 10 pass, and a captured request contains no birth date.

## Phase 6: User Story 4 - Keep each account's records apart (P1)

- [ ] T016 [US4] Test two accounts and an update from the Phase 0 build on an emulator, and record the result
  - Depends on: T014, T015. Covers: FR-019 to FR-021.
  - Accepted when: US4 scenarios pass, with sign-out called as a command because its dialog comes in T017.

## Phase 7: User Story 5 - Sign out (P2)

- [ ] T017 [US5] Write tests, then add sign-out with its confirmation in `apps/mobile/src/features/auth/` and `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: T015. Covers: FR-022 to FR-026, FR-030, FR-032, NFR-003 to NFR-006.
  - Accepted when: Tests pass, US5 scenarios and US3 scenario 9 pass, and sign-out is reachable from the new-profile screen and from Settings (006).

## Phase 8: Check the whole feature

- [ ] T018 [P] Extend `crates/mobile-core/tests/redaction.rs`, and search phone and server logs after the full test run
  - Depends on: T017. Covers: FR-014, NFR-001, NFR-002.
  - Accepted when: SC-005 and SC-006 are met.
- [ ] T019 Check every screen in both languages with TalkBack, at 320 dp width with 200% text, with the keyboard open and after rotation, and record the result
  - Depends on: T017. Covers: FR-031, NFR-003 to NFR-006.
  - Accepted when: SC-007, SC-008 and SC-009 are met, or each exception is listed.
- [ ] T020 [P] Compare the F01 rows in `docs/IPC_CONTRACTS.md`, `docs/API_DESIGN.md`, `docs/SECURITY_MODEL.md` and `docs/ANDROID_INTEGRATION.md` with what was built, and correct them
  - Depends on: T017. Covers: FR-001, FR-012, FR-028.
  - Accepted when: The documents match the code.
- [ ] T021 Final check: run all checks in `docs/TEST_STRATEGY.md` and scenarios E1 and E14, and record a result for SC-001, SC-002, SC-003, SC-004, SC-005, SC-006, SC-007, SC-008, SC-009 and SC-010
  - Depends on: T014, T016, T018, T019, T020. Covers: all requirements.
  - Accepted when: Each criterion is met or listed as an exception. SC-010 needs a phone and the owner's Google client ID, and is reported as not run without them.

## Dependencies and order

- Setup, then Foundational, then the stories in the order above.
- T003 and T004 touch only `services/api/`, and T011 only the plugin, so they can run beside T005 to T009.
- 003 to 006 can start their API work after T004 and their screens after T015.
- The recent sign-in check in `services/api/src/auth.rs` belongs to 006, the access matrix to 003.

## Smallest useful result

T001 to T016 let an adult sign in, stay signed in and keep their records. Sign-out must follow before anyone other than the owner uses the app.
