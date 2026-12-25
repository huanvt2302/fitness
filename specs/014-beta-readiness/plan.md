# Implementation Plan: Beta Readiness

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md) | **Design**: [phase-5-design.md](../phase-5-design.md)

## Summary

Export and restore through one ZIP, one screen for all data, local deletion, local problem notes, a complete list of error texts, two public pages, one API route, two operator commands, checks for release, and the prepared documents. Types, SQL, rules, texts and file owners are in the design and are not repeated.

## Technical Context

**Language/Version**: As fixed in Phase 0. **Dependencies**: none added; Jackson is raised to a repaired version. **Storage**: SQLite migration 0007; no migration for the API. **Testing**: `cargo test`, Vitest, instrumented tests on the two installed emulators. **Platform**: Android 9 and later. **Needs first**: Phases 2 to 4 merged, with migrations 0004 to 0006.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Content, format, checks and restoring are in Rust |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | Kotlin opens Android's dialogs, packs, unpacks and reports. Limits come from Rust |
| IV Privacy-first | Pass | The file goes only where the person puts it, and only to places on the phone or connected to it. Faults stay on the phone |
| V Offline-first | Pass | Only the social part of the file needs a connection |
| VI Explicit authorization | Pass | One route, only about oneself, with tests. The public pages hold no personal data |
| VII Testable logic | Pass | Files, time and server answers are given to the core |
| VIII Minimal dependencies | Pass | ZIP comes from Android, GPX and CSV are written by hand |
| IX Modular monolith | Pass | Two new modules in the API |
| X Approval first | Exception | The owner ordered all remaining phases before reading this specification |

## Tests

| Level | Where |
|---|---|
| Format and rules | `crates/mobile-core/tests/archive.rs`: round trip of every kind, the first file of version 1 kept for later versions, every damaged file, limits, merging, a stop in the middle |
| Data and deletion | `tests/data.rs`: counts, every table named as deleted or kept, search in database and journal |
| Migration | `tests/storage.rs`: from 0006 with data |
| Problems and logs | `tests/problems.rs`, `tests/redaction.rs` |
| API | `tests/{export,pages,matrix,log_of_a_visit}.rs` |
| Kotlin | `TransferTest.kt` with a document provider of the test: save, read again, closed, full, refused, changed name, too many entries, wrong sizes. `ProblemTest.kt` |
| Screens | `features/data/data.test.ts`: every state, both languages. `test/accessibility.test.ts`: every route. `test/errors.test.ts`: every pair |
| By hand | Emulators, then the [rehearsal](restore-rehearsal.md) and the [device protocol](device-protocol.md). Results in `validation.md` |

## Order

1. The fixed commit. 2. Core, API, Kotlin, screens and scripts at the same time. 3. Integration on the emulator. 4. Accessibility, measurements, security and old Android. 5. Rehearsals and documents.

The API can be deployed at any time before the app, because it only adds.

## Complexity Tracking

| Exception | Why | Simpler alternative rejected because |
|---|---|---|
| Built before a separate review (X) | The owner's instruction of 2026-12-25 | Waiting contradicts the instruction |
| A list of all error pairs | "100% of errors have a text" cannot be shown otherwise | Searching the source for texts misses what is built from constants |
