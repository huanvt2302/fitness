---
description: "Tasks for the profile and friend system"
---

# Tasks: Profile and Friend System

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-1-design.md)

**Tests**: Required by the constitution. Test tasks come before the code they cover.

`[P]` marks a task that can run at the same time as others whose dependencies are met, because it touches different files. `[US1]` links a task to its user story. **Covers** gives the requirements. A task is ticked only after its tests have run and passed.

## Phase 1: Foundation

- [ ] T001 Record an answer to each open point in `specs/003-friend-system/spec.md` and `specs/phase-1-design.md`
  - Depends on: nothing. Covers: OP-1 to OP-11.
  - Accepted when: Each point has an answer, and the requirements agree with it.
- [ ] T002 Apply the accepted changes to shared types in `crates/contracts/src/social.rs` and `crates/contracts/src/typescript.rs`, then regenerate `apps/mobile/src/lib/ipc/bindings.ts`
  - Depends on: T001. Covers: FR-002, FR-021, OP-6, OP-9.
  - Accepted when: `pnpm types:check` passes. If no type changes, this is written here.
- [ ] T003 [P] Implement the limits, with unit tests that control the time, in `services/api/src/limits.rs`
  - Depends on: nothing. Shared with 004, 005 and 006. Covers: FR-028.
  - Accepted when: Each limit in the design allows its last permitted use, refuses the next one with a waiting time, and counts people separately.
- [ ] T004 [P] Add missing cases for display name, bio and codes to `crates/domain/tests/social.rs`
  - Depends on: nothing. Covers: FR-001, FR-006, FR-021.
  - Accepted when: Both sides of each length limit, Vietnamese letters and control characters are covered.

## Phase 2: API

Needs the services in `services/api/compose.test.yml`. T005 to T015 share two files, so they run one at a time.

- [ ] T005 [US1] [US4] Write tests for search and viewing a person in `services/api/tests/people.rs`
  - Depends on: T001. Covers: FR-005, FR-006, FR-007, FR-009, FR-010, FR-018.
  - Accepted when: Tests fail before T006 and cover all nine viewers, `_` as a plain character, and people who turned off search or are being deleted.
- [ ] T006 [US1] [US4] Implement search, profile and picture link in `services/api/src/people.rs`
  - Depends on: T003, T005. Covers: FR-005, FR-006, FR-007, FR-009, FR-010, FR-024.
  - Accepted when: T005 passes.
- [ ] T007 [US1] [US2] Write tests for requests and lists in `services/api/tests/people.rs`
  - Depends on: T006. Covers: FR-011 to FR-015, FR-025.
  - Accepted when: Tests fail before T008 and cover send, cancel, accept, decline, repeats, requests in both directions at once, a third person, pages and a malformed page marker. One test compares every answer to the sender before and after a decline.
- [ ] T008 [US1] [US2] Implement requests and lists in `services/api/src/people.rs`
  - Depends on: T007. Covers: FR-011 to FR-015, FR-024, FR-025.
  - Accepted when: T007 passes 20 times in a row, including the simultaneous cases.
- [ ] T009 [US3] Write tests for removal and blocks in `services/api/tests/people.rs`
  - Depends on: T008. Covers: FR-016, FR-019, FR-020.
  - Accepted when: Tests fail before T010 and cover both directions, a block during an accept, unblocking by the wrong person, and the state after unblocking.
- [ ] T010 [US3] Implement removal and blocks in `services/api/src/people.rs`
  - Depends on: T009. Covers: FR-016, FR-019, FR-020, FR-024.
  - Accepted when: T009 passes, and no friendship, request or close-friend mark remains after a block.
- [ ] T011 [US7] [US8] Write tests for close friends and codes in `services/api/tests/people.rs`
  - Depends on: T010. Covers: FR-017, FR-018, FR-021, FR-022, FR-023.
  - Accepted when: Tests fail before T012 and cover the other person's view of a close-friend mark, each unusable code, the 10-code limit, a code after a pending or declined request, and two people using one code at once.
- [ ] T012 [US7] [US8] Implement close friends and codes in `services/api/src/people.rs`
  - Depends on: T011. Covers: FR-017, FR-018, FR-021, FR-022, FR-023.
  - Accepted when: T011 passes, only a hash is in the database, and no code appears in captured logs.
- [ ] T013 [US5] [US6] Write tests for `PATCH /me` and for `PUT` and `DELETE /me/avatar` in `services/api/tests/people.rs`, then implement them in `services/api/src/people.rs`
  - Depends on: T006. `POST /me` and `GET /me` belong to 002. Covers: FR-001, FR-003.
  - Accepted when: Tests cover invalid fields, clearing the bio, media that is missing, unfinished, attached or another person's, a 512-pixel square without metadata, and a deletion job for the old file.
- [ ] T014 [US2] [US8] Clear old requests and expired codes, with tests, in `services/api/src/jobs.rs`
  - Depends on: T008, T012. The job runner is shared with 004 and 006. Covers: FR-014, FR-021.
  - Accepted when: Tests just before and after each time limit pass, and OP-1 is followed.
