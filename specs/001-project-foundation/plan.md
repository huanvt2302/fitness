# Implementation Plan: Project Foundation and Technical Validation

**Branch**: `001-project-foundation` | **Date**: 2026-12-25 | **Spec**: [spec.md](./spec.md)

## Summary

Create the smallest real version of the app, core, plugin and API, then use it to run eight spikes. Code from S1 to S4 is kept as the foundation. Code from S5 to S8 is kept only if it meets the constitution; otherwise it is removed after its result is recorded.

## Technical Context

**Language/Version**: Rust stable (1.100.1 installed, 1.94 minimum), TypeScript strict, Kotlin as set by the Tauri template

**Primary Dependencies**: Tauri 2.13.1, Svelte 5, Vite, Tailwind CSS, Axum 0.8.9, SQLx 0.9.1, Tokio, Serde, Health Connect client 1.1.0. Exact versions are locked in T003

**Storage**: SQLite on the phone; PostgreSQL and S3-compatible storage in local containers (the local Supabase stack was planned first; see research.md, S8)

**Testing**: cargo test, Vitest, JUnit, Android instrumented tests, written physical-device protocol

**Target Platform**: Android 9 (API 28) and later, target API 37 (decision D2)

**Project Type**: Mobile app and API in one repository

**Performance Goals**: None set. This phase records measurements

**Constraints**: Offline, 16 KB memory pages, no paid service, no real personal data

**Scale/Scope**: One screen, about 12 commands, one plugin, four API endpoints

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules in `domain` and `mobile-core` |
| II Android only | Pass | No other target is generated |
| III Limited Kotlin | Pass | Adapters only, no database access |
| IV Privacy-first | Pass | Synthetic data, no server field for health or route |
| V Offline-first | Pass | US2, US4 and US5 are tested in airplane mode |
| VI Explicit authorization | Pass | S8 uses the shared visibility rule |
| VII Testable logic | Pass | Domain tests need no device |
| VIII Minimal dependencies | Pass | Each is recorded in T003 |
| IX Modular monolith | Pass | One API binary |
| X Approval first | Pass | Approved by the product owner on 2026-12-25 |

The result was the same after the design was completed.

## Project Structure

### Documentation (this feature)

```text
specs/001-project-foundation/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/ipc.md
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
apps/mobile/src/                     UI
apps/mobile/src-tauri/src/           commands and JNI entry points
crates/domain/                       rules
crates/contracts/                    shared types
crates/mobile-core/                  services, SQLite, migrations/
plugins/android-platform/src/        Rust interface
plugins/android-platform/android/    Kotlin
services/api/                        Axum, migrations/, tests/
.github/workflows/ci.yml
```

**Structure Decision**: Three shared crates, one plugin and one API, as explained in [PROJECT_STRUCTURE.md](../../docs/PROJECT_STRUCTURE.md).

## Design

| Topic | Approach |
|---|---|
| IPC | One typed wrapper. Errors use `IpcError`. See [contracts/ipc.md](contracts/ipc.md) |
| Local data | One write connection, WAL, embedded migrations. See [data-model.md](data-model.md) |
| Recording | Service to Rust by JNI, monotonic time, saved per batch |
| Health import | Data and token saved in one transaction |
| Reminders | Full list replaced each time |
| Authorization | `can_view_post` before issuing a link |
| Permissions | Requested at first use; each refusal has a screen state |
| Errors | Typed in each layer, mapped once at the boundary |
| Synchronization | Only Health Connect import and media upload in this phase |

## Implementation Risks

R2, R3, R4 and R6 in the [roadmap](../../docs/ROADMAP.md#risks) matter most here. S1 has no fallback, so it runs first. S6 can change decision 0002, so nothing in F12 is designed further until it passes.

## Dependencies Between Work

```mermaid
graph LR
  Setup --> S1 --> S2 --> S4 --> S5
  S1 --> S3 --> S5
  S4 --> S6
  S3 --> S6
  S3 --> S7
  S4 --> S7
  Setup --> S8
  S1 --> CI
```

## Complexity Tracking

No exception to the constitution is needed.
