---
description: "Tasks for the private social feed"
---

# Tasks: Private Social Feed

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-1-design.md)

**Tests**: Required by the constitution. Test tasks come before the code they cover, and must fail first.

`[P]` marks a task that can run at the same time as others whose dependencies are met, because it touches different files. `[US1]` links a task to its user story. **Covers** gives the requirement. R1 to R31 are the settled rules of the design. A task is ticked only after its tests have run and passed. Results of checks are written to `specs/005-private-social-feed/validation.md`.

**Needs first**: the limits, the job loop and the access matrix (T001 to T003 of 003), and the post routes with the function that builds a `Post` (T002 of 004). API tests insert friends and blocks themselves.

## Phase 1: Feed on the server (US1, US7)

- [ ] T001 [US1] Write feed tests in `services/api/tests/posts.rs`
  - Depends on: none. Covers: FR-001 to FR-004.
  - Accepted when: Tests fail first and cover three audiences, 45 posts with new ones between pages, a bad cursor, a hidden post, a post by a person being deleted and `visibility` for authors only.
- [ ] T002 [US1] Add `GET /feed` in `services/api/src/posts.rs`, with its entry in `services/api/tests/matrix.rs`
  - Depends on: T001. Covers: FR-001 to FR-004, NFR-001.
  - Accepted when: T001 passes, and the query plan with 10,000 synthetic posts by strangers does not check each of them.
- [ ] T003 [US7] Write tests for one person's posts, then add `GET /users/{id}/posts`, in `services/api/tests/posts.rs` and `services/api/src/posts.rs`, with its entry in the matrix
  - Depends on: T002. Covers: FR-002 to FR-004, FR-022, NFR-001.
  - Accepted when: The tests failed first and pass for a friend, oneself, a visible stranger (empty page), a person who is not visible (404), a hidden post (shown) and pages.

## Phase 2: Comments, reactions and hiding on the server (US2, US6)

- [ ] T004 [US2] Write comment and reaction tests in `services/api/tests/posts.rs`
  - Depends on: T002. Covers: FR-004, FR-006 to FR-010.
  - Accepted when: Tests fail first and cover a repeated and a conflicting ID, text limits, paging, who may delete (204, 403 and 404 as in R24), a writer who can no longer see the post, a commenter in a block with the reader and with the post's author, and counts equal to the list for each viewer.
- [ ] T005 [US2] Add the comment and reaction routes in `services/api/src/interactions.rs`, and reactions and counts to the function that builds a `Post`, with their entries in the matrix
  - Depends on: T004. Covers: FR-006 to FR-010, NFR-001.
  - Accepted when: T004 passes, and the comment limit answers 429 with `Retry-After`.
- [ ] T006 [US6] Write tests for hiding, then add both routes, in `services/api/tests/posts.rs` and `services/api/src/posts.rs`, with their entries in the matrix
  - Depends on: T002. Covers: FR-001, FR-011, NFR-001.
  - Accepted when: The tests failed first and pass, also for repeats, undo, another viewer and one's own post (409).

## Phase 3: Reports on the server (US3, US4)

- [ ] T007 [US3] Write report tests in `services/api/tests/posts.rs`
  - Depends on: T005. Covers: FR-004, FR-012, FR-013.
  - Accepted when: Tests fail first and cover the three targets, a post and a comment that cannot be seen (404), a person who is unknown, blocked or blocking (204), oneself and one's own content (409), a repeat, a closed report that opens again, and text limits.
- [ ] T008 [US3] Add `POST /reports` in `services/api/src/reports.rs`, with its entry in the matrix
  - Depends on: T007. Covers: FR-012, FR-013, NFR-001.
  - Accepted when: T007 passes, and the daily limit answers 429.
- [ ] T009 [US4] Write tests for listing and resolving in `services/api/tests/posts.rs`
  - Depends on: T008. Covers: FR-014 to FR-017.
  - Accepted when: Tests fail first and cover `dismiss`, `remove` for a post, a comment and a person, several reports on one target, a closed report, an unknown ID, deleted content, no reports, files kept for 14 days and closed reports for one year. No output names the reporter.
- [ ] T010 [US4] Add the list, link and resolve functions in `services/api/src/reports.rs`, the commands `reports` and `resolve` in `services/api/src/main.rs`, and both clearing times in `services/api/src/jobs.rs`
  - Depends on: T009. Covers: FR-014 to FR-017, NFR-002.
  - Accepted when: T009 passes, listing and resolving work with only `DATABASE_URL` set, `--link` says when storage is not configured, and a refused action ends with an error status.

## Phase 4: Phone core (US1, US2, US5, US7)

Needs the phone core from 002.

- [ ] T011 [P] [US5] Write tests for the saved page in `crates/mobile-core/tests/social.rs` with an invented API on `localhost`
  - Depends on: none. Covers: FR-018 to FR-020.
  - Accepted when: Tests fail first and cover replace, an empty new page, no connection, 502 without problem details, a refused request, a server error with problem details, hide, delete, block, friend removal, sign-out and a session that ended by itself.
- [ ] T012 [US5] Implement `feed_list`, `post_list` and the saved page in `crates/mobile-core/src/social.rs`, and let `post_get` answer from the saved page while offline
  - Depends on: T002, T003, T011. Covers: FR-001, FR-018 to FR-020, FR-022.
  - Accepted when: T011 passes, and only the first feed page is saved.
