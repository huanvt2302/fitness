---
description: "Tasks for the private social feed"
---

# Tasks: Private Social Feed

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-1-design.md)

**Status**: Open. No task has started.

**Tests**: Required by the constitution. Test tasks come before the code they cover.

`[P]` marks a task that can run at the same time as others whose dependencies are met, because it touches different files. `[US1]` links a task to its user story. **Covers** gives the requirement.

**Needs first**: the API start and `Member` check (002), relationships (003), and creating posts (004). API tests can insert this data themselves.

## Phase 1: Feed on the server (US1)

- [ ] T001 [US1] Write feed and single-post tests in `services/api/tests/posts.rs`
  - Depends on: none. Covers: FR-001 to FR-004, NFR-001.
  - Accepted when: Tests fail first and cover nine viewers, three audiences, 45 posts with new ones between pages, a bad cursor, a post by a person being deleted and `visibility` for authors only.
- [ ] T002 [US1] Build `Post` in one function, and add `GET /feed` and `GET /posts/{id}` in `services/api/src/posts.rs`
  - Depends on: T001. Covers: FR-001 to FR-004, FR-010.
  - Accepted when: T001 passes, and the query plan with 10,000 synthetic posts by strangers does not check each of them.

## Phase 2: Comments, reactions and hiding on the server (US2, US6)

- [ ] T003 [US2] Write comment and reaction tests in `services/api/tests/posts.rs`
  - Depends on: T002. Covers: FR-004, FR-006 to FR-010, NFR-001.
  - Accepted when: Tests fail first and cover nine viewers, a repeated and a conflicting ID, text limits, paging, who may delete, a blocked commenter, and counts equal to the list.
- [ ] T004 [US2] Add the comment and reaction routes in `services/api/src/interactions.rs`
  - Depends on: T003. Covers: FR-006 to FR-010.
  - Accepted when: T003 passes, and the comment limit answers 429 with `Retry-After`.
- [ ] T005 [US6] Write tests for hiding, then add both routes, in `services/api/tests/posts.rs` and `services/api/src/posts.rs`
  - Depends on: T002. Covers: FR-001, FR-011, NFR-001.
  - Accepted when: The tests failed first and pass, also for repeats, undo, another viewer and one's own post (409).

## Phase 3: Reports on the server (US3, US4)

- [ ] T006 [US3] Write report tests in `services/api/tests/posts.rs`
  - Depends on: T004. Covers: FR-004, FR-012, FR-013, NFR-001.
  - Accepted when: Tests fail first and cover the three targets, nine viewers, a target that cannot be seen, oneself, a repeat and text limits.
- [ ] T007 [US3] Add `POST /reports` in `services/api/src/reports.rs`
  - Depends on: T006. Covers: FR-012, FR-013.
  - Accepted when: T006 passes, and the daily limit answers 429.
- [ ] T008 [US4] Write tests for listing and resolving in `services/api/tests/posts.rs`
  - Depends on: T007. Covers: FR-014 to FR-017.
  - Accepted when: Tests fail first and cover `dismiss`, `remove` for a post and a comment, a person, a closed report, an unknown ID, deleted content and no reports. No output names the reporter.
- [ ] T009 [US4] Add the list and resolve functions in `services/api/src/reports.rs` and the commands `reports` and `resolve` in `services/api/src/main.rs`
  - Depends on: T008. Covers: FR-014 to FR-017, NFR-002.
  - Accepted when: T008 passes, both commands work with only `DATABASE_URL` set, and a refused action ends with an error status.

## Phase 4: Phone core (US1, US2, US5)

- [ ] T010 [P] [US5] Write tests for the saved page in `crates/mobile-core/tests/social.rs` with an invented API on `localhost`
  - Depends on: phone core from 002. Covers: FR-018 to FR-020.
  - Accepted when: Tests fail first and cover replace, an empty new page, no connection, a refused request, a server error, hide, delete, block, friend removal and sign-out.
- [ ] T011 [US5] Implement `feed_list`, `post_get` and the saved page in `crates/mobile-core/src/social.rs`
  - Depends on: T002, T010. Covers: FR-001, FR-018 to FR-020.
  - Accepted when: T010 passes, and only the first page is saved.
- [ ] T012 [US2] Write tests, then implement comments, reactions, hiding and reports, in `crates/mobile-core/tests/social.rs` and `crates/mobile-core/src/social.rs`
  - Depends on: T004, T005, T007, T011. Covers: FR-006 to FR-013, FR-021, NFR-002.
  - Accepted when: A comment whose answer was lost is sent again with the same ID, a changed text gets a new ID, nothing is queued offline, and a log test finds no text from people.
