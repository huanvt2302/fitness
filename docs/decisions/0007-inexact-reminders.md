# 0007: Reminders without exact alarms

**Status**: proposed

**Decision**: Use `setWindow` with a 10-minute window. Do not request an exact alarm permission.

**Alternatives**: Exact alarms are meant for clock and calendar apps, and need a special permission. WorkManager gives no useful timing guarantee.

**Consequences**: A reminder can arrive several minutes late, or later during battery saving. The settings screen says "around" the chosen time.
