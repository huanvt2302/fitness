# Implementation Plan: AI Coaching

**Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

This feature follows the [shared design](../phase-8-design.md). Tools and versions are those of [plan 001](../001-project-foundation/plan.md#technical-context).

## Constitution Check

| Principle | Result | How |
|---|---|---|
| I Rust-first | Pass | Rules K1 to K7 in `domain`. The interface shows and collects |
| II Android only | Pass | |
| III Limited Kotlin | Pass | No Kotlin |
| IV Privacy-first | Pass, with a wider use | The first health data that leaves the phone. Only after an agreement that names the service, with a preview, without Health Connect, route or identity |
| V Offline-first | Pass | Saved plans and reviews are local |
| VI Social authorization | Pass | New routes are in the access matrix |
| VII Testable logic | Pass | Provider address, time and key are passed in |
| VIII Minimal dependencies | Pass | `aws-lc-rs` for AES becomes a direct dependency of the API. It is in the build already through `rustls` |
| IX Modular monolith | Pass | One module `ai` in the API |
| X Approval first | Exception | The owner asked for the feature. The design was written before the code but not reviewed |

## Files

| Files | Work |
|---|---|
| `crates/domain/src/coach.rs` | K1 to K7 |
| `crates/contracts/src/coach.rs` | Types and commands |
| `services/api/src/ai/` | Settings, encryption, providers, routes; migration 0006 |
| `crates/mobile-core/src/coach.rs` | Agreement, form, plan, reviews; migration 0009; export |
| `apps/mobile/src/features/coach/`, `features/settings/AiAdmin.svelte`, `lib/i18n/coach.ts` | Screens and texts |

## Risks

| Risk | Response |
|---|---|
| A provider changes its protocol | One small function for each provider with a test of the exact request. The test button shows the owner when it breaks |
| Unexpected cost | Daily limit, hourly limit, off switch, use on the admin screen |
| Harmful advice | Limits in Rust, fixed instructions, warnings, nothing without a tap |
