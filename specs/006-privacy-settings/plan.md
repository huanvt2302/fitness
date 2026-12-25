# Implementation Plan: Privacy and Settings, part one

**Branch**: `002-phase-1-private-social` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

## Summary

Add the settings and blocked-people screens, the two deletions with password confirmation, and the jobs that erase an account. Routes, rules, limits, jobs and the sign-in protocol are in the [shared design](../phase-1-design.md) and are not repeated here. Types and command names already exist in `crates/contracts`, and the tables in migration 0002. No new dependency or migration is planned.

## How the shared design is used

| Need | Part of the design |
|---|---|
| Searchable, default audience | `PATCH /me`, command `profile_update` |
| Blocked people | `GET /people` with `BLOCKED`, `DELETE /blocks/{userId}`; commands `friends_list`, `friends_set_blocked` |
| Deletions | `DELETE /me/content`, `POST /me/deletion`, "Recent sign-in"; commands `account_delete_content`, `account_delete` |
| Erasure | "Jobs" |
| Language and theme | `settings.rs`; commands `settings_get`, `settings_update` |
| Disappearing at once | `Member`, `can_view_post`, `is_visible` |

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules stay in the API and phone core. The interface shows state and sends choices |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | No Kotlin change |
| IV Privacy-first | Pass | No health field. Logs carry job kind and attempt, not names |
| V Offline-first | Pass | Settings of the phone work offline. Fitness data is removed only with the account |
| VI Explicit authorization | Pass | Both deletion routes act only on the caller and are in the route matrix |
| VII Testable logic | Pass | Clock, sign-in service and storage are replaced in tests |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Pass | Jobs run in the API process |
| X Approval first | Pass, with a note | The owner told us to build Phase 1. The text was not reviewed line by line |

## Design

**Recent sign-in.** `auth.rs` gets a separate extractor that checks `amr`. `Viewer` keeps its shape, because `shared.rs` depends on it.

**Deletion request.** One transaction sets `deletion_requested_at` where it is empty, and adds the job only if a row changed. This gives one erasure for simultaneous requests.

**Account erasure.** Each run starts from what still exists, so it can stop anywhere:

1. Delete each stored file, then its row, and the profile picture.
2. Delete the sign-in user. 404 counts as done.
3. Delete the profile only if no file row is left. An upload that was finishing during step 1 sends the job back to step 1.

Proposal O1 adds a wait between steps 2 and 3. It can be a second job with a later `run_after`, so no migration is needed.

**Deletion on the phone.** In this order: refuse if a run is unfinished; write a marker file `deleting-account` with state `ASKED`; sign in again with the password; send the request; set the marker to `ACCEPTED`; close the database; delete tokens, pictures, drafts, the database with its `-wal` and `-shm` files, and `active-account`; delete the marker last. A clear refusal removes the marker. At start, `ACCEPTED` continues the deletion without a connection. `ASKED` asks the server first (O2).

**Password confirmation.** Signing in creates a new session, which replaces the stored one. The earlier session is revoked, so none is left behind. The source of the email address is O3.

**Language and theme.** The interface reads `settings_get` before the first screen, so nothing changes color or language after it appears. The language becomes reactive state in `lib/i18n`, and `<html lang>` follows it for TalkBack. The theme sets an attribute that Tailwind's `dark` variant uses.

## Files

```text
services/api/src/account.rs             both deletion routes
services/api/src/auth.rs                recent sign-in
services/api/src/jobs.rs                erasure of content and accounts
services/api/src/{config,main}.rs       AUTH_ADMIN_URL, AUTH_ADMIN_TOKEN, starting the jobs
services/api/tests/{account,people}.rs
crates/mobile-core/src/settings.rs
crates/mobile-core/src/{accounts,session,social}.rs
crates/mobile-core/tests/{settings,account_deletion}.rs
apps/mobile/src-tauri/src/settings_commands.rs, core.rs, lib.rs, build.rs
apps/mobile/src-tauri/capabilities/main.json
apps/mobile/src/features/{Settings,BlockedPeople,ConfirmDelete}.svelte, with tests
apps/mobile/src/lib/i18n/, apps/mobile/src/app.css, apps/mobile/src/main.ts
```

`auth.rs`, `jobs.rs`, `config.rs`, `main.rs`, `session.rs` and `accounts.rs` are also used by 002, 003 and 004. Tasks that change them run one at a time.

## Risks

| Risk | Response |
|---|---|
| Erasure stops silently after repeated failures | O4, an error in the log for every failed attempt, and a test for each failing service |
| An old token creates a profile again after erasure | O1, with a test that uses a token issued before the erasure |
| The phone deletes fitness records although the server refused | Delete locally only from state `ACCEPTED`. Tests cover each refusal and a lost answer |
| A restored backup brings an erased account back | Add to the restore steps in `docs/PRODUCTION_SERVER.md`: compare with later deletion requests before starting the API |
| Erasure cannot finish in production without sign-in and storage settings | The job waits. Both settings are required before real users join |
| People misread "delete content" as deleting everything | The screen lists what stays, before the password |

## Tests at each level

| Level | Covers |
|---|---|
| Phone core | Settings file, missing and damaged; order of deletion; refusal, lost answer and stop at each step |
| API | Both routes for the caller, another person, no token, no profile, already deleting, old sign-in and renewed token; visibility for all viewer types after a request; jobs with failing storage and sign-in service |
| Contracts | The existing type comparison. A change follows only if O7 is accepted |
| Interface | States of each screen, repeated taps, returning a failed switch, both languages |
| On device | TalkBack, 200% text, small screen, back gesture, airplane mode, forced stops |

End-to-end scenarios E13 and E14 of the [test strategy](../../docs/TEST_STRATEGY.md) touch this feature and are run with it.

## Complexity Tracking

No exception to the constitution is needed.
