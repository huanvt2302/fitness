# Implementation Plan: Goals and Analytics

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
| `crates/domain/src/progress.rs` | weeks, months, streak, records and goal weeks as calculations on plain values |
| `crates/mobile-core/src/{progress,goals}.rs` | `analytics_get`, goals and habits |
| `apps/mobile/src-tauri/src/fitness_commands.rs` | the F13 and F14 commands |
| `lib/components/BarChart.svelte`, `features/progress/`, `features/gym/ExerciseView.svelte`, `lib/i18n/progress.ts` | charts, Progress, Goals |

## Risks

| Risk | Response |
|---|---|
| Sums become slow with many records | One query for each view, by the index on `local_date`, measured with 5,000 records |
| Numbers are taken for a judgment | Neutral words, checked in the review of texts |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
