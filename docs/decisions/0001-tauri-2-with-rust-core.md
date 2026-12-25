# 0001: Tauri 2 with a Rust core and Svelte UI

**Status**: accepted 2026-12-25 with the Phase 0 plan, confirmed by spikes S1 and S2 on an emulator

**Context**: The specification requires Rust, Android and Tauri 2. Tauri 3 is in alpha.

**Decision**: Use the latest stable Tauri 2. Use plain Svelte 5 with Vite, not SvelteKit. Keep Tauri types out of `domain` and `mobile-core`.

**Alternatives**: SvelteKit in static mode adds routing conventions without a benefit here. A Kotlin app is ruled out by the specification.

**Consequences**: Native functions need a plugin. A migration to Tauri 3 is likely later and stays limited to `src-tauri` and the plugin. If S1 fails, the choice of framework returns to the product owner.
