# Implementation Plan: Group Events

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

Two tables on the server, and the planner of Phase 2 for reminders. It follows the [shared Phase 6 design](../phase-6-design.md), which wins over this file. Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context). No new dependency, Android permission, account or cost.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules on the server and the same text functions on the phone |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | No new Kotlin |
| IV Privacy-first | Pass | Place is typed by a person. No position is read |
| V Offline-first | Pass | Events are readable offline. The reminder is local |
| VI Social authorization | Pass | `can_view_in_group` for each event and answer, with entries in the matrix |
| VII Testable logic | Pass | Time, zone and IDs are passed in |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Pass | A new module in the same service |
| X Approval first | Exception | See below |

## Files

| Files | Work |
|---|---|
| `services/api/src/events.rs` | routes |
| `crates/mobile-core/src/groups.rs` | commands |
| `apps/mobile/src-tauri/src/group_commands.rs` | commands |
| `features/groups/{Event,EventEdit}.svelte`, `router.svelte.ts` and the plan form of Phase 2 | screens |

## Risks

| Risk | Response |
|---|---|
| Someone relies on a notice and has not opened the app | The list says that notices appear only when the app is opened |
| Time and place tell others where a person will be | Only the group sees them, the form says so, and they are deleted after 30 days |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
