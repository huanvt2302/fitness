---
description: "Tasks for private photo sharing"
---

# Tasks: Private Photo Sharing

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared Phase 1 design](../phase-1-design.md)

**Tests**: Required by the constitution. Test tasks come before the code they cover, and must fail first.

`[P]` marks a task that can run at the same time as others whose dependencies are met, because it touches different files. `[US1]` links a task to its user story. **Covers** gives the requirement. R1 to R31 are the settled rules of the design. A task is ticked only after its tests have run and passed. Results of checks are written to `specs/004-private-photo-sharing/validation.md`.

Kotlin paths are shortened: `<kotlin>` is `plugins/android-platform/android/src/main/java/vn/fluxion/fitnesscircle/platform`, and `<kotlin-test>` is the same package under `src/androidTest`.

**Needs first**: the limits, the job loop and the access matrix (T001 to T003 of 003), and the `/me` routes (T004 of 002).

## Phase 1: Server

These block the stories.

- [ ] T001 Write tests for creating, reading, changing and deleting a post in `services/api/tests/posts.rs`
  - Depends on: none. Covers: FR-008, FR-009, FR-014, FR-019, FR-021, FR-022, FR-027 to FR-031, NFR-004.
  - Accepted when: Tests fail first. They cover each audience, a repeated ID, an ID used by another author (409 without fields, after all other checks), the ID of a deleted or removed post (404), pictures that are missing, foreign, not ready or already used (422 `mediaIds`/`notReady`), and a change by a friend (403).
- [ ] T002 Implement `POST /posts` and `GET`, `PATCH`, `DELETE /posts/{id}` in `services/api/src/posts.rs`, with one function that builds a `Post`, and their entries in `services/api/tests/matrix.rs`
  - Depends on: T001. Covers: FR-008, FR-009, FR-014, FR-019, FR-021, FR-022, FR-027 to FR-031.
  - Accepted when: T001 passes, and the audience is present only in answers to the author.
- [ ] T003 [P] Write tests for deleting an unused picture, upload limits and clean-up jobs in `services/api/tests/media.rs`
  - Depends on: none. Covers: FR-016, FR-018, FR-020, FR-021, FR-030, NFR-005, NFR-006.
  - Accepted when: Tests fail first. They cover a picture in use, another owner, a person without a profile and one being deleted, 24 hours passed, a storage failure that is repeated, a job run twice, and a stop between storing the finished picture and saving its record. The Phase 0 tests still pass.
- [ ] T004 Implement `DELETE /media/{id}`, the upload limit, the profile check on all media routes and the delete job before storing in `services/api/src/media.rs`, with their entries in `services/api/tests/matrix.rs`
  - Depends on: T003. Covers: FR-016, FR-018, FR-021, NFR-006.
  - Accepted when: The matching T003 tests pass.
- [ ] T005 Implement the jobs that delete a stored file, remove unused pictures and erase a deleted post in `services/api/src/jobs.rs`
  - Depends on: T002, T003. Covers: FR-020, FR-030, NFR-006.
  - Accepted when: The remaining T003 tests pass, a deleted post leaves no file, caption, comment or reaction, `uploads/{id}` is gone too, and the empty post record is removed after 30 days and not before.

## Phase 2: User Story 1 - Publish a picture to a chosen audience (P1)

**Independent Test**: publish a picture with invented location data and check the stored post and file.

- [ ] T006 [P] [US1] Write instrumented tests for preparing a picture in `<kotlin-test>/PicturesTest.kt`
  - Depends on: none. Covers: FR-003 to FR-005, NFR-005.
  - Accepted when: Tests fail first. They cover rotation, 2048 px, invented GPS data, HEIC, transparency, a very large picture and an unreadable file.
- [ ] T007 [US1] Implement the picker and decoding in `<kotlin>/Pictures.kt`, and connect them in `<kotlin>/PlatformPlugin.kt` and `plugins/android-platform/src/lib.rs`
  - Depends on: T006. Covers: FR-001, FR-003 to FR-005.
  - Accepted when: T006 passes, the manifest has no photo permission, and a closed picker returns "nothing chosen" instead of an error.