- [ ] T013 [US2] Write tests, then implement comments, reactions, hiding and reports, in `crates/mobile-core/tests/social.rs` and `crates/mobile-core/src/social.rs`
  - Depends on: T005, T006, T008, T012. Covers: FR-006 to FR-013, FR-021, NFR-002.
  - Accepted when: A comment whose answer was lost is sent again with the same ID, a changed text gets a new ID, nothing is queued offline, and a log test finds no text from people.
- [ ] T014 Add the eight commands in `apps/mobile/src-tauri/src/social_commands.rs`, and list them in `apps/mobile/src-tauri/build.rs` and `apps/mobile/src-tauri/capabilities/main.json`
  - Depends on: T013. `post_get` belongs to 004. Covers: FR-001, FR-006, FR-007, FR-009, FR-011, FR-012, FR-022.
  - Accepted when: `feed_list`, `post_list`, `post_set_hidden`, `comment_list`, `comment_create`, `comment_delete`, `reaction_set` and `report_create` return typed results and errors, and the generated types are unchanged.

## Phase 5: Screens (US1, US2, US3, US5, US6, US7)

- [ ] T015 [P] Add texts in English and Vietnamese in `apps/mobile/src/lib/i18n/index.ts`
  - Depends on: none. Covers: NFR-004.
  - Accepted when: The language test passes, and times and counts follow the chosen language.
- [ ] T016 [US1] Write tests, then build the feed, in `apps/mobile/src/features/feed/Feed.svelte`, `PostCard.svelte` and `Feed.test.ts`
  - Depends on: T014, T015. Covers: FR-003, FR-005, FR-018, NFR-003, NFR-005.
  - Accepted when: Tests cover loading, empty, failed, end of list, saved page with its time, a missing picture, and names and captions with markup shown as text.
- [ ] T017 [US2] Write tests, then build the post screen, in `apps/mobile/src/features/feed/PostView.svelte` and `PostView.test.ts`
  - Depends on: T016. Covers: FR-006 to FR-009, FR-021, NFR-003.
  - Accepted when: Tests cover ten quick taps, kept text after each error, confirmation before deleting, `canDelete`, a post that disappears, a later page with one's own comment, and no connection.
- [ ] T018 [US6] Add hiding with undo in `apps/mobile/src/features/feed/PostCard.svelte`, with tests in `Feed.test.ts`
  - Depends on: T016. Covers: FR-011, FR-021.
  - Accepted when: Tests cover hide, undo, failure and no offer on one's own post.
- [ ] T019 [US3] [US7] Write tests, then build the report form in `apps/mobile/src/features/feed/ReportForm.svelte` and `ReportForm.test.ts`, and add it and the person's posts to `apps/mobile/src/features/friends/Person.svelte` from 003
  - Depends on: T017, and the person screen from 003. Covers: FR-012, FR-013, FR-021, FR-022, NFR-003.
  - Accepted when: Tests cover a missing reason, kept text, repeated taps, confirmation, all three targets, no offer on one's own, and an empty list that does not say whether posts exist.

## Phase 6: Check the whole feature

- [ ] T020 Run E5, E6, E13 and the feed part of E14 on an emulator with two friends and one unrelated person, and record the results
  - Depends on: T010, T016 to T019, and 002 to 004. Covers: FR-001, FR-004, FR-010, FR-015, FR-022.
  - Accepted when: SC-005, SC-007 and SC-008 are met.
- [ ] T021 Check airplane mode, 10 forced stops, and a forced stop while a comment is sent, on an emulator, and record the results
  - Depends on: T017. Covers: FR-008, FR-018, FR-021.
  - Accepted when: SC-004 is met and no comment is stored twice.
- [ ] T022 Check TalkBack, 320 dp with 200% text and the keyboard open, both languages and both themes, and record the results
  - Depends on: T019. Covers: NFR-003, NFR-004.
  - Accepted when: SC-006 is met, or each failure is fixed and checked again.
- [ ] T023 [P] Compare the F05 rows in `docs/IPC_CONTRACTS.md` and `docs/API_DESIGN.md` with what was built, and describe the report commands in `docs/PRODUCTION_SERVER.md`
  - Depends on: T010, T014. Covers: FR-014.
  - Accepted when: The documents match the code and the shared design.
- [ ] T024 Final check: run `./scripts/check-all.sh` and the Android build, and record a result for SC-001, SC-002, SC-003, SC-004, SC-005, SC-006, SC-007 and SC-008
  - Depends on: T020 to T023. Covers: all requirements.
  - Accepted when: Each criterion is met or listed as an exception, and all checks pass. A test that was not run is reported as not run.

## Dependencies and order

- Server first: T001 to T010 need only the local test services. No screen is built before the access matrix passes.
- Phone core next, then screens. T011 and T015 can start beside the server work.
- T001 to T010 share `services/api/tests/posts.rs`, so they run one at a time.

## Smallest useful result

T001, T002, T004, T005 and T011 to T017 give a private feed with comments and reactions. Reports (T007 to T010, T019) must be finished before people outside the owner's own test accounts join.
