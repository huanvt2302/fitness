# Implementation Plan: Profile and Friend System

**Branch**: `002-phase-1-private-social` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

## Summary

Add the profile and relationship routes to the API, the matching calls to the phone core, and the Friends, person and Profile screens. The [shared Phase 1 design](../phase-1-design.md) holds the decisions, routes, limits, phone core and screens. This plan does not repeat them.

## Technical Context

The versions and tools are those of Phase 0. See [plan 001](../001-project-foundation/plan.md#technical-context). This feature needs no new dependency of its own, no new table and no new Android permission. Its tables are in `services/api/migrations/0001_foundation.sql` and `0002_private_social.sql`.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Text rules are in `crates/domain/src/social.rs`. Relationship rules are in the API. The interface shows results only |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | None in this feature. The photo picker belongs to 004 |
| IV Privacy-first | Pass | No health or route data. Names, search text and codes stay out of logs |
| V Offline-first activity | Pass | Activity recording is not touched. One's own profile can be read offline |
| VI Explicit authorization | Pass when T015 passes | Every route checks the current relationship and is tested with nine viewer types |
| VII Testable logic | Pass | Text rules need no device. Core tests use a local stand-in for the API |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Pass | One module, `people`, in the existing API |
| X Approval first | Pass, with a note | The owner's instruction of 2026-12-25 is taken as approval. These files have not been reviewed line by line |

## How it uses the shared design

| Part of the design | Used for |
|---|---|
| [Decisions](../phase-1-design.md#decisions) P4, P5, P6 | Requests by user ID, private declines, codes |
| P8, P9 | Preparing and showing profile pictures |
| [API](../phase-1-design.md#api) | Rows from `PATCH /me` to `POST /invites/accept`, without `GET /users/{id}/posts` (005), and the limits |
| Jobs | Deleting old pictures, clearing declined requests and expired codes |
| [Phone core](../phase-1-design.md#phone-core) | `social.rs` for people, `api.rs` for calls, `social_cache` for one's own profile |
| [Screens](../phase-1-design.md#screens) | Friends and Profile tabs, a person, close friends |

Types and command names are in `crates/contracts/src/social.rs` and `typescript.rs`. The commands are `profile_me`, `profile_update`, `profile_set_avatar`, `profile_get`, `friends_*` and `invite_*`.

## Files

```text
services/api/src/people.rs              routes and rules
services/api/src/limits.rs, jobs.rs     shared with the other Phase 1 features
services/api/tests/people.rs            routes, viewers, simultaneous actions
crates/mobile-core/src/social.rs        calls and saved profile
crates/mobile-core/src/pictures.rs      profile pictures, added to the part from 004
crates/mobile-core/tests/social.rs
apps/mobile/src-tauri/src/social_commands.rs, build.rs, capabilities/main.json
apps/mobile/src-tauri/src/media_address.rs   profile pictures, added to the part from 004
apps/mobile/src/features/{Friends,Person,PeopleList,Profile}.svelte, with a test beside each
apps/mobile/src/lib/i18n/index.ts
```

The design names the owner of each folder but not every file. `social_commands.rs` and the four screen names are proposals. `PeopleList` serves friends, requests and close friends.

## Order of work

1. Settle the [open points](./spec.md#open-points), because OP-6 and OP-9 change shared types.
2. Build the API, then the phone core, then the commands, then the screens.
3. The phone work needs the session and `api.rs` from 002. The picture story also needs the picker, upload and app-only picture address from 004. `GET /me` and `POST /me` are built in 002, and the "Blocked people" screen in 006. The API work here needs only the sign-in check.

## Risks

| Risk | Response |
|---|---|
| Two actions on the same pair at the same moment leave a wrong state, for example an accept that survives a block | Lock the pair inside the transaction before reading it. Test simultaneous request, accept, block and code entry |
| A decline becomes visible through a list, its order, a page marker, the relationship or a repeated request | Treat pending and declined alike in every query for the sender, and order by the time of sending. Compare all answers before and after a decline |
| `_` is allowed in usernames and is also a wildcard in SQL `LIKE` | Escape it, and test two names that differ only there |
| A close-friend mark reaches the wrong person | `isCloseFriend` describes only the caller's own list. Test it from the other side |
| A route is added without an access test | The matrix test keeps a list of this feature's routes with nine results each. Review it whenever a route is added |
| A page of 20 people asks for up to 20 pictures, each with an access check | Load a picture only when its row is on screen. Stay below the read limit |
| A code appears in a log, since `Invite` can be printed for debugging | Never log responses. Test that a code is absent from captured logs |

## Tests

| Level | Covers | Where |
|---|---|---|
| Domain | Usernames, search text, display name, bio, code format | `crates/domain/tests/social.rs`, partly present |
| API | Every route for nine viewers, limits, pages, simultaneous and repeated actions, clearing jobs, picture storage | `services/api/tests/people.rs`, with real PostgreSQL and storage in Docker |
| Contracts | Generated TypeScript matches | `pnpm types:check` |
| Phone core | Saved profile, offline, lost answers, limit reached, no automatic repeat | `crates/mobile-core/tests/social.rs` |
| Interface | States, repeated taps, confirmations, both languages, labels | Vitest, beside each screen |
| Emulator | E2, E3 and E13 from the [test strategy](../../docs/TEST_STRATEGY.md#end-to-end-scenarios), force-stop, airplane mode, 320 dp, 200% text, TalkBack | Written steps in T023 |

An emulator result is not reported as proof for a physical phone.

## Complexity Tracking

No exception to the constitution is needed.
