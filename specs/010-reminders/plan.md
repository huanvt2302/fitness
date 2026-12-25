# Implementation Plan: Reminders

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

This feature follows the [shared Phase 2 design](../phase-2-design.md), which wins over this file. Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context). No new dependency and no new Android permission.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules in `domain`, storage in `mobile-core`. The interface formats and shows |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | Showing, scheduling and buttons only. Rust decides what is due |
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
| `crates/mobile-core/src/reminders.rs` | `rebuild`, `show`, `answer`, settings |
| `plugins/android-platform/`: `Alarms.kt`, `CoreBridge.kt`, `PlatformPlugin.kt`, `AndroidManifest.xml`, `src/lib.rs`, both `strings.xml` | buttons, private text, daily alarm, state and phone pages |
| `apps/mobile/src-tauri/src/{bridge,jni,android,fitness_commands}.rs` | the JNI functions and F07 commands |
| `features/plan/{Reminders,PlanEdit}.svelte` | settings, help and the question for the permission |

## Risks

| Risk | Response |
|---|---|
| The battery manager of a phone maker stops alarms | Tell the person, open the right page, record results for each phone |
| Kotlin waits for Rust while Rust waits for Kotlin | The JNI functions take no lock of the core, and showing runs on a worker thread. A test replaces alarms with an overdue one |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
