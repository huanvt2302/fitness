# Implementation Plan: Private Groups and Notifications

**Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

Two tables for groups, one column on posts, one more branch in `can_view_post`, and a table of notifications that holds only IDs. It follows the [shared Phase 6 design](../phase-6-design.md), which wins over this file. Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context). No new dependency, Android permission, account or cost.

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules in SQL and Rust on the server, checked again on the phone |
| II Android only | Pass | No other target |
| III Limited Kotlin | Pass | No new Kotlin |
| IV Privacy-first | Pass | Nothing is shared without choosing the group. Declining and blocking stay private |
| V Offline-first | Pass | Saved copies are readable. Posts keep using the upload queue |
| VI Social authorization | Pass | `can_view_post`, `can_view_in_group` and `can_view_notification` decide on every access. The matrix covers every route |
| VII Testable logic | Pass | Time, zone and IDs are passed in |
| VIII Minimal dependencies | Pass | None added |
| IX Modular monolith | Pass | New modules in the same service |
| X Approval first | Exception | See below |

## Files

| Files | Work |
|---|---|
| `services/api/migrations/0005_groups.sql` | all tables of the phase |
| `services/api/src/{groups,notifications}.rs` | new routes |
| `services/api/src/{posts,interactions,people,account,jobs,reports,limits,shared,export}.rs` | group audience, `remove_member`, `delete_group`, reports, clearing up, export |
| `crates/mobile-core/src/{groups,notifications,social,uploads,copies,privacy}.rs` | commands, saved copies, audience of own posts |
| `apps/mobile/src-tauri/src/group_commands.rs` | commands |
| `features/groups/`, `features/notifications/`, changes in Compose, AudienceChoice, EditPost, PostCard, Person, DeleteData, Friends, Feed, ReportForm | screens |

## Risks

| Risk | Response |
|---|---|
| A query forgets a block or a membership | One SQL function for each question, and the matrix for each route |
| The installed app cannot read a new value | FR-013 with a test that uses the old types |
| Deadlocks between changes of people and groups | One order of locks (G1), with tests that run both at once |
| A restored backup brings back removed members | Added statements for D13, a decision of the owner |

## Complexity Tracking

| Exception | Reason | Simpler choice not taken |
|---|---|---|
| Principle X: the owner did not review this specification before building | The owner asked for all remaining phases to be built overnight. The design records it | Waiting for a review, against that instruction |
