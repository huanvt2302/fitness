# Implementation Plan: Activity Tracking

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

This feature follows the [shared Phase 2 design](../phase-2-design.md), which wins over this file. Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context). No new dependency and no new Android permission.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules in `domain`, storage in `mobile-core`. The interface formats and shows |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | One command that reads the boot count |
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
| `crates/domain/src/stopwatch.rs`, `activity.rs`, `health.rs` | the stopwatch rules 1 to 6, `check_entry`, and the new condition of `is_same_activity` |
| `crates/mobile-core/src/activities.rs`, `workouts.rs` | activity and timer functions, with `ConflictIn("activity", "open")` in `runs.rs` |
| `apps/mobile/src-tauri/src/fitness_commands.rs`, `build.rs`, `capabilities/main.json` | the F08 commands and what follows them |
| `plugins/android-platform/`: `PlatformPlugin.kt`, `src/lib.rs` | `bootCount` |
| `features/activity/`, `lib/router.svelte.ts`, `Shell.svelte`, `lib/i18n/activity.ts`, `fields.ts` | the Activity tab, `TimerStart`, `Session` for a timer, `Activities`, `ActivityView`, `ActivityEdit`, `RunScreen`, `HealthScreen` |

## Risks

| Risk | Response |
|---|---|
| The time is wrong after a restart that nobody noticed | Android's boot count is stored with each stretch. `uncertain` after a restart and whenever the clocks disagree by more than 5 minutes, and the person confirms |
| The page and Rust show different times | The page counts only between two answers of Rust |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
