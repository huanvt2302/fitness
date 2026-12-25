# Implementation Plan: Private Photo Sharing

**Branch**: `002-phase-1-private-social` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

## Summary

Complete the photo path that Phase 0 proved in spike S8. The API gets posts and clean-up jobs. The phone gets a picture importer, a persistent upload queue, a permission-checked picture address and the compose, view and edit screens.

The [shared Phase 1 design](../phase-1-design.md) holds the decisions, routes, limits, phone core and screens. This plan only says how F04 uses them.

## Technical Context

**Language/Version**: Rust, TypeScript strict and Kotlin, at the versions already locked in the repository

**Primary Dependencies**: Those in the shared design. F04 adds none by itself. Android 9, the oldest supported version, already has the picture decoder that is needed

**Storage**: Existing tables. Server: `posts`, `post_media`, `jobs`. Phone: `pending_uploads`, with picture files in the app's private folder. No new migration

**Testing**: cargo test, Vitest, Android instrumented tests, written device check

**Target Platform**: Android 9 (API 28) and later

**Constraints**: Offline publishing, one picture in memory at a time, no original kept, no link in the interface

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Caption and audience rules in `domain`; queue and retry in `mobile-core` |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | Kotlin opens the picker or camera, decodes and writes one file. It does not upload, retry or touch the database |
| IV Privacy-first | Pass | Metadata removed on the phone and again on the server; no health or route field |
| V Offline-first | Pass | Publishing is saved locally first. Activity tracking does not depend on this feature |
| VI Explicit authorization | Pass | `can_view_post` on each read; default `ONLY_ME`; nine viewers tested |
| VII Testable logic | Pass | API, clock and files are injected in core tests |
| VIII Minimal dependencies | Pass | None added by F04 |
| IX Modular monolith | Pass | Modules and jobs in the one API process |
| X Approval first | Pass, with a note | Approved by the owner's instruction for the whole phase, not line by line |

## Use of the Shared Design

| Topic | Part of the design |
|---|---|
| IDs and repeated requests | P3 |
| Audience shown only to the author | P7 |
| Preparing a picture | P8 |
| Picture address and saved copies | P9, "Pictures in the interface" |
| Retry and its limit | P10 |
| Routes | `/media/*`, `POST /posts`, `GET`, `PATCH`, `DELETE /posts/{id}`, `/posts/{id}/media/{mediaId}` |
| Rate limits and jobs | "Rate limits", "Jobs" |
| Interface types | `MediaDraft`, `PublishRequest`, `PendingPost`, `Post`, `UpdatePostRequest` in [social.rs](../../crates/contracts/src/social.rs) |

F05 owns `/feed` and also uses `GET /posts/{id}`. F04 does not build `/users/{id}/posts` (`post_list`); it belongs with the lists of F05. F15 also uses the job that erases deleted posts. Each is built once. F02 uses the same importer and address for profile pictures.

## Files

```text
services/api/src/posts.rs                 create, read, change, delete
services/api/src/media.rs                 delete an unused picture
services/api/src/jobs.rs                  erase files, unused pictures and deleted posts; started in main.rs
services/api/tests/{posts,media}.rs
crates/mobile-core/src/uploads.rs         pending posts and retry
crates/mobile-core/src/pictures.rs        permission check and saved copies
crates/mobile-core/src/social.rs          read, change, delete
crates/mobile-core/tests/{uploads,pictures}.rs
plugins/android-platform/android/.../Pictures.kt        picker, camera, decoding
plugins/android-platform/android/.../PicturesTest.kt
plugins/android-platform/src/lib.rs
apps/mobile/src-tauri/src/post_commands.rs              commands
apps/mobile/src-tauri/src/media_address.rs              http://media.localhost/
apps/mobile/src-tauri/{build.rs,tauri.conf.json,capabilities/main.json}
apps/mobile/src/features/                 Compose, PendingPosts, PostPicture, EditPost, with tests
apps/mobile/src/lib/i18n/index.ts         English and Vietnamese text
```

Each folder has the owner named in the design. Contracts, domain rules, migrations and the API files listed there as fixed are not changed by this feature.

## Order

Server first, because the phone core is tested against its rules. Then the importer, queue and commands, which together make User Story 1 work. Viewing, retry, editing and the camera follow. The open points in [spec.md](./spec.md#open-points) need an answer before the tasks that name them.

## Risks

| Risk | Response |
|---|---|
| A picture reaches the wrong person | One rule in the database, nine viewers on each route, identical refusals, saved copies checked on every view |
| A retry creates a second post, or brings back a deleted one | IDs chosen on the phone, tests that cut the connection after each step, OP-6 |
| Large files never finish on a slow connection | Pictures limited to 2048 px, OP-4 |
| A very large picture uses too much memory | Android reduces it while decoding; one at a time; tested with a large synthetic picture |
| Android ends the app while the camera is open | Known limit under OP-5; choosing the picture afterwards still works |
| Photo storage is not chosen (D5) | Tests use the local S3-compatible service. The real service must be tested before use |
| Phone makers change the picker or camera app | A result is claimed only for a tested model |

## Tests

| Level | What is proved |
|---|---|
| Domain | Caption rules, already in `crates/domain`. F04 adds none |
| API | Nine viewers for each route and audience; repeats; foreign, unready and used pictures; changes by the wrong person; limits; jobs |
| Phone core | Queue across restarts, lost answers at each step, delays, cancel, sign-out, saved-copy rules |
| Contracts | Generated types match; no health, route or location field |
| Frontend | Audience in words, repeated taps, all picture states, kept text, both languages |
| Android plugin | Rotation, size, metadata removal, HEIC, unreadable file, cancel, screen recreated |
| End to end | E4, E5, E6, E13 and E14 of the [test strategy](../../docs/TEST_STRATEGY.md#end-to-end-scenarios) on an emulator, then a written check on a phone |

## Complexity Tracking

No exception to the constitution is needed.
