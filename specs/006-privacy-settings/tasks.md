---
description: "Tasks for privacy and settings, part one"
---

# Tasks: Privacy and Settings, part one

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-1-design.md)

**Tests**: Required by the constitution. Test tasks come before the code they cover, and must fail first.

`[P]` marks a task that can run beside others whose dependencies are met, because it touches different files. `[US1]` links a task to its user story. **Covers** gives the requirement. R1 to R31 are the settled rules of the design. A task is ticked only after its tests have run and passed. Results of checks are written to `specs/006-privacy-settings/validation.md`.

**Needs first**: sessions, accounts, Google's sheet and sign-out from 002; the job loop, the access matrix, `PATCH /me` and the block routes from 003; the jobs that erase files and posts from 004.

## Phase 1: Foundation

- [ ] T001 Write tests for recent sign-in in `services/api/tests/account.rs`
  - Depends on: none. Covers: FR-013.
  - Accepted when: Tests fail first and cover a new Google sign-in, one older than 5 minutes, one more than 30 seconds in the future, another method, a renewed token with an old sign-in, and a token without `amr`.
- [ ] T002 Add the recent sign-in extractor in `services/api/src/auth.rs`
  - Depends on: T001. Covers: FR-013.
  - Accepted when: T001 passes, and refusals are 403 with `UNAUTHENTICATED`.
- [ ] T003 Ask Google again and compare the account in `crates/mobile-core/src/session.rs`, with tests in `crates/mobile-core/tests/account_deletion.rs`
  - Depends on: none. Covers: FR-013, FR-024.
  - Accepted when: A closed sheet gives `false`, another Google account is refused and its session revoked, the same account replaces the session and revokes the earlier one, offline changes nothing, and no log contains a token or address.

## Phase 2: User Story 6 - Choose language and theme (P2)

First, because every later screen uses it and it needs no account.

- [ ] T004 [P] [US6] Write tests for the settings file in `crates/mobile-core/tests/settings.rs`
  - Depends on: none. Covers: FR-009.
  - Accepted when: Tests fail first and cover missing, damaged, unwritable and saved settings.
- [ ] T005 [US6] Implement `crates/mobile-core/src/settings.rs`, and add `settings_get` and `settings_update` in `apps/mobile/src-tauri/src/settings_commands.rs`, `apps/mobile/src-tauri/build.rs` and `apps/mobile/src-tauri/capabilities/main.json`
  - Depends on: T004. Covers: FR-009.
  - Accepted when: T004 passes, and both commands answer while signed out.
- [ ] T006 [US6] Make the language reactive in `apps/mobile/src/lib/i18n/`, set `<html lang>`, and switch the theme in `apps/mobile/src/app.css` and `apps/mobile/src/main.ts`
  - Depends on: T005. Covers: FR-009, FR-023.
  - Accepted when: Tests show that a change redraws open text, "as the phone" follows the phone, and both languages have the same keys.
- [ ] T007 [US6] Build `apps/mobile/src/features/settings/Settings.svelte` with language, theme and the way to sign out from 002, and tests in `Settings.test.ts`
  - Depends on: T006. Covers: FR-009, FR-022, FR-023.
  - Accepted when: US6 scenarios pass, the note about Android notifications is shown, and a failed save shows an error and keeps the old choice.

## Phase 3: User Story 1 - Decide who can find me and who sees new posts (P1)

The server part of both choices is built and tested in 003 (T004, T005 and T012).

- [ ] T008 [US1] Add both choices to `apps/mobile/src/features/settings/Settings.svelte`, with tests in `Settings.test.ts`
  - Depends on: T007. Covers: FR-001 to FR-005, FR-022, FR-023.
  - Accepted when: US1 scenarios pass, and tests cover a failed change returning to its last value, repeated taps, offline, and a saved copy marked with its time.

## Phase 4: User Story 2 - Review and unblock people (P1)

The list and unblocking on the server are built and tested in 003 (T008 and T009).

- [ ] T009 [US2] Build `apps/mobile/src/features/settings/BlockedPeople.svelte` with tests in `BlockedPeople.test.ts`
  - Depends on: T007. Covers: FR-006, FR-007, FR-022, FR-023.
  - Accepted when: US2 scenarios pass, including empty, more pages, offline and mutual blocks. Rows show initials, because pictures of blocked people are refused.

## Phase 5: User Story 4 - Delete what I have posted (P2)

- [ ] T010 [P] [US4] Write tests for `DELETE /me/content` in `services/api/tests/account.rs`
  - Depends on: T002. Covers: FR-010, FR-011, FR-013.
  - Accepted when: Tests fail first and cover another person's content untouched, repeat, no content, old sign-in, one's own comments on posts one can no longer see, and files erased by the job from 004.
- [ ] T011 [US4] Implement `DELETE /me/content` in `services/api/src/account.rs` and its job in `services/api/src/jobs.rs`, with its entry in `services/api/tests/matrix.rs`
  - Depends on: T010. Covers: FR-010, FR-011.
  - Accepted when: T010 passes, and a failure in the middle changes nothing.
- [ ] T012 [US4] Write tests in `crates/mobile-core/tests/account_deletion.rs`, then implement content deletion on the phone in `crates/mobile-core/src/deletion.rs` with `account_delete_content` in `apps/mobile/src-tauri/src/settings_commands.rs`
  - Depends on: T003, T011. Covers: FR-004, FR-012.
  - Accepted when: Core tests show that waiting posts are held during the request, cancelled after 204, released after a refusal and still held after an unclear answer, that saved copies are gone, that a closed sheet gives `false`, and that offline changes nothing.

## Phase 6: User Story 3 - Delete my account (P1)

After User Story 4, because it uses the same confirmation and file jobs.

