---
description: "Tasks for the profile and friend system"
---

# Tasks: Profile and Friend System

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-1-design.md)

**Tests**: Required by the constitution. Test tasks come before the code they cover, and must fail first.

`[P]` marks a task that can run at the same time as others whose dependencies are met, because it touches different files. `[US1]` links a task to its user story. **Covers** gives the requirements. R1 to R31 are the settled rules of the design. A task is ticked only after its tests have run and passed. Results of checks are written to `specs/003-friend-system/validation.md`.

## Phase 1: Foundation for every feature

These three are built once here and used by 002 and 004 to 006.

- [ ] T001 [P] Implement the limits, with unit tests that control the time, in `services/api/src/limits.rs`
  - Depends on: none. Covers: FR-028.
  - Accepted when: Each limit in the design allows its last permitted use, refuses the next one with `Retry-After`, counts people separately, counts addresses for requests without a valid token, and trusts `CF-Connecting-IP` only when that is switched on.
- [ ] T002 [P] Implement the loop that runs due jobs in `services/api/src/jobs.rs`, started from `services/api/src/main.rs`, with tests in `services/api/tests/people.rs`
  - Depends on: none. The kinds of job belong to 004, 005 and 006. Covers: FR-014, FR-021.
  - Accepted when: Tests cover two loops at once without double work, growing delays, a job that keeps running at least once a day after more than 10 failures (R13), and a log line with only kind and attempt for each failure.
- [ ] T003 [P] Write the access matrix in `services/api/tests/matrix.rs` (R31)
  - Depends on: none. Each feature adds the entries of its routes in the task that builds them. Covers: FR-024, SC-001.
  - Accepted when: It lists every method and path once, with a result for the nine viewers, for a person without a profile and for a person being deleted, and fails when an entry is removed.

## Phase 2: API

Needs the services in `services/api/compose.test.yml`. T004 to T013 share two files, so they run one at a time.

- [ ] T004 [US1] [US4] Write tests for search, viewing a person and their picture link in `services/api/tests/people.rs`
  - Depends on: T003. Covers: FR-005 to FR-007, FR-009, FR-010, FR-018.
  - Accepted when: Tests fail before T005 and cover `_` as a plain character, both sides of a block, and people who turned off search or are being deleted.
- [ ] T005 [US1] [US4] Implement search, profile and picture link in `services/api/src/people.rs`, with their entries in the matrix
  - Depends on: T001, T004. Covers: FR-005 to FR-007, FR-009, FR-010, FR-024.
  - Accepted when: T004 passes.
- [ ] T006 [US1] [US2] Write tests for requests and lists in `services/api/tests/people.rs`
  - Depends on: T005. Covers: FR-011 to FR-015, FR-025.
  - Accepted when: Tests fail before T007 and cover send, cancel, accept, decline, repeats by either person, requests in both directions at once, a third person, order, pages and a malformed page marker. One test compares every answer to the sender for a pending and a declined request, also after cancelling and sending again.
- [ ] T007 [US1] [US2] Implement requests and lists in `services/api/src/people.rs`, with their entries in the matrix
  - Depends on: T006. Covers: FR-011 to FR-015, FR-024, FR-025.
  - Accepted when: T006 passes 20 times in a row, including the simultaneous cases.
- [ ] T008 [US3] Write tests for removal and blocks in `services/api/tests/people.rs`
  - Depends on: T007. Covers: FR-015, FR-016, FR-019, FR-020.
  - Accepted when: Tests fail before T009 and cover both directions, a block during an accept, repeated blocking and unblocking, mutual blocks, one's own blocked list only, and the state after unblocking.
- [ ] T009 [US3] Implement removal and blocks in `services/api/src/people.rs`, with their entries in the matrix
  - Depends on: T008. Covers: FR-016, FR-019, FR-020, FR-024.
  - Accepted when: T008 passes, and no friendship, request or close-friend mark remains after a block.
- [ ] T010 [US7] [US8] Write tests for close friends and codes in `services/api/tests/people.rs`
  - Depends on: T009. Covers: FR-017, FR-018, FR-021 to FR-023.
  - Accepted when: Tests fail before T011 and cover the other person's view of a close-friend mark, each unusable code, a friend's code, the 10-code limit with field `code`/`limit`, cancelling all codes, a code after a pending or declined request, and two people using one code at once.
- [ ] T011 [US7] [US8] Implement close friends and codes in `services/api/src/people.rs`, with their entries in the matrix
  - Depends on: T010. Covers: FR-017, FR-018, FR-021 to FR-024.
  - Accepted when: T010 passes, only a hash is in the database, and no code appears in captured logs.
- [ ] T012 [US5] [US6] Write tests for every field of `PATCH /me` and for `PUT` and `DELETE /me/avatar` in `services/api/tests/people.rs`, then implement them in `services/api/src/people.rs`, with their entries in the matrix
  - Depends on: T005. `POST /me` and `GET /me` belong to 002; the switches for `searchable` and `defaultVisibility` belong to 006. Covers: FR-001, FR-003.
  - Accepted when: Tests cover invalid fields, clearing the bio, search from the next request after `searchable` changes, an unknown audience, media that is missing, unfinished, attached or another person's, a repeat, a 512-pixel square without metadata, and a deletion job for the old file.
