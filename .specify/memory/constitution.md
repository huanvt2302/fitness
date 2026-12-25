# FitnessCircle Constitution

<!-- Status: DRAFT 1.0.0, awaiting product-owner ratification. Written by hand from the Spec Kit v1.5.1 constitution template because Spec Kit is not installed yet. -->

## Core Principles

### I. Rust-First Application Architecture
Domain entities, business rules, calculations, validation, persistence, synchronization and API clients MUST be written in Rust. TypeScript MUST NOT contain a business rule. A rule MUST exist in exactly one place.

*Rationale: one tested implementation serves the app, the recording service and the backend.*

### II. Android-Only Platform Scope
The product targets Android phones, packaged with Tauri 2. iOS, desktop, public web and Wear OS targets MUST NOT be added without a separate approved decision.

### III. Kotlin Restricted to Necessary Android Integrations
Kotlin MUST be limited to calling Android APIs that Rust or a maintained Tauri plugin cannot reliably reach. Kotlin code acquires data, forwards it and reports status. It MUST NOT calculate, deduplicate, decide or write to the application database.

### IV. Privacy-First Data Management
Raw health measurements and detailed routes MUST stay on the device. Anything sent to the server from a personal activity MUST be a limited summary that the user selected and previewed. Health, route and credential data MUST NOT appear in logs, analytics, notifications on the lock screen or test fixtures.

### V. Offline-First Physical Activity Tracking
Planning, recording, editing and reviewing personal activity MUST work without a network connection. Recording state MUST be persisted during the activity, not at the end. Unavailable data MUST be shown as unavailable, never as zero.

### VI. Explicit Authorization for Social Content (NON-NEGOTIABLE)
The backend MUST authorize every read and write of social content, including media, on each request. The default post visibility is ONLY_ME. Every new endpoint MUST ship with tests for the owner, an allowed viewer, an unrelated user and a blocked user.

### VII. Testable Business Logic
Domain logic MUST run in `cargo test` without a device, network or database. Time, randomness and external services MUST be injected. A task is complete only when its required tests have run and passed.

### VIII. Minimal and Justified Dependencies
Each new dependency needs a stated reason, a compatible license and evidence that it supports the Android targets where it is used. Versions MUST be verified, never assumed. Paid services need product-owner approval.

### IX. Modular Monolith
The backend is one deployable Rust service with internal modules. Microservices, event brokers, Redis and Kubernetes MUST NOT be introduced without a measured requirement and an approved decision record.

### X. Specification Approval Before Implementation
No feature code is written before the product owner approves its specification, plan and tasks. Priority order is P0, then P1, then P2.

## Product Constraints

- Photo sharing and activity tracking are independent. The product MUST NOT require a photo, a check-in, a location check or publication to record a workout.
- The product MUST NOT rank bodies, score appearance, punish rest days or require daily streaks.
- The initial beta is for adults only.
- Fitness figures MUST NOT be presented as medical advice.

## Development Workflow and Quality Gates

1. Each feature follows specify, clarify, plan, checklist, tasks, analyze, implement and converge, using the commands in the installed Spec Kit version.
2. Critical findings from analyze MUST be resolved before implementation.
3. Checklist items owned by a reviewer are ticked only by that reviewer.
4. Formatting, linting, type checks and tests MUST pass. Warnings are fixed, not suppressed to get a passing build.
5. Compatibility with a phone or watch is claimed only after a test on that model, recorded in `docs/DEVICE_COMPATIBILITY.md`.
6. Publishing, deploying and creating paid resources need explicit product-owner approval.

## Governance

This constitution takes precedence over other project documents. An amendment needs a written reason, product-owner approval and an update to affected specifications. Versions follow semantic versioning: major for removing or redefining a principle, minor for adding one, patch for wording. Each implementation plan includes a Constitution Check, and any exception is recorded in its Complexity Tracking table.

**Version**: 1.0.0-draft | **Ratified**: pending product-owner approval | **Last Amended**: 2026-12-25