- [ ] T013 [US3] Write tests for `POST /me/deletion` in `services/api/tests/account.rs`
  - Depends on: T002. Covers: FR-013, FR-015, FR-016, FR-025.
  - Accepted when: Tests fail first and cover ten simultaneous requests, old sign-in, a repeat with an old sign-in (204), a person without a profile, every social route for the viewer types in the security model after a request, and the person's own token on every other route.
- [ ] T014 [US3] Implement `POST /me/deletion` in `services/api/src/account.rs`, with its entry in the matrix
  - Depends on: T011, T013. Covers: FR-015, FR-016, FR-025.
  - Accepted when: T013 passes, and the request and its job are saved in one transaction.
- [ ] T015 [US3] Write erasure tests in `services/api/tests/account.rs` with a fake sign-in service
  - Depends on: T014. Covers: FR-017, FR-018, FR-024.
  - Accepted when: Tests fail first and cover order, a stop after each step, storage and sign-in service failing, more than 10 failures, 404, missing settings, an upload finishing late, the profile kept for 24 hours, an old token during and after that time, both headers for the admin token, and a report kept without identity and details.
- [ ] T016 [US3] Implement account erasure in `services/api/src/jobs.rs`, with its settings in `services/api/src/config.rs`
  - Depends on: T015. Covers: FR-017, FR-018, FR-024.
  - Accepted when: T015 passes, and logs contain only job kind, number and attempt.
- [ ] T017 [US3] Write tests, then add the deletion log and `fitness-api reapply-deletions`, in `services/api/tests/account.rs`, `services/api/src/jobs.rs`, `services/api/src/config.rs` and `services/api/src/main.rs`
  - Depends on: T011, T016. Covers: FR-026.
  - Accepted when: Tests cover the three kinds, a missing setting, a file that cannot be written while erasure waits, an unknown ID, a second run, newer content that stays, and a line that holds only ID, kind and time. SC-011 is met.
- [ ] T018 [US3] Write tests for account deletion on the phone in `crates/mobile-core/tests/account_deletion.rs`
  - Depends on: T003. Covers: FR-004, FR-019 to FR-021, FR-025.
  - Accepted when: Tests fail first and cover an unfinished run, a closed sheet, another Google account, offline, 204, 403, 401, 429 and 5xx, a lost answer followed by each of them, a session that can no longer be renewed, a stop at each step, and a second account's file untouched.
- [ ] T019 [US3] Implement account deletion in `crates/mobile-core/src/deletion.rs` and `crates/mobile-core/src/accounts.rs` with `account_delete` in `apps/mobile/src-tauri/src/settings_commands.rs`, and finish or repeat an interrupted deletion at start in `crates/mobile-core/src/core.rs`
  - Depends on: T014, T018. Covers: FR-019 to FR-021, FR-025.
  - Accepted when: T018 passes.
- [ ] T020 [US3] [US4] Build `apps/mobile/src/features/settings/ConfirmDelete.svelte` for both deletions, with tests in `ConfirmDelete.test.ts`, reachable from Settings and, for the account, from the new-profile screen
  - Depends on: T007, T012, T019. Covers: FR-010, FR-013, FR-014, FR-022, FR-023, FR-025.
  - Accepted when: Tests cover the texts before confirming, the separate sentence about workouts and health records, a closed sheet, another Google account, offline, too many requests, repeated taps, an unfinished run, and the welcome screen afterwards.

## Phase 7: User Story 5 - Know what revoking can and cannot do (P2)

- [ ] T021 [US5] Add the text to `apps/mobile/src/features/settings/Settings.svelte` and both languages in `apps/mobile/src/lib/i18n/`
  - Depends on: T007. Covers: FR-008, FR-023.
  - Accepted when: A test finds all three limits (screenshots, saved copies, 60 seconds) in both languages without a connection.

## Phase 8: Check the whole feature

- [ ] T022 Run every acceptance scenario on an emulator, and record results and limits
  - Depends on: T008, T009, T016, T020, T021. Covers: FR-009, FR-020, FR-022, FR-023.
  - Accepted when: There are results for TalkBack, 200% text, a 320 dp wide screen, both languages and themes, airplane mode, the back gesture and forced stops. Anything not run is reported as not run.
- [ ] T023 [P] Compare `docs/PRIVACY_MODEL.md` and the F15 parts of `docs/API_DESIGN.md`, `docs/IPC_CONTRACTS.md` and `docs/DATABASE_SCHEMA.md` with what was built, and add the deletion log to the restore steps in `docs/PRODUCTION_SERVER.md`
  - Depends on: T016, T017, T020. Covers: FR-011, FR-014, FR-018, FR-026.
  - Accepted when: The documents match the behavior, and the time given for backups is the real one.
- [ ] T024 Final check: run `./scripts/check-all.sh` and the Android build, and record a result for SC-001, SC-002, SC-003, SC-004, SC-005, SC-006, SC-007, SC-008, SC-009, SC-010 and SC-011
  - Depends on: T022, T023. Covers: all requirements.
  - Accepted when: Each criterion is met or listed as an exception, and all checks pass.

## Dependencies and order

- T001 to T003 block both deletions. T004 to T007 block every screen here.
- User Stories 1, 2 and 5 do not depend on the deletions.
- `Settings.svelte`, `account.rs`, `jobs.rs`, `config.rs`, `main.rs`, `matrix.rs`, `settings_commands.rs` and the translation files are shared, so tasks that change them run one at a time.

## Safe parallel work

- T004 beside T001 to T003
- T010 beside T005 to T009

## Smallest useful result

T004 to T009 give language, theme, both privacy choices and unblocking. No tester outside the team should join before T020, because leaving must be possible.