- [ ] T008 [P] [US1] Write queue tests with a fake API, clock and folder in `crates/mobile-core/tests/uploads.rs`
  - Depends on: none. Covers: FR-004, FR-006, FR-009, FR-011, FR-013 to FR-017, FR-020, FR-021.
  - Accepted when: Tests fail first. They stop the queue after each step and start it again, lose each answer once, and cover repeated publish, server wait time, 502 without problem details, 422 `mediaIds` with one new upload, 404 for a deleted post, 30 days, cancel before and after sending, full storage, clean-up at start that keeps the files of waiting posts, sign-out, and a session that ended by itself for the same and for another account.
- [ ] T009 [US1] Implement drafts and sending a post in `crates/mobile-core/src/uploads.rs`
  - Depends on: T008. Covers: FR-006, FR-009, FR-011, FR-014, FR-021.
  - Accepted when: The draft, publish and repeat tests in T008 pass, nothing is sent before the pending post is saved, and a file transfer has its own limit of 5 minutes.
- [ ] T010 [US1] Add `media_pick`, `media_discard`, `post_publish` and `post_pending` in `apps/mobile/src-tauri/src/post_commands.rs`, `apps/mobile/src-tauri/build.rs` and `apps/mobile/src-tauri/capabilities/main.json`
  - Depends on: T007, T009. Covers: FR-001, FR-006, FR-011, FR-012.
  - Accepted when: Each command answers with its contract type, and a command that is not listed is still refused.
- [ ] T011 [US1] Serve draft pictures in `apps/mobile/src-tauri/src/media_address.rs`, and add only this address to `img-src` in `apps/mobile/src-tauri/tauri.conf.json`
  - Depends on: T009. Covers: FR-024.
  - Accepted when: Tests show the draft of the open account, and "not found" for another account, an unknown ID and a path that tries to leave the folder. Answers carry `Cache-Control: no-store`.
