# Phase 0 Contracts

Conventions, error codes and full types are in [IPC_CONTRACTS.md](../../../docs/IPC_CONTRACTS.md). This phase implements only the following.

## UI to Rust

| Command | Request | Response | Errors | Story |
|---|---|---|---|---|
| `app_status` | none | `{ appVersion, schemaVersion, session }` | `STORAGE` | US1 |
| `activity_create` | type, start, end, active ms, optional distance | `Activity` | `VALIDATION`, `STORAGE` | US2 |
| `activity_list` | date range, cursor | `Page<Activity>` | `VALIDATION` | US2 |
| `health_status`, `health_request_permissions`, `health_sync` | data types | `HealthStatus`, `SyncResult` | `CAPABILITY_UNAVAILABLE`, `PERMISSION_DENIED` | US3 |
| `run_start`, `run_pause`, `run_resume`, `run_finish`, `run_recover` | session ID, recovery choice | `ActiveRun` | `CONFLICT`, `PERMISSION_DENIED` | US4 |

Channel: `run_progress`.

Development builds also have `spike_reminders_replace` for US5. It is removed when Phase 0 ends.

## Rust to Kotlin

`healthAvailability`, `healthRequestPermissions`, `healthReadChanges`, `healthReadRange`, `recordingStart`, `recordingPause`, `recordingResume`, `recordingStop`, `alarmsReplace`, `secretStore`, `secretLoad`, `secretDelete`.

## Kotlin to Rust

`recorder_append`, `recorder_command`, `recorder_restore`.

## REST (US6)

| Endpoint | Success | Refusal |
|---|---|---|
| `GET /health` | 200 | |
| `POST /api/v1/media/uploads` | 201 with upload link | 401, 413, 422 |
| `POST /api/v1/media/{id}/complete` | 200 | 401, 404, 422 |
| `GET /api/v1/posts/{id}/media/{mediaId}` | 200 with 60-second link | 401, 404 |
