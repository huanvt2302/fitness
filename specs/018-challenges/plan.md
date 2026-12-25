# Implementation Plan: Private Challenges

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

Two tables on the server. One whole number for each person, sent by a tap. It follows the [shared Phase 6 design](../phase-6-design.md), which wins over this file. Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context). No new dependency, Android permission, account or cost.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules in `domain/challenge.rs`, used by phone and server |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | No new Kotlin |
| IV Privacy-first | Pass | One number, after a preview, for one group. Imported records never |
| V Offline-first | Pass | The preview works offline. Sharing is never queued |
| VI Social authorization | Pass | `can_view_in_group` for each challenge and number, with entries in the matrix |
| VII Testable logic | Pass | Time, zone and IDs are passed in |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Pass | A new module in the same service |
| X Approval first | Exception | See below |

## Files

| Files | Work |
|---|---|
| `crates/domain/src/challenge.rs` | limits, dates, open days |
| `services/api/src/challenges.rs` | routes |
| `crates/mobile-core/src/groups.rs` | commands and counting |
| `apps/mobile/src-tauri/src/group_commands.rs` | commands |
| `features/groups/{Challenge,ChallengeNew}.svelte`, `lib/i18n/groups.ts` | screens |

## Risks

| Risk | Response |
|---|---|
| People feel pressure to share | No list of who is missing, no reminder, and a sentence that nobody has to share |
| A later change sends more than the number | `deny_unknown_fields` on the body, and a test that reads the request |
| Rules of Google for health data change | Imported records are left out. The owner decides on any change |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
