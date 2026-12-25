# Implementation Plan: Private Social Feed

**Branch**: `002-phase-1-private-social` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

## Summary

Add feed reading, comments, reactions, hiding and reports to the existing API, two operator commands to its binary, a saved first page to the phone core, and the screens that use them. Tables, types and text rules already exist, so no migration, shared type or rule is added here.

Decisions, routes, rate limits and phone parts are in the [shared design](../phase-1-design.md) and are not repeated. The parts used most are P3, P7, P9, P11 and P14, "API", "Phone core", "Pictures in the interface" and "Screens".

## Technical Context

**Language/Version**: As fixed in Phase 0: Rust, TypeScript strict, Svelte 5

**Primary Dependencies**: None added by this feature. The HTTP client belongs to the shared phone core

**Storage**: PostgreSQL tables `comments`, `reactions`, `hidden_posts`, `content_reports`, `jobs`; SQLite table `social_cache`

**Testing**: `cargo test` with local PostgreSQL and storage, Vitest, a written check on an emulator

**Target Platform**: Android 9 and later; the API on Linux in Docker

**Performance Goals**: None promised. The query plan of the feed is checked with synthetic data

**Constraints**: Permission is read at request time and not cached; no write is queued offline

**Scale/Scope**: 10 method and path pairs, 2 operator commands, 8 app commands, 2 screens and a report form

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Limits, order, permission and `canDelete` come from Rust. The interface shows them |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | No Kotlin is added |
| IV Privacy-first | Pass | No health or route field. Text from people stays out of logs |
| V Offline-first | Pass | Personal activity does not depend on this feature. The feed has a marked offline copy |
| VI Explicit authorization | Pass | `can_view_post` in every query, nine viewer types for every route |
| VII Testable logic | Pass | Phone core tests use an invented API on `localhost`, the API uses local services |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Pass | The commands are part of the API binary |
| X Approval first | Exception | See Complexity Tracking |

## Design Notes

Only what the shared design leaves to this feature.

| Topic | Approach |
|---|---|
| Feed query | Narrow to posts of the person and current friends, for speed, then call `can_view_post` on each. The function decides; the narrowing only skips work |
| Order | Cursor from `shared.rs` with `published_at` in microseconds and post ID. Comments use `created_at` and comment ID, oldest first |
| Post assembly | One function builds `Post` for feed, single post, reaction and person page, so that counts and audience are treated in one way |
| Counts | The same conditions as the comment list, in one query part |
| Repeated comment | Insert with the given ID. The same ID, author and post returns the first comment. Anything else is a conflict |
| Comment ID | `CreateCommentRequest` has no ID. The phone core keeps one in memory for the unsent post and text, and drops it after an answer or a changed text |
| Reaction taps | The interface sends one request at a time for a post and then the last choice |
| Report target | Visible person; `can_view_post`; or a comment that the reporter can list |
| Operator commands | Read `DATABASE_URL` only, print to standard output, no request logging. `remove` marks the content, queues its file work and closes the report in one transaction |
| Saved page | One row in `social_cache`, written in one statement. Only a lost connection leads to reading it. Local hide, delete, block and friend removal filter it |
| Pictures | `http://media.localhost/post/...`, with a placeholder on 404. No link or file path reaches the interface |
| After a comment change | The post is read again, so the interface does not count |

## Project Structure

### Documentation (this feature)

```text
specs/005-private-social-feed/
├── spec.md
├── plan.md
├── tasks.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
services/api/src/posts.rs                    feed, one post, hide
services/api/src/interactions.rs             comments, reactions
services/api/src/reports.rs                  reports, operator functions
services/api/src/main.rs                     two commands
services/api/tests/posts.rs                  API tests
crates/mobile-core/src/social.rs             calls, comment ID, saved page
crates/mobile-core/tests/social.rs           phone core tests
apps/mobile/src-tauri/src/social_commands.rs app commands
apps/mobile/src-tauri/build.rs, capabilities/main.json
apps/mobile/src/features/                    Feed, PostView, PostCard, ReportForm
apps/mobile/src/lib/i18n/index.ts            texts in both languages
```

**Structure Decision**: The files follow the owners in the shared design. `social.rs`, `tests/posts.rs`, `main.rs`, `build.rs`, `main.json` and `i18n/index.ts` are also changed by other Phase 1 features, so edits to them are made one at a time.

## Risks

| Risk | Response |
|---|---|
| A post reaches the wrong person (R9 in the [roadmap](../../docs/ROADMAP.md#risks)) | One rule, one assembly function, the full viewer matrix before any screen is built |
| Counts reveal a blocked person | Counts and lists share their conditions; a test compares them for each viewer |
| `can_view_post` for each row is slow as posts grow | Narrow by author first, use `posts_author_idx`, check the plan with synthetic posts by people who are not friends |
| A saved page shows content after access ended elsewhere | Known limit while offline. Replaced at the first online load, filtered after local changes, and stated in the privacy settings |
| The operator removes the wrong content | The list shows the text before the choice. A removal has no undo command |
| Reports are not read | No alert exists in Phase 1. The operator must run the command regularly; agree on this before outside testers join |

## Tests at Each Level

| Level | What |
|---|---|
| Domain | Comment and report text rules exist in `crates/domain/tests/social.rs`. No new rule |
| API | Viewer matrix, paging with inserts, blocked commenter, counts, repeats, conflicts, hide, report, both commands |
| Phone core | Saved page: write, replace, empty, offline, refused, filtered, sign-out. Comment ID reuse. No text in logs |
| Contracts | Existing comparison of generated types. No change is expected |
| Interface | Screen states, repeated taps, kept text, confirmations, labels, both languages |
| On device | Airplane mode, forced stop, TalkBack, 320 dp and 200% text, both languages and themes |
| End to end | E5, E6, E13 and the feed part of E14 in the [test strategy](../../docs/TEST_STRATEGY.md#end-to-end-scenarios) |

An emulator is enough to check these scenarios. A phone model is called supported only after a test on it.

## Complexity Tracking

| Exception | Why | Simpler alternative rejected because |
|---|---|---|
| X: the owner did not review this specification, plan and task list before building | The owner's instruction of 2026-12-25 covers all of Phase 1 without a separate review step | Waiting for a review would go against that instruction. The open points in the specification keep the cautious choice, and the owner can change them |
