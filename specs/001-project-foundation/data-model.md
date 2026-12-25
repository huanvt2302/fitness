# Data Model: Project Foundation

Phase 0 uses a small part of the [proposed schema](../../docs/DATABASE_SCHEMA.md), so that the spikes test real definitions.

| Table | Database | Used by |
|---|---|---|
| `activity_sessions` | SQLite | S4, S5, S6 |
| `workout_schedules`, `gym_routines` | SQLite | Referenced by `activity_sessions`; schedules also used by S7 |
| `running_sessions`, `route_points` | SQLite | S4, S6 |
| `imported_health_records`, `health_sync_state` | SQLite | S5 |
| `scheduled_notifications` | SQLite | S7 |
| `profiles`, `friendships`, `close_friends`, `blocked_users`, `posts`, `post_media`, `can_view_post` | PostgreSQL | S8 |

Validation and state rules are those of the shared schema and the state machine in [ARCHITECTURE.md](../../docs/ARCHITECTURE.md#state-machines).

Because no version has been released, Phase 0 migrations may be rewritten before Phase 1. After that, a merged migration is never edited.