- [ ] T015 Check that each profile and friend route has an entry for all nine viewers in `services/api/tests/people.rs`
  - Depends on: T013. Covers: FR-024, SC-001.
  - Accepted when: Removing one entry makes the test fail.

## Phase 3: Phone

T016 to T018 need `session.rs` and `api.rs` from 002.

- [ ] T016 Write tests against a local stand-in for the API in `crates/mobile-core/tests/social.rs`
  - Depends on: T002. Covers: FR-002, FR-025, FR-026, FR-027, FR-028.
  - Accepted when: Tests fail before T017 and cover the saved profile, offline use, a lost answer, a reached limit without a repeat, and invalid text refused before any call.
- [ ] T017 Implement profile and friend calls in `crates/mobile-core/src/social.rs`, and profile pictures in `crates/mobile-core/src/pictures.rs`
  - Depends on: T016. The picture part needs `uploads.rs` and `pictures.rs` from 004. Covers: FR-001 to FR-003, FR-005, FR-006, FR-012, FR-013, FR-015 to FR-017, FR-019 to FR-021, FR-026, FR-027, NFR-004.
  - Accepted when: T016 passes, and a test finds no name, search text or code in the logs.
- [ ] T018 Add the commands in `apps/mobile/src-tauri/src/social_commands.rs`, `apps/mobile/src-tauri/build.rs` and `apps/mobile/src-tauri/capabilities/main.json`, and serve `/avatar/{userId}/{avatarVersion}` in `apps/mobile/src-tauri/src/media_address.rs`
  - Depends on: T017. The address part needs `media_address.rs` from 004. Covers: FR-001, FR-003, FR-005, FR-006, FR-012 to FR-021.
  - Accepted when: Each profile, friend and invite command in `typescript.rs` answers, an unlisted command is refused, and the picture of a person who blocked the viewer gives 404.
- [ ] T019 [P] Add English and Vietnamese text in `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: T001. Covers: FR-004, FR-008, FR-009, FR-029, NFR-001.
  - Accepted when: The test finds the same keys in both languages, including one text for each field error.
- [ ] T020 [US1] [US2] [US8] Write tests, then build search, lists, requests and codes in `apps/mobile/src/features/Friends.svelte` and `apps/mobile/src/features/PeopleList.svelte`
  - Depends on: T018, T019. Covers: FR-008, FR-012, FR-013, FR-015, FR-021, FR-023, FR-025, FR-027, FR-030, NFR-003.
  - Accepted when: Tests cover loading, empty, offline and error states, quick taps, the next page and a code read one character at a time.
- [ ] T021 [US3] [US4] [US7] Write tests, then build the person screen and the close-friends list in `apps/mobile/src/features/Person.svelte` and `apps/mobile/src/features/PeopleList.svelte`
  - Depends on: T020. Covers: FR-009, FR-016 to FR-020, FR-025, FR-029, NFR-003.
  - Accepted when: Tests cover the actions offered for each relationship, both confirmations, cancelling them, and a person who became unavailable. The "Blocked people" screen is built in 006.
- [ ] T022 [US5] [US6] Write tests, then build viewing and editing in `apps/mobile/src/features/Profile.svelte`
  - Depends on: T020. The picture part needs 004. Covers: FR-001 to FR-004, FR-027, NFR-003.
  - Accepted when: Tests cover the saved copy with its mark, text kept after a failure, field errors, and setting, replacing and removing a picture.

## Phase 4: Close the feature

- [ ] T023 Run every acceptance scenario on an emulator and record the results in `specs/003-friend-system/validation.md`
  - Depends on: T014, T015, T021, T022, and the "Blocked people" screen from 006. Covers: SC-002 to SC-008, NFR-001 to NFR-003, NFR-005.
  - Accepted when: E2, E3 and E13 pass, as do force-stop, airplane mode, 320 dp, 200% text, TalkBack, both languages and both themes. Anything not run is listed as not run.
- [ ] T024 [P] Bring `docs/API_DESIGN.md`, `docs/IPC_CONTRACTS.md`, `docs/ARCHITECTURE.md`, `docs/DATABASE_SCHEMA.md` and `docs/FEATURE_CATALOG.md` in line with what was built
  - Depends on: T015, T018. Covers: FR-012, FR-015, FR-021.
  - Accepted when: Routes, commands, modules, clearing times and status match the code.
- [ ] T025 Run `./scripts/check-all.sh` and the Android build, and list what remains open in `specs/003-friend-system/validation.md`
  - Depends on: T023, T024. Covers: all requirements.
  - Accepted when: All checks pass, or each exception is listed.

## Dependencies and order

- T001 blocks everything that follows an open point. T003 and T004 can start at once.
- The API tasks do not need the phone tasks. Phone core work can start once T002 is done, against the stand-in.
- User Story 6 is the only story that waits for 004. Unblocking on the phone waits for the screen in 006.
- `people.rs`, `limits.rs`, `jobs.rs`, `social.rs`, `pictures.rs`, `i18n/index.ts`, `build.rs` and `main.json` are also changed by other Phase 1 features. Only one task may change each file at a time.

## Smallest useful result

T001 to T010 and T016 to T021, leaving close friends and codes out of the phone tasks, let two people find each other, become friends, and remove or block each other. T015 must still pass before anyone outside the team uses it.
