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

Also `run_current`, which returns the active run or `null`, and `run_watch`, which opens the `run_progress` channel.

## Rust to Kotlin

`healthState`, `healthRequestPermissions`, `healthNewToken`, `healthRange`, `healthChanges`, `locationPermission`, `notificationPermission`, `recordingStart`, `recordingRefresh`, `alarmsReplace`, `secretStore`, `secretLoad`, `secretDelete`.

## Kotlin to Rust

`recorderAppend`, `recorderCommand`, `recorderCurrent`, `remindersRebuild`.

## REST (US6)

| Endpoint | Success | Refusal |
|---|---|---|
| `GET /health` | 200 | |
| `POST /api/v1/media/uploads` | 201 with upload link | 401, 409, 413, 422 |
| `POST /api/v1/media/{id}/complete` | 200 | 401, 404, 422 |
| `GET /api/v1/posts/{id}/media/{mediaId}` | 200 with 60-second link | 401, 404 |