- [ ] T013 [US2] [US8] Clear old requests and expired codes, with tests, in `services/api/src/jobs.rs`
  - Depends on: T002, T007, T011. Covers: FR-014, FR-021.
  - Accepted when: Tests just before and just after each time limit pass, and pending and declined requests of the same age go together.

## Phase 3: Phone

T014 to T016 need `session.rs` and `api.rs` from 002.

- [ ] T014 Write tests against a local stand-in for the API in `crates/mobile-core/tests/social.rs`
  - Depends on: none. Covers: FR-002, FR-025 to FR-028.
  - Accepted when: Tests fail before T015 and cover the saved profile, offline use, a lost answer, a reached limit without a repeat, and invalid text refused before any call.
- [ ] T015 Implement profile and friend calls in `crates/mobile-core/src/social.rs`, and profile pictures in `crates/mobile-core/src/pictures.rs`
  - Depends on: T014. The picture part needs `uploads.rs` and `pictures.rs` from 004. Covers: FR-001 to FR-003, FR-005, FR-006, FR-012, FR-013, FR-015 to FR-017, FR-019 to FR-021, FR-026, FR-027, NFR-004.
  - Accepted when: T014 passes, and a test finds no name, search text or code in the logs.
- [ ] T016 Add the commands in `apps/mobile/src-tauri/src/social_commands.rs`, `apps/mobile/src-tauri/build.rs` and `apps/mobile/src-tauri/capabilities/main.json`, and serve `/avatar/{userId}/{avatarVersion}` in `apps/mobile/src-tauri/src/media_address.rs`
  - Depends on: T015. The address part needs `media_address.rs` from 004. Covers: FR-001, FR-003, FR-005, FR-006, FR-012 to FR-021.
  - Accepted when: Each profile, friend and invite command in `crates/contracts/src/typescript.rs` answers, an unlisted command is refused, and the picture of a person who blocked the viewer gives 404.
- [ ] T017 [P] Add English and Vietnamese text in `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: none. Covers: FR-004, FR-008, FR-009, FR-029, NFR-001.
  - Accepted when: The test finds the same keys in both languages, including one text for each field error.
- [ ] T018 [US1] [US2] [US8] Write tests, then build search, lists, requests and codes in `apps/mobile/src/features/friends/Friends.svelte` and `apps/mobile/src/features/friends/PeopleList.svelte`
  - Depends on: T016, T017. Covers: FR-008, FR-012, FR-013, FR-015, FR-021, FR-023, FR-025, FR-027, FR-030, NFR-003.
  - Accepted when: Tests cover loading, empty, offline and error states, quick taps, the next page, cancelling all codes after a confirmation, and a code read one character at a time.
- [ ] T019 [US3] [US4] [US7] Write tests, then build the person screen and the close-friends list in `apps/mobile/src/features/friends/Person.svelte` and `apps/mobile/src/features/friends/PeopleList.svelte`
  - Depends on: T018. Covers: FR-009, FR-010, FR-016 to FR-020, FR-025, FR-029, NFR-003.
  - Accepted when: Tests cover the actions offered for each relationship, both confirmations, cancelling them, and a person who became unavailable. The "Blocked people" screen is built in 006, the person's posts and the report form in 005.
- [ ] T020 [US5] [US6] Write tests, then build viewing and editing in `apps/mobile/src/features/profile/Profile.svelte`
  - Depends on: T018. The picture part needs 004. Covers: FR-001 to FR-004, FR-027, NFR-003.
  - Accepted when: Tests cover the saved copy with its mark, text kept after a failure, field errors, and setting, replacing and removing a picture.

## Phase 4: Check the whole feature

- [ ] T021 Run every acceptance scenario on an emulator and record the results
  - Depends on: T012, T013, T019, T020, and the "Blocked people" screen from 006. Covers: NFR-001 to NFR-003, NFR-005.
  - Accepted when: E2, E3 and E13 pass, as do force-stop, airplane mode, 320 dp, 200% text, TalkBack, both languages and both themes. Anything not run is listed as not run.
- [ ] T022 [P] Compare the F02 and F03 rows in `docs/API_DESIGN.md`, `docs/IPC_CONTRACTS.md`, `docs/ARCHITECTURE.md` and `docs/DATABASE_SCHEMA.md` with what was built, and correct them
  - Depends on: T013, T016. Covers: FR-012, FR-015, FR-021.
  - Accepted when: Routes, commands, modules and clearing times match the code.
- [ ] T023 Final check: run `./scripts/check-all.sh` and the Android build, and record a result for SC-001, SC-002, SC-003, SC-004, SC-005, SC-006, SC-007 and SC-008
  - Depends on: T003, T021, T022. Covers: all requirements.
  - Accepted when: Each criterion is met or listed as an exception, and all checks pass.

## Dependencies and order

- T001 to T003 can start at once. The other features wait for them only where they use them.
- The API tasks do not need the phone tasks. Phone core work can start against the stand-in.
- User Story 6 is the only story that waits for 004. Unblocking on the phone waits for the screen in 006.
- `people.rs`, `jobs.rs`, `social.rs`, `pictures.rs`, `i18n/index.ts`, `build.rs`, `main.json` and `matrix.rs` are also changed by other Phase 1 features. Only one task may change each file at a time.

## Smallest useful result

T001 to T009 and T014 to T019, leaving close friends and codes out of the phone tasks, let two people find each other, become friends, and remove or block each other.
