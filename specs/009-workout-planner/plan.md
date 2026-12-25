# Implementation Plan: Workout Planner

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

This feature follows the [shared Phase 2 design](../phase-2-design.md), which wins over this file. Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context). No new dependency and no new Android permission.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules in `domain`, storage in `mobile-core`. The interface formats and shows |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | No new Kotlin |
| IV Privacy-first | Pass | No route of the API is touched. Values stay out of logs and off the locked screen |
| V Offline-first | Pass | Each step is saved at once in the local database |
| VI Social authorization | Not affected | No social content |
| VII Testable logic | Pass | Time and zone are passed in |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Not affected | The server does not change |
| X Approval first | Exception | See below |

## Files

| Files | Work |
|---|---|
| `crates/domain/src/schedule.rs` | `occurrences` with kept dates, rest days and status; `reminders` uses them |
| `crates/mobile-core/src/plans.rs` | plan functions; `save_schedule` and `cancel_schedule` leave `reminders.rs` |
| `apps/mobile/src-tauri/src/fitness_commands.rs`, `watch.rs` | the F06 commands and `PLAN_CHANGED` |
| `features/plan/{Plan,PlanEdit}.svelte`, `features/activity/Activity.svelte`, `lib/i18n/plan.ts` | week, month, edit, and "Today" |

## Risks

| Risk | Response |
|---|---|
| Splitting a plan loses a move or a link | One transaction, and tests with a done, moved and skipped day on each side of today |
| A small screen makes days too narrow to tap | Days are at least 48 px high, and the week list does the same without a grid |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
