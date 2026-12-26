# Implementation Plan: Gym Tracker

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

**Changed**: 2026-12-26. Migration 0014, `domain::guided`, the guided screen and the quick log are planned in [F32](../030-guided-workout/plan.md).

This feature follows the [shared Phase 2 design](../phase-2-design.md), which wins over this file. Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context). No new dependency and no new Android permission.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules in `domain`, storage in `mobile-core`. The interface formats and shows |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | The rest notification only. Rust decides when a rest starts and how long it is |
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
| `crates/domain/src/gym.rs` | limits, suggestion and record rules |
| `crates/mobile-core/src/gym.rs`, `workouts.rs` | exercises, routines, sets, rest and history |
| `plugins/android-platform/`: `RestTimer.kt`, `PlatformPlugin.kt`, `src/lib.rs`, both `strings.xml` | `restShow` and `restHide` with both alarms |
| `apps/mobile/src-tauri/src/fitness_commands.rs` | the F09 commands, permission question and rest calls |
| `features/gym/`, `features/activity/Session.svelte`, `lib/i18n/gym.ts` | sets, rest bar, exercises, routines |

## Risks

| Risk | Response |
|---|---|
| Android drops the exact alarm when the app is cached | A second, inexact alarm and a countdown drawn by Android. Measured on a phone before it is called reliable |
| Suggested values are taken for advice | They are only values the person entered before, or their own target |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
