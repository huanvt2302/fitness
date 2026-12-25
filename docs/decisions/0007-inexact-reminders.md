# 0007: Reminders without exact alarms

**Status**: accepted 2026-12-25 with the Phase 0 plan, changed by spike S7

**Decision**: Give each reminder two alarms: `setWindow` with a 10-minute window, and `setAndAllowWhileIdle`. The first to arrive shows the notification and cancels the other. Do not request an exact alarm permission.

**Why two**: In S7, `setWindow` alone delivered nothing while the phone slept deeply, and the 13 due reminders arrived together when it woke.

**Alternatives**: Exact alarms are meant for clock and calendar apps, and need a special permission. WorkManager gives no useful timing guarantee.

**Consequences**: A reminder can arrive several minutes late, or later during battery saving. The settings screen says "around" the chosen time.
