# API Design

Status: the routes for Phase 1 follow its [shared design](../specs/phase-1-design.md), which takes precedence; its rules R1 to R31 are named here where they matter. Routes of Phases 5 and 6 are built but not yet on the production server. Request and response types are in `crates/contracts/src/`. OpenAPI is not generated.

## Conventions

- Base path `/api/v1`, JSON, HTTPS. Every route needs a bearer token from the sign-in service. Only `GET /health`, outside the base path, does not.
- Every route also needs a profile that is not being deleted, otherwise 401. The exceptions are `GET /me`, `POST /me` and `POST /me/deletion` (R9).
- Errors are `application/problem+json` (RFC 9457) with `title`, `status`, `code` and `fields`. The codes are those in [IPC_CONTRACTS.md](IPC_CONTRACTS.md#error-codes).
- The phone chooses the IDs of posts, comments and media. Repeating a request returns the first result. An ID that belongs to someone else gives 409 without fields, after all other checks (R30).
- Unknown fields in a request are refused. Success without a body is 204. `POST /posts`, `POST /posts/{id}/comments` and `POST /media/uploads` answer 201, also when repeated.
- Lists are `{ items, nextCursor }` with an opaque cursor, 20 items by default and 50 at most with `limit`.

| Status | Meaning |
|---|---|
| 400 | Malformed request or cursor |
| 401 | No valid token, no profile, or being deleted |
| 403 | The person may see it but not change it (code `NOT_FOUND`), or must sign in again first (code `UNAUTHENTICATED`) |
| 404 | Missing, or not permitted. Both look the same |
| 409 | Conflict. A field says which one, for example `username`/`taken`, `account`/`deleting`, `wordsRevision`/`outdated` or `privacyRevision`/`outdated` |
| 413, 422 | Too large; a rule is broken, with field and reason |
| 429 | Too many requests, with `Retry-After` |
| 503 | A needed service, such as photo storage, is not configured (code `CAPABILITY_UNAVAILABLE`). Or too many pictures are waiting to be processed, 30 in all or 4 of one person with the ones in work (code `RATE_LIMITED`, with `Retry-After`), which is temporary (C6) |

502, 503 and 504 without problem details come from the proxy, and the phone treats them as offline (R29).

## Endpoints of Phase 1

"Visible person" means: the profile exists, is not being deleted, and neither person has blocked the other. Everyone else is 404. The feature that owns each route is given at the end of its group.

| Endpoint | Request to response | Authorization and rule |
|---|---|---|
| **Profile (002, 003)** | | |
| `POST /me` | `CreateProfileBody` to `MyProfile` | Self. 409 `username`/`taken`, 409 `account`/`deleting`, 422 `termsVersion`/`unknown` |
| `GET /me` | `MyProfile` | Self. 404 without a profile, 409 `account`/`deleting` |
| `PATCH /me` | `UpdateProfileRequest` to `MyProfile` | Self. Words and a wider audience need their current revision, otherwise 409 (C18) |
| `PUT`, `DELETE /me/avatar` | `MediaIdBody` to `MyProfile` | Self. Own, ready, unattached media. 503 when too many pictures are waiting (C6) |
| `GET /users?query=` | `Person` list, 20 at most | Beginning of a username. Leaves out oneself, people who are not visible and people who turned off search |
| `GET /users/{id}` | `UserProfile` | Visible person. Bio and activities only for friends and oneself |
| `GET /users/{id}/avatar` | `MediaLink` | Visible person |
| **Friends (003)** | | |
| `GET /people?filter=&cursor=` | `Page<Person>` | One's own friends, close friends, requests and blocked people |
| `POST`, `DELETE /friend-requests/{userId}` | `Relationship` | Visible person; the sender takes a request back |
| `POST /friend-requests/{userId}/accept`, `/decline` | `Relationship` | Recipient (R19) |
| `DELETE /friends/{userId}` | `Relationship` | Either friend |
| `PUT`, `DELETE /close-friends/{userId}` | `Relationship` | Current friend |
| `PUT`, `DELETE /blocks/{userId}` | `Relationship` | The person who blocks. `DELETE` always answers `NONE` (R18) |
| `POST /invites` | `Invite` | 409 `code`/`limit` with 10 open codes |
| `DELETE /invites` | 204 | Cancels all of one's open codes that nobody has used (R20) |
| `POST /invites/accept` | `InviteCodeRequest` to `UserProfile` | Every unusable code gives 404. The person who used a code may repeat it while they are friends (C11) |
| **Media (004)** | | |
| `POST /media/uploads` | `CreateUploadRequest` to `UploadLink` | Self. An upload link for one object, valid for 5 minutes |
| `POST /media/{id}/complete` | `MediaInfo` | Owner. The server checks and encodes the picture again. Only JPEG, at most 6 megapixels (C9). 503 when too many are waiting, or 4 of the same person (C6) |
| `DELETE /media/{id}` | 204 | Owner, while unattached |
| `GET /posts/{id}/media/{mediaId}` | `MediaLink` | `can_view_post`. The link works for 60 seconds |
| **Posts (004)** | | |
| `POST /posts` | `CreatePostBody` to `Post` | One own, ready, unattached picture, otherwise 422 `mediaIds`/`notReady`. The ID of a deleted or removed post gives 404 (R22) |
| `GET /posts/{id}` | `Post` | `can_view_post` |
| `PATCH`, `DELETE /posts/{id}` | `UpdatePostBody` to `Post`; 204 | Author. 403 for others who may see it. `PATCH`: words and a wider audience need their current revision, otherwise 409 (C18) |
| **Feed and responses (005)** | | |
| `GET /feed?cursor=` | `Page<Post>` | `can_view_post`, hidden posts left out |
| `GET /users/{id}/posts?cursor=` | `Page<Post>` | Visible person, then `can_view_post` for each. Hidden posts are included (R26) |
| `PUT`, `DELETE /posts/{id}/hidden` | 204 | `can_view_post`. One's own post gives 409 |
| `PUT`, `DELETE /posts/{id}/reaction` | `ReactionBody` to `Post` | `can_view_post`. One per person |
| `GET`, `POST /posts/{id}/comments` | `Page<Comment>`; `CreateCommentBody` to `Comment` | `can_view_post`. Oldest first |
| `DELETE /comments/{id}` | 204 | The writer always; the post's author on a post they can see; 403 for others who can see it (R24) |
| `POST /reports` | `ReportRequest`, 204 | A person: always 204. A post or comment: visible. Oneself or one's own content: 409 (R25) |
| **Account (006)** | | |
| `DELETE /me/content` | 204 | Self, with a Google sign-in in the last 5 minutes |
| `POST /me/deletion` | 204 | The same. Also without a profile. Someone already being deleted gets 204 (R9) |

There is no endpoint for personal fitness records, apart from the one number in a challenge, see [Phase 6](#endpoints-of-phase-6). An invite is a code to type, because links need a web domain.

`visibility`, `wordsRevision` and `privacyRevision` in a `Post` are given only to its author. Leaving `visibility` out of `POST /posts` publishes to `ONLY_ME`.

## Revisions

`MyProfile` and one's own `Post` carry a `wordsRevision` and a `privacyRevision` (C18).

| Part of `PATCH /me` or `PATCH /posts/{id}` | Accepted |
|---|---|
| Caption, display name, bio, activities | With the current `wordsRevision` |
| Audience, default audience or search, equal or narrower than now | Always. `privacyRevision` may be missing or old |
| The same, wider than now | With the current `privacyRevision` |

`ONLY_ME` is the narrowest, then `CLOSE_FRIENDS`, then `FRIENDS`. Search off is narrower than on. One statement checks the request and saves all of it, or refuses it. It raises the number of each part in the request, also when no value changes, so every older request to widen something is refused from then on. The 409 names each part that is outdated, also when its revision is missing.

A refused request still saves, in the same transaction, each audience or search value in it that is narrower than the stored one or equal to it, and raises `privacyRevision` once. The answer stays 409 and has the same fields as before. A `GET` then gives the current state. Requests from apps installed before this rule work without a change.

An app from before this rule cannot change posts or profiles any more, and a newer app cannot read a profile from an older server. The server must be updated first.

## Rate limits

Held in memory, per person: search 30 a minute; friend requests 20 an hour; accepting codes 10 an hour; creating codes 20 a day; uploads 60 an hour; posts 30 an hour; comments 30 a minute; reports 20 a day; other writes 120 a minute; reads 600 a minute. Requests without a valid token: 60 a minute for each address.

## Commands on the server

| Command | Effect |
|---|---|
| `fitness-api migrate` | Changes the schema, with a separate role |
| `fitness-api reports` | Lists open reports, without naming who reported |
| `fitness-api reports <id> --link` | Prints a link to the reported picture that works for 60 seconds |
| `fitness-api resolve <id> dismiss` or `remove` | Closes a report, or removes the content and closes all open reports about it |
| `fitness-api find-account` | Reads one email address from standard input and prints the user ID and username |
| `fitness-api erase-account <user-id>` | The same as deleting the account in the app, for a request by email |
| `fitness-api reapply-deletions` | Applies the file named by `DELETION_LOG` after a backup is restored. Ends with an error if a line could not be read |

## Endpoints of Phase 5

Details are in the [design](../specs/phase-5-design.md#api).

| Endpoint | Answer | Authorization |
|---|---|---|
| `GET /me/export?part=&cursor=` | `Page<ExportEntry>`: own comments, reactions, hidden posts, reports, account and, since Phase 6, groups | Self |
| `GET /pages/delete-account`, `GET /pages/privacy` | HTML. 404 without `CONTACT_EMAIL`; the privacy page also while it is a draft | Everyone |

## Endpoints of Phase 6

A group that the person is not in is 404 on every route. The complete rules are in the [design](../specs/phase-6-design.md#api).

| Endpoint | Who |
|---|---|
| `GET`, `POST /groups` | Self |
| `GET /groups/{id}`, `GET /groups/{id}/posts` | Members |
| `PATCH`, `DELETE /groups/{id}`; `PUT`, `DELETE /groups/{id}/members/{userId}`; `POST /groups/{id}/owner/{userId}` | Group owner |
| `POST /groups/{id}/accept`, `/decline` | The person invited |
| `DELETE /groups/{id}/membership` | Members, not the owner |
| `POST /groups/{id}/challenges`, `POST /groups/{id}/events` | Members |
| `DELETE /challenges/{id}`, `PUT`, `DELETE /events/{id}` | Who made it. The group owner can delete it too |
| `PUT`, `DELETE /challenges/{id}/number`, `PUT`, `DELETE /events/{id}/answer` | Members who can see it, for themselves |
| `GET /notifications`, `GET /notifications/unread`, `PUT /notifications/seen` | Recipient |
| `GET /ai`, `POST /ai/plan`, `POST /ai/review` | Self. Passed on to the AI service, not stored |
| `GET`, `PUT /admin/ai`, `POST /admin/ai/models`, `POST /admin/ai/test` | Administrators, from the website. Everyone else gets 404 |
| `GET /pages/admin`, `/pages/admin/app.js`, `/pages/admin/app.css` | Everyone. The [administration website](../specs/023-admin-website/spec.md), which holds no values |

`POST /posts` accepts `SELECTED_GROUP` with a `groupId`. In answers, `visibility` is `null` for such a post, and `group` names the group.

`challenge_numbers` is the only place where a fitness value reaches the server: one whole number that the person has seen and confirmed.

Not built: device tokens and preferences for push messages, and an activity summary in `POST /posts`.

## Tests

`services/api/tests/matrix.rs` lists every method and path once and fails when a route has no entry. Each entry has a result for the nine viewers in [SECURITY_MODEL.md](SECURITY_MODEL.md#test-matrix), for a person without a profile and for a person being deleted (R31).

How to run the commands on the server is in [PRODUCTION_SERVER.md](PRODUCTION_SERVER.md).

## Example

```http
POST /api/v1/posts
Authorization: Bearer <access token>

{ "id": "0b9e...", "mediaIds": ["5f2c..."], "caption": "Morning session", "visibility": "CLOSE_FRIENDS" }
```

Sending the same request again returns the same post.
