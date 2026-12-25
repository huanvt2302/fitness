# Implementation Plan: Year Recap and Training Details

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

This feature follows the [shared Phase 7 design](../phase-7-design.md), which wins over this file. Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context).

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | All sums, order and ties in `domain`. The page formats and shows |
| II Android only | Pass | The Wear OS app is not built |
| III Limited Kotlin | Pass | No Kotlin |
| IV Privacy-first | Pass | No route of the API is touched, nothing is shared |
| V Offline-first | Pass | Reads the local database only. Missing values stay missing |
| VI Social authorization | Not affected | No social content |
| VII Testable logic | Pass | Time and zone are passed in |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Not affected | The server does not change |
| X Approval first | Exception | See below |

## Files

| Files | Work |
|---|---|
| `crates/contracts/src/training.rs` | Types and two commands |
| `crates/domain/src/training.rs` | Y1 to Y7 and A1 to A6 on plain rows, using `progress.rs` |
| `crates/mobile-core/src/training.rs` | Four queries, `recap_get`, `training_get` |
| `apps/mobile/src-tauri/src/fitness_commands.rs` | Two commands |
| `apps/mobile/src/features/training/`, `lib/i18n/training.ts` | Two screens and their texts |

## Risks

| Risk | Response |
|---|---|
| Phases 2 to 4 are built differently from their designs | T001 compares names and tables first |
| A rule of Phase 2 is copied and the numbers drift apart | Y5 and Y6 share its functions. A test compares the recap of a single year with Progress |
| Numbers are taken for a judgment or medical advice | Neutral words, a sentence on the screen, and a review of the texts |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