- [ ] T013 Add the eight commands in `apps/mobile/src-tauri/src/social_commands.rs`, and list them in `apps/mobile/src-tauri/build.rs` and `apps/mobile/src-tauri/capabilities/main.json`
  - Depends on: T012. Covers: FR-001, FR-006, FR-007, FR-009, FR-011, FR-012.
  - Accepted when: `feed_list`, `post_get`, `post_set_hidden`, `comment_list`, `comment_create`, `comment_delete`, `reaction_set` and `report_create` return typed results and errors, and the generated types are unchanged.

## Phase 5: Screens (US1, US2, US3, US5, US6)

- [ ] T014 [P] Add texts in English and Vietnamese in `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: none. Covers: NFR-004.
  - Accepted when: The language test passes, and times and counts follow the chosen language.
- [ ] T015 [US1] Write tests, then build the feed, in `apps/mobile/src/features/Feed.svelte`, `PostCard.svelte` and `Feed.test.ts`
  - Depends on: T013, T014. Covers: FR-003, FR-005, FR-018, NFR-003, NFR-005.
  - Accepted when: Tests cover loading, empty, failed, end of list, saved page with its time, a missing picture, and names and captions with markup shown as text.
- [ ] T016 [US2] Write tests, then build the post screen, in `apps/mobile/src/features/PostView.svelte` and `PostView.test.ts`
  - Depends on: T015. Covers: FR-006 to FR-009, FR-021, NFR-003.
  - Accepted when: Tests cover ten quick taps, kept text after each error, confirmation before deleting, `canDelete`, a post that disappears, a later page with one's own comment, and no connection.
- [ ] T017 [US6] Add hiding with undo in `apps/mobile/src/features/PostCard.svelte`, with tests in `Feed.test.ts`
  - Depends on: T015. Covers: FR-011, FR-021.
  - Accepted when: Tests cover hide, undo, failure and no offer on one's own post.
- [ ] T018 [US3] Write tests, then build the report form for a post and a comment, in `apps/mobile/src/features/ReportForm.svelte` and `ReportForm.test.ts`
  - Depends on: T016. Covers: FR-012, FR-013, FR-021.
  - Accepted when: Tests cover a missing reason, kept text, repeated taps and confirmation, and the form can also be opened for a person from the person page (003).

## Phase 6: Check the whole feature

- [ ] T019 Run E5, E6, E13 and the feed part of E14 on an emulator with two friends and one unrelated person, and record the results in `specs/005-private-social-feed/tasks.md`
  - Depends on: T009, T015 to T018, and 002 to 004. Covers: FR-001, FR-004, FR-010, FR-015.
  - Accepted when: SC-005, SC-007 and SC-008 are met.
- [ ] T020 Check airplane mode, 10 forced stops, and a forced stop while a comment is sent, on an emulator, and record the results in `specs/005-private-social-feed/tasks.md`
  - Depends on: T016. Covers: FR-008, FR-018, FR-021.
  - Accepted when: SC-004 is met and no comment is stored twice.
- [ ] T021 Check TalkBack, 320 dp with 200% text and the keyboard open, both languages and both themes, and record the results in `specs/005-private-social-feed/tasks.md`
  - Depends on: T018. Covers: NFR-003, NFR-004.
  - Accepted when: SC-006 is met, or each failure is fixed and checked again.
- [ ] T022 Update the F05 rows in `docs/IPC_CONTRACTS.md` and `docs/API_DESIGN.md`, and describe the report commands in `docs/PRODUCTION_SERVER.md`
  - Depends on: T009, T013. Covers: FR-014.
  - Accepted when: The documents match the code and the shared design.
- [ ] T023 Run `scripts/check-all.sh` and the Android build, and list known limits and open points O1 to O8 for the owner
  - Depends on: T019 to T022. Covers: all.
  - Accepted when: All checks pass, or each exception is reported. A test that was not run is reported as not run.

## Dependencies and order

- Server first: T001 to T009 need only the local test services. No screen is built before the viewer matrix passes.
- Phone core next, then screens. T010 and T014 can start beside the server work.
- T001, T003, T005, T006 and T008 share one test file, so they run one at a time.

## Smallest useful result

T001 to T004 and T010 to T016 give a private feed with comments and reactions. Reports (T006 to T009, T018) must be finished before people outside the owner's own test accounts join.
