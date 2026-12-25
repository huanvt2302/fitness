# Implementation Plan: Privacy and Settings, part one

**Branch**: `002-phase-1-private-social` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

## Summary

Add the settings and blocked-people screens, the two deletions, each confirmed in words and with Google, the job that erases an account, and the deletion log. Routes, rules, limits, jobs and the sign-in protocol are in the [shared design](../phase-1-design.md) and are not repeated here. Types and command names already exist in `crates/contracts`, and the tables in migration 0002. No new dependency or migration is planned.

## How the shared design is used

| Need | Part of the design |
|---|---|
| Searchable, default audience | `PATCH /me`, built in 003; commands `profile_me`, `profile_update` |
| Blocked people | `GET /people` with `BLOCKED`, `DELETE /blocks/{userId}`, R18, all built in 003; commands `friends_list`, `friends_set_blocked` |
| Deletions | `DELETE /me/content`, `POST /me/deletion`, "Recent sign-in", R9, R10, R12; commands `account_delete_content`, `account_delete`, which answer `false` when the person closed Google's sheet |
| Erasure | "Jobs", R11, R13, R16, R22 |
| Restoring a backup | R14 |
| Language and theme | `settings.rs`; commands `settings_get`, `settings_update` |
| Disappearing at once | `Member`, `can_view_post`, `is_visible` |

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules stay in the API and phone core. The interface shows state and sends choices |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | No Kotlin change. Google's sheet comes from 002 |
| IV Privacy-first | Pass | No health field. Logs carry job kind and attempt, not names |
| V Offline-first | Pass | Settings of the phone work offline. Fitness data is removed only with the account |
| VI Explicit authorization | Pass | Both deletion routes act only on the caller and are in the access matrix |
| VII Testable logic | Pass | Clock, sign-in service and storage are replaced in tests |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Pass | Jobs run in the API process |
| X Approval first | Exception | See [Complexity Tracking](#complexity-tracking) |

## Design

**Recent sign-in.** `auth.rs` gets a separate extractor that looks for an `amr` entry with method `oauth`, at most 5 minutes old and at most 30 seconds in the future. `Viewer` keeps its shape, because `shared.rs` depends on it.

**Deletion request.** `POST /me/deletion` uses `Viewer`. Someone already being deleted gets 204 before the sign-in is checked. Otherwise one transaction sets `deletion_requested_at` where it is empty, and adds the job only if a row changed. This gives one erasure for simultaneous requests. Without a profile, the job erases only the sign-in user.

**Account erasure.** Each run starts from what still exists, so it can stop anywhere:

1. Delete each stored file, then its row, and the profile picture. Delete posts, comments and reactions, and clear `details` on the person's reports.
2. Delete the sign-in user. 404 counts as done. The admin token is sent as `apikey` and as bearer token.
3. At least 24 hours later, delete the profile, and only if no file row is left. An upload that was finishing during step 1 sends the job back to step 1.

The wait is a second job with a later `run_after`, so no migration is needed. The erasure of each post is the job from 004.

**Deletion log.** The job row, saved in the same transaction as the deletion, is the first record. When `DELETION_LOG` names a file, the job loop adds one line for each account, content or post with time, kind and ID, and only then runs the job. If the file cannot be written, erasure waits. The routes do not touch the file. `fitness-api reapply-deletions` reads the file and marks everything in it as deleted again, before the API is started on a restored database. A deletion in the last 30 seconds before the database is lost may be missing from the file.

**Deletion on the phone.** In this order: refuse if a run is unfinished; ask Google again; compare the new session with the open account; write the marker file; send the request. On 204: note the acceptance in the marker, close the database, delete tokens, pictures, drafts, reminders, the database with its `-wal` and `-shm` files, and `active-account`, and delete the marker last. On 403: delete the marker and say that nothing was deleted. On anything else: keep the marker and the data, and ask again in the background and at the next start. After an accepted request the next start finishes the cleaning without a connection.

**Google again.** The new sign-in creates a new session. When it belongs to the open account, it replaces the stored one, and the earlier one is revoked. When it belongs to someone else, it is revoked, and the open account stays signed in.

**Language and theme.** The interface reads `settings_get` before the first screen, so nothing changes color or language after it appears. The language becomes reactive state in `lib/i18n`, and `<html lang>` follows it for TalkBack. The theme sets an attribute that Tailwind's `dark` variant uses.

### Choices this plan makes

The design does not settle these small points.

| Point | Choice |
|---|---|
| Deleting the account during an unfinished run | 409 with field `run`/`unfinished`, as for sign-out |
| Where a person without a profile deletes the account | On the new-profile screen, beside "Sign out" |
| Posts waiting on this phone when content is deleted | Held back before the request, cancelled after 204, released after a clear refusal, and still held after an unclear answer |
| Another Google account at the confirmation | 409 with field `google`/`otherAccount`, made on the phone |
| The server refuses because the sign-in is no longer recent | 403 with field `account`/`notDeleted`, so that the screen can say that nothing was deleted |
| Kinds of job | Deleting all content is one job, `ERASE_CONTENT`, instead of one for each post |

## Files

```text
services/api/src/account.rs             both deletion routes
services/api/src/auth.rs                recent sign-in
services/api/src/jobs.rs                erasure of content and accounts, deletion log, on the loop from 003
services/api/src/{config,main}.rs       AUTH_ADMIN_URL, AUTH_ADMIN_TOKEN, DELETION_LOG, reapply-deletions
services/api/tests/{account,matrix}.rs
crates/mobile-core/src/settings.rs
crates/mobile-core/src/{deletion,accounts,session,core}.rs
crates/mobile-core/tests/{settings,account_deletion}.rs
apps/mobile/src-tauri/src/settings_commands.rs, core.rs, lib.rs, build.rs
apps/mobile/src-tauri/capabilities/main.json
apps/mobile/src/features/settings/{Settings,BlockedPeople,ConfirmDelete}.svelte, with tests
apps/mobile/src/lib/i18n/, apps/mobile/src/app.css, apps/mobile/src/main.ts
```

`auth.rs`, `jobs.rs`, `config.rs`, `main.rs`, `session.rs` and `accounts.rs` are also used by 002, 003 and 004. Tasks that change them run one at a time.

## Risks

| Risk | Response |
|---|---|
| Erasure stops silently after repeated failures | It never stops (R13), logs every failed attempt, and has a test for each failing service |
| An old token creates a profile again after erasure | The profile row stays 24 hours longer than the sign-in user (R11), with a test that uses a token issued before the erasure |
| The phone deletes fitness records although the server refused | Delete locally only after 204. Tests cover each refusal and a lost answer (SC-010) |
| A restored backup brings deleted content back | The deletion log (R14), kept outside the database backup and named in the restore steps in `docs/PRODUCTION_SERVER.md` |
| Erasure cannot finish in production without sign-in and storage settings | The job waits. Both settings are required before real users join |
| People misread "delete content" as deleting everything | The screen lists what stays, before anything is confirmed |

## Tests at each level

| Level | Covers |
|---|---|
| Phone core | Settings file, missing and damaged; order of deletion; closed sheet, other Google account, refusal, lost answer and stop at each step |
| API | Both routes for the caller, no token, no profile, already deleting, old sign-in and renewed token; visibility for all viewer types after a request; jobs with failing storage and sign-in service; deletion log and its use after a restore |
| Contracts | The existing type comparison. No change is expected |
| Interface | States of each screen, repeated taps, returning a failed switch, both languages |
| On device | TalkBack, 200% text, small screen, back gesture, airplane mode, forced stops |

End-to-end scenarios E13 and E14 of the [test strategy](../../docs/TEST_STRATEGY.md) touch this feature and are run with it.

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification, plan and task list before building | The owner's instruction of 2026-12-25, "implement phase 1", stands in for the separate review. The shared design records it, and the owner can change any part later | Waiting for a review of each document, which would go against that instruction |
