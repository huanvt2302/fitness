# 0006: Generate TypeScript types from Rust

**Status**: accepted 2026-12-25 with the Phase 0 plan, confirmed by spike S2, with `ts-rs`

**Decision**: Types in `crates/contracts` generate the TypeScript types. One small wrapper calls Tauri commands. CI fails when generated files are outdated. OpenAPI is generated from the same types for the REST API.

**Alternatives**: `tauri-specta` also generates command functions, but its version for Tauri 2 is still a release candidate. S2 compares it with `ts-rs`. Handwritten types drift.

**Consequences**: Command names and their types are linked by one checked mapping.
