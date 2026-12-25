# Implementation Plan: Fitness Journey

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

A private page made of local records and the person's own posts. It follows the [shared Phase 6 design](../phase-6-design.md), which wins over this file. Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context). No new dependency, Android permission, account or cost.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Counting and milestones in `domain`. The interface shows |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | No new Kotlin |
| IV Privacy-first | Pass | Stays on the phone. The list of photos is deleted at sign-out |
| V Offline-first | Pass | Works from SQLite. Only new photos need a connection |
| VI Social authorization | Pass | Uses the existing route for one's own posts |
| VII Testable logic | Pass | Time, zone and IDs are passed in |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Pass | No change |
| X Approval first | Exception | See below |

## Files

| Files | Work |
|---|---|
| `crates/domain/src/journey.rs` | `milestones`, months |
| `crates/mobile-core/src/journey.rs`, `src/{social,accounts}.rs` | `journey_get`, `journey_read_photos`, deletion of the list |
| `apps/mobile/src-tauri/src/social_commands.rs` | two commands |
| `features/journey/Journey.svelte`, `lib/i18n/journey.ts` | the page |

## Risks

| Risk | Response |
|---|---|
| Someone compares pictures of their body | No side by side view and no words about change |
| Many pages of posts are slow | At most 20 pages, read in the background while the saved list is shown |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