- [ ] T012 [US1] Write component tests, then the compose screen in `apps/mobile/src/features/feed/Compose.svelte` and `Compose.test.ts` with text in `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: T010, T011. Covers: FR-005 to FR-007, FR-009, FR-010, FR-014, NFR-002, NFR-003.
  - Accepted when: Tests cover the starting audience, unknown default, repeated taps, kept text after an error and both languages. No path leads here from a finished workout.

**Checkpoint**: a picture can be published and is stored privately.

## Phase 3: User Story 2 - Only the chosen people see the picture (P1)

**Independent Test**: request one post for each audience as each of the nine viewers.

- [ ] T013 [P] [US2] Write tests for viewing and saved copies in `crates/mobile-core/tests/pictures.rs`
  - Depends on: none. Covers: FR-022, FR-023, FR-025, NFR-001.
  - Accepted when: Tests fail first. They cover permitted, refused with the copy deleted, 401, 429 and 5xx with the copy kept, offline with and without a copy, the 100 MB limit, sign-out, a session that ended by itself, and logs without links.
- [ ] T014 [US2] Implement permission checks and saved copies in `crates/mobile-core/src/pictures.rs`
  - Depends on: T013. Covers: FR-022, FR-023, FR-025, NFR-001.
  - Accepted when: T013 passes, and the API is asked at every view while there is a connection.
- [ ] T015 [US2] Serve post pictures in `apps/mobile/src-tauri/src/media_address.rs`, and read a post through `crates/mobile-core/src/social.rs` with `post_get`
  - Depends on: T002, T011, T014. Covers: FR-022 to FR-024.
  - Accepted when: The interface receives a picture or "not found", never a link or storage key.
- [ ] T016 [US2] Write component tests, then the picture view in `apps/mobile/src/features/feed/PostPicture.svelte` and `PostPicture.test.ts`
  - Depends on: T015. Covers: FR-026, NFR-002, NFR-003.
  - Accepted when: Tests cover loading, shown, offline and unavailable, a reserved space, and the TalkBack name in both languages.

## Phase 4: User Story 3 - The post arrives once (P1)

**Independent Test**: publish in airplane mode, force-stop, reconnect and open the app.

- [ ] T017 [US3] Implement retry, recovery at start, failure reasons, cancel and clean-up in `crates/mobile-core/src/uploads.rs`
  - Depends on: T004, T009. Covers: FR-004, FR-013 to FR-017, FR-020.
  - Accepted when: All T008 tests pass.
- [ ] T018 [US3] Add `post_retry` and `post_cancel` in `apps/mobile/src-tauri/src/post_commands.rs`
  - Depends on: T010, T017. Covers: FR-012, FR-015, FR-016.
  - Accepted when: Both answer with their contract types, and `post_pending` shows the new state directly afterwards.
- [ ] T019 [US3] Write component tests, then the list of unsent posts in `apps/mobile/src/features/feed/PendingPosts.svelte` and `PendingPosts.test.ts`
  - Depends on: T018. Covers: FR-012, FR-015, FR-016, NFR-002, NFR-003.
  - Accepted when: Tests cover waiting, uploading and failed with a translated reason, a change that arrives while the list is open, retry, and cancel with confirmation. Changes are announced to TalkBack.

## Phase 5: User Story 4 - Change or delete a post (P2)

**Independent Test**: narrow the audience and check that a friend is refused, then delete.

- [ ] T020 [US4] Add tests in `crates/mobile-core/tests/social.rs`, then changing and deleting in `crates/mobile-core/src/social.rs`, with `post_update` and `post_delete` in `apps/mobile/src-tauri/src/post_commands.rs`
  - Depends on: T002, T015, T017. Covers: FR-028 to FR-030, FR-032.
  - Accepted when: Tests cover offline, a repeated delete, removal of the saved copy, and a waiting post with the same ID.
- [ ] T021 [US4] Write component tests, then editing and deleting in `apps/mobile/src/features/feed/EditPost.svelte` and `EditPost.test.ts`
  - Depends on: T020. Covers: FR-028, FR-030, FR-032, NFR-002, NFR-003.
  - Accepted when: Tests cover kept text while offline, removing a caption, the audience in words, and the text about copies that cannot be recalled.

## Phase 6: User Story 5 - Take a picture (P2)

**Independent Test**: take a picture with the emulator's simulated camera and publish it.

- [ ] T022 [US5] Add tests in `<kotlin-test>/PicturesTest.kt`, then the camera in `<kotlin>/Pictures.kt`, and `media_capture` in `apps/mobile/src-tauri/src/post_commands.rs` with its button in `apps/mobile/src/features/feed/Compose.svelte`
  - Depends on: T007, T012. Covers: FR-002 to FR-004.
  - Accepted when: US5 scenarios pass, the manifest has no camera permission, and no original remains after success, cancel or the next start.

## Phase 7: Check the whole feature

- [ ] T023 Run every acceptance scenario and E4, E5, E6, E13 and E14 on an emulator, and record the results
  - Depends on: T005, T016, T019, T021, T022. Covers: FR-001 to FR-032, NFR-001 to NFR-006.
  - Accepted when: Each scenario has a result, including 20 forced stops, TalkBack, 320 dp with text at 200%, and both languages. A check that was not run is recorded as not run.
- [ ] T024 Test the picker, camera and publishing on a physical phone, and record the model and result in `docs/DEVICE_COMPATIBILITY.md`
  - Depends on: T023, a phone and working photo storage (D5). Covers: FR-001, FR-002, FR-013.
  - Accepted when: The model has a dated result. No other model is described as supported.
- [ ] T025 [P] Compare the F04 parts of `docs/IPC_CONTRACTS.md`, `docs/API_DESIGN.md`, `docs/DATABASE_SCHEMA.md` and `docs/ANDROID_INTEGRATION.md` with what was built, and correct them
  - Depends on: T022. Covers: FR-013, FR-014, FR-024.
  - Accepted when: The documents match the code, and the known limits are recorded.
- [ ] T026 Final check: run `./scripts/check-all.sh` and the Android build, and record a result for SC-001, SC-002, SC-003, SC-004, SC-005, SC-006, SC-007 and SC-008
  - Depends on: T023, T025. T024 is reported separately when no phone or storage is available. Covers: all requirements.
  - Accepted when: Each criterion is met or listed as an exception, and all checks pass.

## Dependencies and order

T001 to T005 come first. User Story 1 follows. User Story 2 and User Story 3 can then run at the same time. User Story 4 needs both. User Story 5 needs only User Story 1. Within one file, tasks run in number order.

`posts.rs`, `jobs.rs`, `matrix.rs`, `social.rs`, `build.rs`, `main.json` and `i18n/index.ts` are also changed by other Phase 1 features. Only one task may change each file at a time.

## Smallest useful result

T001 to T019 let a person publish a picture once and show it only to the chosen people. Changing and deleting (T020, T021) must follow before anyone other than the owner uses the app.
