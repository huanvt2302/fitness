# 0002: Rust is the only database writer

**Status**: proposed

**Context**: A run must continue when the WebView is gone. If Kotlin saved samples itself, there would be two writers and two sets of rules.

**Decision**: The Kotlin service sends sample batches to Rust by JNI in the same process. Rust validates and saves them through its single write connection.

**Alternatives**: Room in Kotlin duplicates the model. Sending samples through the WebView loses them when it is destroyed. A separate process adds locking and lifecycle problems.

**Fallback**: If S6 shows JNI is unreliable without an activity, Kotlin appends samples to a private file and Rust imports it. Kotlin still does not open the database.

**Consequences**: The Rust core must start without Tauri. JNI code must catch panics.
