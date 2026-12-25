---
description: "Tasks for privacy and settings, part one"
---

# Tasks: Privacy and Settings, part one

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [shared design](../phase-1-design.md)

**Status**: Approved for building with Phase 1 on 2026-12-25. Not started.

**Tests**: Required by the constitution. Test tasks come before the code they cover.

`[P]` marks a task that can run beside others whose dependencies are met. `[US1]` links a task to its user story. `O1` to `O9` are the open points in the specification: settle the named one before its task starts.

## Phase 1: Foundation

Needs sessions and accounts from 002-authentication, and profiles, search and blocks from 003-friend-system.

- [ ] T001 Write tests for recent sign-in in `services/api/tests/account.rs`
  - Depends on: 002. Covers: FR-013.
  - Accepted when: Tests fail first and cover a new sign-in, one older than 5 minutes, a renewed token with an old sign-in, and a token without `amr`.
- [ ] T002 Add the recent sign-in extractor in `services/api/src/auth.rs`
  - Depends on: T001. Covers: FR-013.
  - Accepted when: T001 passes, and refusals are 403 with `UNAUTHENTICATED`.
- [ ] T003 Add password confirmation with the replacement of the old session in `crates/mobile-core/src/session.rs`, with tests in `crates/mobile-core/tests/account_deletion.rs`
  - Depends on: 002, O3. Covers: FR-013, FR-024.
  - Accepted when: A wrong password gives field `password`/`wrong` and keeps the session, offline changes nothing, and no log contains the password or address.

## Phase 2: User Story 6 - Choose language and theme (P2)

First, because every later screen uses it and it needs no account.

- [ ] T004 [P] [US6] Write tests for the settings file in `crates/mobile-core/tests/settings.rs`
  - Depends on: none. Covers: FR-009.
  - Accepted when: Tests fail first and cover missing, damaged, unwritable and saved settings.
- [ ] T005 [US6] Implement `crates/mobile-core/src/settings.rs`, and add `settings_get` and `settings_update` in `apps/mobile/src-tauri/src/settings_commands.rs`, `build.rs` and `capabilities/main.json`
  - Depends on: T004. Covers: FR-009.
  - Accepted when: T004 passes, and both commands answer while signed out.
- [ ] T006 [US6] Make the language reactive in `apps/mobile/src/lib/i18n/`, set `<html lang>`, and switch the theme in `apps/mobile/src/app.css` and `apps/mobile/src/main.ts`
  - Depends on: T005. Covers: FR-009, FR-023.
  - Accepted when: Tests show that a change redraws open text, "as the phone" follows the phone, and both languages have the same keys.
- [ ] T007 [US6] Build `apps/mobile/src/features/Settings.svelte` with language and theme, and tests in `Settings.test.ts`
  - Depends on: T006, O8. Covers: FR-009, FR-022, FR-023.
  - Accepted when: US6 scenarios pass, and a failed save shows an error and keeps the old choice.

## Phase 3: User Story 1 - Decide who can find me and who sees new posts (P1)

- [ ] T008 [P] [US1] Write tests for `searchable` and `defaultVisibility` in `services/api/tests/people.rs`
  - Depends on: 003. Covers: FR-001, FR-002, FR-003.
  - Accepted when: Tests cover the first values, search from the next request, friends and invite codes while search is off, existing posts unchanged, and an unknown audience refused.
- [ ] T009 [US1] Complete both fields of `PATCH /me` and the search filter in `services/api/src/people.rs`
  - Depends on: T008. Covers: FR-001, FR-002, FR-003.
  - Accepted when: T008 passes.
- [ ] T010 [US1] Add both choices to `apps/mobile/src/features/Settings.svelte`, with tests in `Settings.test.ts`
  - Depends on: T007, T009, O7. Covers: FR-001 to FR-005, FR-022, FR-023.
  - Accepted when: Tests cover a failed change returning to its last value, repeated taps, offline, and a saved copy marked with its time.

## Phase 4: User Story 2 - Review and unblock people (P1)

- [ ] T011 [P] [US2] Write tests for the blocked list and unblocking in `services/api/tests/people.rs`, and correct `services/api/src/people.rs` where they fail
  - Depends on: 003, O5. Covers: FR-006, FR-007.
  - Accepted when: Tests cover one's own list only, paging, mutual blocks, repeated unblocking, a blocked person being deleted, and no friendship afterwards.
- [ ] T012 [US2] Build `apps/mobile/src/features/BlockedPeople.svelte` with tests in `BlockedPeople.test.ts`
  - Depends on: T007, T011. Covers: FR-006, FR-007, FR-022, FR-023.
  - Accepted when: US2 scenarios pass, including empty, more pages and offline. Rows show initials, because pictures of blocked people are refused.

## Phase 5: User Story 4 - Delete what I have posted (P2)

- [ ] T013 [P] [US4] Write tests for `DELETE /me/content` and its jobs in `services/api/tests/account.rs`
  - Depends on: T002, 005. Covers: FR-010, FR-011, FR-013.
  - Accepted when: Tests fail first and cover another person's content untouched, repeat, no content, no token, no profile, old sign-in, and files erased by the job.
