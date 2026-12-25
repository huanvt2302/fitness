# Implementation Plan: Health Connect and Watch Data

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md) | **Design**: [phase-3-design.md](../phase-3-design.md)

## Summary

Complete the Phase 0 import: connection for each account, steps, late values, full reading after an expired token or a new permission, deletions on both sides, overlap with undo, source display, and removal. Types, SQL, rules, texts and file owners are in the design and are not repeated.

## Technical Context

**Language/Version**: As fixed in Phase 0. **Dependencies**: none added; `connect-client` 1.1.0 stays. **Storage**: SQLite migration 0005. **Testing**: `cargo test`, Vitest, instrumented tests on an Android 14 or later emulator. **Platform**: Android 9 and later. **Needs first**: Phase 2 merged, with migration 0004.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Import, overlap, waiting time and deletion are in Rust |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | Kotlin reads and forwards. Adding up the distance of a session and mapping types exist since Phase 0 |
| IV Privacy-first | Pass | Nothing leaves the phone; `payload_json` is removed |
| V Offline-first | Pass | Only installing Health Connect needs internet |
| VI Explicit authorization | Not affected | No endpoint |
| VII Testable logic | Pass | `HealthSource` and the time are given to the core |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Not affected | No server part |
| X Approval first | Exception | The owner ordered all remaining phases before reading this specification |

## Corrections to existing code

| Today | Problem | Correction |
|---|---|---|
| Paging ends only on `null` | Older Health Connect versions end with `""`: endless reading | `isNullOrEmpty` |
| Equal `modified_ms` counts as unchanged | Distance and heart rate written later are never seen | Compare values |
| An expired token reads from the last import | Sessions delivered late are lost | Read 30 days |
| A missing value replaces the stored one | Withdrawing a permission would erase values | Keep it when the type was not allowed |
| Own sessions are not compared when saved after an import | Totals count twice | `overlap::resolve` at each completion |
| Sessions freed from a winner are not compared again | They can count twice | Steps 1 to 3 in the design |
| A session kept for its notes has lost its import row | It would look like an own record | Its source decides, not the row |
| Deleting a session deletes the import row | The next reading brings it back | `ON DELETE SET NULL` |

## Tests

| Level | Where |
|---|---|
| Rules | `crates/domain/src/health.rs`, `crates/mobile-core/tests/{health_import,health_connection,overlap}.rs`; the existing fake gains permissions, steps and late values |
| Migration | `crates/mobile-core/tests/storage.rs`: from 0004 with imported data |
| Logs | `crates/mobile-core/tests/redaction.rs`: an import with known app, device and values |
| Kotlin | `HealthReaderTest.kt`: steps, device kind, permissions in each answer. Android 14 or later only |
| Screens | `features/health/health.test.ts`: every state, both dialogs, automatic import, a permission sheet that closes while the page becomes visible, both languages |
| By hand | Emulator in airplane mode: connect, import twice, withdraw, disconnect, delete. Results in `validation.md` |

## Complexity Tracking

| Exception | Why | Simpler alternative rejected because |
|---|---|---|
| Built before a separate review (X) | The owner's instruction of 2026-12-25 | Waiting contradicts the instruction |
