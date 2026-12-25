# API Design

Status: proposed strategy. Each feature specification adds its full request and response schemas under `specs/<feature>/contracts/`. OpenAPI is generated from the Rust types.

## Conventions

- Base path `/api/v1`, JSON, HTTPS. Every endpoint except `GET /health` needs a bearer token.
- Errors follow RFC 9457 problem details, with the same codes as [IPC_CONTRACTS.md](IPC_CONTRACTS.md#error-codes).
- Creating requests carry an `Idempotency-Key`. A repeated key returns the first result; the same key with a different body gives 409. Media uploads use the media ID chosen by the phone for this purpose instead.
- Pages use an opaque cursor, 20 items by default and 50 at most.
- 400 invalid, 401 not signed in, 404 missing or not permitted, 409 conflict, 413 too large, 422 rule broken, 429 too many requests. 403 is used only when the person already knows the resource exists.

## Endpoints

| Area | Endpoint | Authorization |
|---|---|---|
| Profile | `GET`, `PATCH /me` | Self |
| | `GET /users?query=` | Signed in; blocked and unsearchable people omitted |
| | `GET /users/{id}` | Basic card; more detail for friends |
| Friends | `POST /friend-requests` | Neither blocked, no existing relationship |
| | `POST /friend-requests/{id}/accept` or `/decline` | Recipient |
| | `DELETE /friend-requests/{id}` | Requester |
| | `GET /friends`, `DELETE /friends/{userId}` | Self; either friend |
| | `PUT`, `DELETE /close-friends/{userId}` | List owner, current friend |
| | `GET /blocks`, `PUT`, `DELETE /blocks/{userId}` | Blocker |
| | `POST /invites`, `POST /invites/{code}/accept` | Creator; any signed-in person not blocked |
| Posts | `POST /posts` | Owner of the attached media |
| | `GET /feed` | `can_view_post`, hidden posts omitted |
| | `GET /posts/{id}` | `can_view_post` |
| | `PATCH`, `DELETE /posts/{id}` | Author |
| | `PUT`, `DELETE /posts/{id}/hidden` | Viewer |
| Media | `POST /media/uploads` | Self; returns an upload link for one object |
| | `POST /media/{id}/complete` | Owner; server checks and re-encodes |
| | `GET /posts/{id}/media/{mediaId}` | `can_view_post`; returns a 60-second link |
| | `DELETE /media/{id}` | Owner, while unattached |
| Interactions | `PUT`, `DELETE /posts/{id}/reaction` | `can_view_post` |
| | `GET`, `POST /posts/{id}/comments` | `can_view_post` |
| | `DELETE /comments/{id}` | Comment author or post author |
| | `POST /reports` | Signed in |
| Notifications | `POST`, `DELETE /device-tokens` | Self |
| | `GET`, `PUT /notification-preferences` | Self |
| | `GET /notifications` | Recipient |
| Account | `GET /me/export` | Self |
| | `POST /me/deletion` | Self, recently signed in |
| | `DELETE /me/content` | Self |

There is no endpoint for personal fitness records. Invitation links need a web domain (D3); until then, an invite is a code to type. Their table is designed in the F03 specification.

## Example

```http
POST /api/v1/posts
Idempotency-Key: 7d1b2f0e-3c56-4f0a-9a57-0d6f7a5b1c11

{ "id": "0b9e...", "mediaIds": ["5f2c..."], "caption": "Morning session",
  "visibility": "CLOSE_FRIENDS",
  "activitySummary": { "activityType": "GYM", "activeSeconds": 3120 } }
```

Omitting `visibility` publishes to ONLY_ME. Omitting `activitySummary` attaches nothing.