- [ ] T014 [US4] Implement `DELETE /me/content` in `services/api/src/account.rs` and the erasure of deleted posts in `services/api/src/jobs.rs`
  - Depends on: T013. Covers: FR-010, FR-011.
  - Accepted when: T013 passes, and a failure in the middle changes nothing.
- [ ] T015 [US4] Implement content deletion on the phone in `crates/mobile-core/src/social.rs` with `account_delete_content` in `apps/mobile/src-tauri/src/settings_commands.rs`
  - Depends on: T003, T014, O6. Covers: FR-004, FR-012.
  - Accepted when: Core tests show that waiting posts are not published afterwards, saved copies are gone, and offline changes nothing.

## Phase 6: User Story 3 - Delete my account (P1)

After User Story 4, because it uses the same confirmation and file jobs.

- [ ] T016 [US3] Write tests for `POST /me/deletion` in `services/api/tests/account.rs`
  - Depends on: T002, O1, O2. Covers: FR-013, FR-015, FR-016.
  - Accepted when: Tests fail first and cover ten simultaneous requests, old sign-in, every social route for the viewer types in the security model, and the person's own token on every route including `POST /me`.
- [ ] T017 [US3] Implement `POST /me/deletion` in `services/api/src/account.rs`
  - Depends on: T016. Covers: FR-015, FR-016.
  - Accepted when: T016 passes, and the request and its job are saved in one transaction.
- [ ] T018 [US3] Write erasure tests in `services/api/tests/account.rs` with a fake sign-in service
  - Depends on: T017, O1, O4. Covers: FR-017, FR-018, FR-024.
  - Accepted when: Tests fail first and cover order, a stop after each step, storage and sign-in service failing, 404, missing settings, an upload finishing late, an old token afterwards, and a report kept without identity.
- [ ] T019 [US3] Implement account erasure in `services/api/src/jobs.rs`, with its settings in `services/api/src/config.rs` and start in `services/api/src/main.rs`
  - Depends on: T018. Covers: FR-017, FR-018, FR-024.
  - Accepted when: T018 passes, and logs contain only job kind, number and attempt.
- [ ] T020 [US3] Write tests for account deletion on the phone in `crates/mobile-core/tests/account_deletion.rs`
  - Depends on: T003, O2, O9. Covers: FR-004, FR-019, FR-020, FR-021.
  - Accepted when: Tests fail first and cover an unfinished run, wrong password, offline, a lost answer, a stop at each step, and a second account's file untouched.
- [ ] T021 [US3] Implement account deletion in `crates/mobile-core/src/accounts.rs` with `account_delete` in `apps/mobile/src-tauri/src/settings_commands.rs`, and finish interrupted cleaning at start in `apps/mobile/src-tauri/src/core.rs`
  - Depends on: T017, T020. Covers: FR-019, FR-020, FR-021.
  - Accepted when: T020 passes.
- [ ] T022 [US3] [US4] Build `apps/mobile/src/features/ConfirmDelete.svelte` for both deletions, with tests in `ConfirmDelete.test.ts`
  - Depends on: T007, T015, T021. Covers: FR-010, FR-013, FR-014, FR-022, FR-023.
  - Accepted when: Tests cover the texts before the password, wrong password, offline, too many attempts, repeated taps, an unfinished run, and the welcome screen afterwards.

## Phase 7: User Story 5 - Know what revoking can and cannot do (P2)

- [ ] T023 [US5] Add the text to `apps/mobile/src/features/Settings.svelte` and both languages in `apps/mobile/src/lib/i18n/`
  - Depends on: T007. Covers: FR-008, FR-023.
  - Accepted when: A test finds all three limits (screenshots, saved copies, 60 seconds) in both languages without a connection.

## Phase 8: Close the feature

- [ ] T024 Test on an emulator and a phone, and record results and limits in `specs/006-privacy-settings/research.md`
  - Depends on: T010, T012, T022, T023. Covers: FR-009, FR-020, FR-022, FR-023.
  - Accepted when: SC-006 to SC-009 have results for TalkBack, 200% text, a 320 dp wide screen, both languages and themes, airplane mode, the back gesture and forced stops. Anything not run is reported as not run.
- [ ] T025 Correct `docs/PRIVACY_MODEL.md`, `docs/API_DESIGN.md`, `docs/DATABASE_SCHEMA.md` and the restore steps in `docs/PRODUCTION_SERVER.md`, then run all checks
  - Depends on: T019, T024. Covers: FR-011, FR-014, FR-018.
  - Accepted when: The documents match the behavior and the settled open points, and every check in the test strategy passes.

## Dependencies and order

- T001 to T003 block both deletions. T004 to T007 block every screen here.
- User Stories 1, 2 and 5 do not depend on the deletions.
- `Settings.svelte`, `people.rs`, `account.rs`, `jobs.rs`, `settings_commands.rs` and the translation files are shared, so tasks that change them run one at a time.

## Safe parallel work

- T004 beside T001 to T003
- T008 beside T005 to T007
- T013 beside the interface work of User Stories 1 and 2

## Smallest useful result

T004 to T012 give language, theme, both privacy choices and unblocking. No tester outside the team should join before T022, because leaving must be possible.
