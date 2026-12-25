# Implementation Plan: Home Screen Widget

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

One `AppWidgetProvider` with `RemoteViews`. Rust decides what may be shown. It follows the [shared Phase 6 design](../phase-6-design.md), which wins over this file. Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context). No new dependency, Android permission, account or cost.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rust decides and counts. Kotlin formats and shows |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | Kotlin only holds the widget, which Android demands |
| IV Privacy-first | Pass | Neutral until chosen. Neutral after sign-out or an error |
| V Offline-first | Pass | Local data only |
| VI Social authorization | Pass | Shows no social content |
| VII Testable logic | Pass | Time, zone and IDs are passed in |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Pass | No change |
| X Approval first | Exception | See below |

## Files

| Files | Work |
|---|---|
| `crates/mobile-core/src/widget.rs` | settings and `WidgetView` |
| `apps/mobile/src-tauri/src/{jni,bridge,widget_commands}.rs` | `widgetRead`, three commands, `widget_refresh` after changes |
| `plugins/android-platform`: `FitnessWidget.kt`, `CoreBridge.kt`, `res/layout/widget.xml`, `res/xml*/widget_info.xml`, texts | the widget |
| `features/settings/WidgetScreen.svelte`, `lib/i18n/journey.ts` | the choices |

## Risks

| Risk | Response |
|---|---|
| The phone maker stops hourly renewal | Every change in the app renews it. The screen says that it can be old |
| The home screen of the OPPO phone cuts the text | A test on that phone by the owner. Lines cut with "…" |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
