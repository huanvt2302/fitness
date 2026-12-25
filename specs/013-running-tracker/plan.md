# Implementation Plan: Running GPS Tracker

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

## Summary

Extend the Phase 0 recorder, run service and foreground service. Types, SQL, rules with numbers, screens, texts and file owners are in the [shared Phase 4 design](../phase-4-design.md) and are not repeated here. One migration, no new dependency, no server change.

## What the trial has and what changes

| Part | Exists | Changes |
|---|---|---|
| `recorder.rs` | States, distance, gaps, limits | Splits, current pace, time without signal, lost time, recovery from a wrong point, a step limit that follows the accuracy |
| `runs.rs` | Start, append, commands, recovery, watching | Saves splits, 24-hour limit, clearer conflicts, link to the plan. `recover` is removed |
| `RecordingService.kt` | GPS, heartbeat, pause and resume in the notification | Wake lock, finish, fewer updates, notice after a restart |
| Interface | One test section | Its own screens and one store |

Faults of the trial that this work corrects:

- The saved state of a finished run keeps its last position. Deleting `route_points` alone would leave it behind (G7 and the migration).
- Finishing a paused run moves its end to the moment of finishing (G5).
- After standing still, a single wrong position can add hundreds of metres (G1).
- Active time goes on in the view when the service has died but the process lives (G5).
- A refresh without a service creates one that never ends (K2).
- After a restart of the phone nothing tells about the unfinished run (K9).

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Distance, pace, splits, checks and drawing are in `crates/domain`. The interface formats, and lets the clock run on for at most 15 s between updates |
| II Android only | Pass | |
| III Limited Kotlin | Pass | Kotlin reports facts, forwards positions and shows the notification |
| IV Privacy-first | Pass | No coordinates in the interface, logs or notifications |
| V Offline-first | Pass | Nothing needs a network. Every batch is saved |
| VI Explicit authorization | Not affected | No social endpoint |
| VII Testable logic | Pass | Clock and positions are injected |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Not affected | |
| X Approval first | Exception | See [Complexity Tracking](#complexity-tracking) |

## Order of work

1. Contracts, generated types and migration in one commit.
2. Core, Kotlin with shell, and screens at the same time. The screens use the invented core of `test/app.ts`.
3. Integration: all checks, emulator scenarios, documents.

## Tests at each level

| Level | Covers |
|---|---|
| Domain | Each rule G1 to G14 with a value at, below and above its limit; property test for SC-003; loading a saved state of the trial from a fixed JSON text; drawing with loops, gaps, the 180th meridian, short and very long runs; every combination of facts that gives a problem or warning |
| Phone core | Migration with an old finished and an old open run; splits saved with their points; restart in the middle of a kilometre; overlap in both orders, with a reviewed session and with a manual entry; deleting a route, checked by searching all tables for its coordinates; `redaction.rs` with a run |
| Contracts | Generated types match and contain no `latitude` or `longitude` |
| App shell | `FINISH` through the bridge; refusals leave no run; a silent run starts the service again, also while the app stays open; a failure pauses it |
| Interface | Each state of the table in the design, both languages, repeated taps, dialogs, finishing from the notification while the screen is open, signed out with an open run |
| Android, on an emulator | Notification in each state and on a locked screen, actions, service without a session ends, wake lock held and released, `recordingCheck` with location on and off |
| End to end, on an emulator | E11: a replayed route in airplane mode with screen off, process killed, phone restarted |
| Physical | [Field protocol](./field-protocol.md), by the owner |

## Risks

| Risk | Response |
|---|---|
| Maker's battery manager stops recording (R2) | Wake lock, automatic restart when the app opens, missing time shown, guidance, field protocol |
| Battery use (R5) | Fewer notifications, no updates to a hidden page, GPS off while paused. Measured by the owner, with a rule for what follows |
| Limits do not fit real GPS | All in one struct, with the protocol's table of what to change |
| Phases 2 and 3 name something differently | All joins are in one table of the design. Integration compares it first |
| An unfinished run of the trial cannot be read | Defaults for new fields, and a test with a fixed old state |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification, plan and tasks before building | The owner asked on 2026-12-25 to implement all remaining phases while away | Waiting for a review, which the owner's instruction excludes. All decisions are listed as T1 to T16 for a later review |
