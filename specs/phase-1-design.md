# Phase 1: shared design

The owner asked for Phase 1 on 2026-12-25 with "implement phase 1", after a proposal to use Supabase Auth and to review each specification first. That instruction is taken as approval to build all of Phase 1 without a separate review step. The specifications are still written first, and the owner can change any of them later.

It covers F01 (002-authentication), F02 and F03 (003-friend-system), F04 (004-private-photo-sharing), F05 (005-private-social-feed) and the first part of F15 (006-privacy-settings). Shared types are in `crates/contracts/src/{social,rest}.rs`. Text and age rules are in `crates/domain/src/social.rs`, and every layer calls them instead of repeating them.

## Decisions

| # | Decision | Reason |
|---|---|---|
| P1 | Sign-in speaks the Supabase Auth protocol. Its address and public key are build settings, so hosted Supabase and a self-run copy of the same service both work | The owner has not created an account yet |
| P2 | Codes by email, no links | No web domain or deep link needed |
| P3 | Phone chooses IDs of posts, comments and media. Repeating a request returns the first result | Replaces the `idempotency_keys` table |
| P4 | Friend requests are addressed by the other person's user ID | One relationship per pair, so no extra ID is needed |
| P5 | A declined request still looks sent to its sender. The person who declined may send their own request | Declining is private |
| P6 | An invite code is single-use, lasts 7 days, and makes both people friends at once. Only its hash is stored | Creating and typing a code are both consent |
| P7 | `visibility` is returned only to the author | Otherwise a friend learns that they are on a close-friends list |
| P8 | Android decodes a chosen picture, fixes rotation, limits it to 2048 px and writes a new JPEG | Reads HEIC, and removes metadata before upload. The server does this again |
| P9 | Pictures reach the interface through the app-only address `http://media.localhost/`. Each view asks the API again; a saved copy is used only after permission is confirmed, or while offline | Removing a friend takes effect at the next view |
| P10 | Uploads retry while the app process is alive and when the app opens. No WorkManager yet | Smaller; recorded as a known limit |
| P11 | Rate limits in memory | One API instance |
| P12 | Local fitness data from before sign-in moves to the first account that signs in on the phone | The owner may already have test runs |
| P13 | Export is not in Phase 1 | The roadmap completes it in Phase 5 |
| P14 | Reports are handled with commands on the server: `fitness-api reports`, `fitness-api resolve <report> dismiss` or `remove` | An admin screen is not justified yet |
| P15 | Terms text in the app is marked as a draft, version `2026-12-draft` | Legal text needs a lawyer |

## API

Base `/api/v1`. Every route needs a token. Routes other than `POST /me` also need a profile without a deletion request, otherwise 401 (`Member` extractor). A person who was not found, blocked the viewer, or is being deleted gives 404. Success without a body is 204. Lists return `Page<T>`, 20 items by default, 50 at most, with an opaque cursor; a bad cursor is 400.

| Route | Request to response | Rule |
|---|---|---|
| `POST /me` | `CreateProfileBody` to `MyProfile` | 409 with field `username`/`taken`; repeating the same request returns the profile |
| `GET /me`, `PATCH /me` | `UpdateProfileRequest` to `MyProfile` | Self. `GET` is 404 when there is no profile yet |
| `PUT /me/avatar`, `DELETE /me/avatar` | `MediaIdBody` to `MyProfile` | Own, READY, unattached media. Makes a square 512 px picture, deletes the old one |
| `GET /users?query=` | `Vec<Person>`, 20 at most | Beginning of a username. Leaves out self, blocked pairs and unsearchable people |
| `GET /users/{id}` | `UserProfile` | Details only for friends and self |
| `GET /users/{id}/avatar` | `MediaLink` | Same as the profile |
| `GET /users/{id}/posts` | `Page<Post>` | `can_view_post` for each |
| `GET /people?filter=&cursor=` | `Page<Person>` | Own lists. `CLOSE_FRIENDS` shows only one's own list |
| `POST /friend-requests/{userId}` | `Relationship` | Repeating is harmless. If the other person has asked already, both become friends |
| `POST /friend-requests/{userId}/accept`, `/decline` | `Relationship` | Recipient of a pending request, otherwise 404 |
| `DELETE /friend-requests/{userId}` | `Relationship` | Sender |
| `DELETE /friends/{userId}` | `Relationship` | Either friend. Removes both close-friend rows |
| `PUT`, `DELETE /close-friends/{userId}` | `Relationship` | Current friend, otherwise 404 |
| `PUT`, `DELETE /blocks/{userId}` | `Relationship` | Removes friendship, requests and close rows in one transaction |
| `POST /invites` | `Invite` | At most 10 open codes, otherwise 409 |
| `POST /invites/accept` | `InviteCodeRequest` to `UserProfile` | Wrong, used, expired, own or blocked: all 404 |
| `POST /media/uploads`, `POST /media/{id}/complete` | exist since Phase 0 | |
| `DELETE /media/{id}` | 204 | Owner, unattached |
| `POST /posts` | `CreatePostBody` to `Post` | One picture. Own, READY, unattached. Default `ONLY_ME`. Same ID and author returns the first post |
| `GET /feed?cursor=` | `Page<Post>` | Own and permitted posts, hidden ones left out, newest first by (`published_at`, `id`) |
| `GET`, `PATCH`, `DELETE /posts/{id}` | `UpdatePostBody` to `Post` | View: `can_view_post`. Change: author. Someone who may view but not change gets 403 |
| `PUT`, `DELETE /posts/{id}/hidden` | 204 | `can_view_post`. Own posts cannot be hidden: 409 |
| `GET /posts/{id}/media/{mediaId}` | exists | |
| `PUT`, `DELETE /posts/{id}/reaction` | `ReactionBody` to `Post` | `can_view_post`. One per person |
| `GET`, `POST /posts/{id}/comments` | `CreateCommentBody` to `Comment` | `can_view_post`. Oldest first |
| `DELETE /comments/{id}` | 204 | Comment author or post author, who can view the post |
| `POST /reports` | `ReportRequest`, 204 | The target must be visible to the reporter. Repeating is harmless. Not oneself |
| `DELETE /me/content` | 204 | Recent sign-in. Posts, comments, reactions |
| `POST /me/deletion` | 204 | Recent sign-in |

Counts, comments and reactions leave out people in a block with the viewer, people being deleted, and removed comments. A person being deleted disappears everywhere at once: their posts, searches, lists and comments. `can_view_post` is changed in migration 0002 to include this.

**Recent sign-in**: the token's `amr` list has an entry no older than 5 minutes. `iat` does not prove this, because a refresh renews it. Otherwise 403 `UNAUTHENTICATED`.

**Rate limits** (429, `RATE_LIMITED`, with `Retry-After`), per person: search 30 a minute; friend requests 20 an hour; accepting invite codes 10 an hour; creating invites 20 a day; uploads 60 an hour; posts 30 an hour; comments 30 a minute; reports 20 a day; other writes 120 a minute; reads 600 a minute. Per address, for requests without a valid token: 60 a minute. The address comes from `CF-Connecting-IP` only when `TRUST_CF_CONNECTING_IP=true`.

**Jobs**, every 30 seconds in the API process with `FOR UPDATE SKIP LOCKED`, exponential delay, kept after 10 failures: delete stored files; remove unattached media older than 24 hours; erase deleted posts and removed files; clear declined requests after 30 days and expired invites; erase accounts (files first, then the sign-in user, then the profile). Account erasure calls `DELETE {AUTH_ADMIN_URL}/admin/users/{id}` with `AUTH_ADMIN_TOKEN`; 404 counts as done. Without these settings the job waits and logs one warning. Without storage, file jobs wait.

## Sign-in protocol (checked against the real service, v2.189.0)

Base `AUTH_URL`, header `apikey`, JSON.

| Action | Call |
|---|---|
| Sign up | `POST /signup {email,password}`: 200 also for an existing address, so it reveals nothing. No session until verified |
| Verify | `POST /verify {type:"signup" or "recovery", email, token}`: session |
| New code | `POST /resend {type:"signup",email}`; `POST /recover {email}` |
| Sign in | `POST /token?grant_type=password` |
| Refresh | `POST /token?grant_type=refresh_token {refresh_token}`. The refresh token changes each time |
| New password | `PUT /user {password}` with the recovery session |
| Sign out | `POST /logout?scope=local` with the access token |

Errors have `error_code`. `invalid_credentials`: field `password`/`wrong`. `email_not_confirmed`: field `email`/`notConfirmed`, and the interface opens the code screen. `otp_expired`: field `code`/`wrong`. `weak_password`: `password`/`weak`. `same_password`: `password`/`same`. `over_*_rate_limit` and 429: `RATE_LIMITED`. On refresh, any 4xx other than 429 ends the session. Network failures and 5xx never do.

A session has `access_token`, `refresh_token`, `expires_in`, `user.id`.

## Phone core

- `accounts.rs`: at most one open account (`Storage`, `RunService`). The file `active-account` in the app folder holds its ID, so Android services find it without a window. Phase 0 data (`account-0000….db`) is renamed for the first account that has no file yet.
- `session.rs`: refresh token through a `SecretVault` trait (Android Keystore), access token only in memory, one refresh at a time, refreshed 60 seconds early and once after a 401. Offline with a stored session counts as signed in.
- Sign-out: refused with 409 while a run is unfinished. Revokes the session if there is a connection, and always deletes tokens, pending posts, drafts, cached pictures and social cache. Fitness data stays.
- `api.rs`: the only HTTP client for the API. `reqwest` with `rustls-no-provider`, the `ring` provider and bundled roots through `tls_certs_only`, because the default verifier needs Android setup. No redirects. 10 s to connect, 30 s in all. Never logs addresses with queries, bodies or tokens. Addresses must be HTTPS except `localhost` in debug builds.
- `social.rs`: people, posts, comments, reports. `uploads.rs`: pending posts. `pictures.rs`: saved copies (100 MB limit, oldest removed first). `settings.rs`: language and theme in a file, available before sign-in.
- Offline: the first feed page and own profile come from `social_cache`, marked with their time.
- Build settings: `FITNESS_API_URL`, `FITNESS_AUTH_URL`, `FITNESS_AUTH_KEY` (public). Without them sign-in answers `CAPABILITY_UNAVAILABLE`.

## Pictures in the interface

`http://media.localhost/draft/{draftId}`, `/post/{postId}/{mediaId}`, `/avatar/{userId}/{avatarVersion}`. Anything else, or anything not permitted, gives 404. Replies have `Cache-Control: no-store` and `Content-Type: image/jpeg`. The security policy adds only this address to `img-src`.

## Screens

Signed out: welcome, sign up, sign in, code, forgotten password, new profile. Signed in, four tabs: Feed, Friends, Activity (the Phase 0 test screens), Profile. Others: compose, post with comments, a person, settings, blocked people, close friends. The compose screen always shows the audience in words, starts from the person's default audience (`ONLY_ME` unless they changed it), and publishing is never offered after a workout. Android's back gesture returns to the previous screen.

Privacy settings state plainly that removing access cannot recall screenshots, saved copies or a link issued in the previous 60 seconds.

## Files and owners

| Part | Files |
|---|---|
| API people | `services/api/src/{people,account,jobs,limits}.rs`, `auth.rs`, `config.rs`, `main.rs`, `tests/people.rs`, `tests/account.rs` |
| API posts | `services/api/src/{posts,interactions,reports,media}.rs`, `tests/posts.rs`, `tests/media.rs` |
| Phone core | `crates/mobile-core/**` |
| Android and commands | `plugins/android-platform/**`, `apps/mobile/src-tauri/**` |
| Interface | `apps/mobile/src/**`, `apps/mobile/public/**` |
| Fixed before work starts | `crates/contracts/**`, `crates/domain/**`, migrations, `services/api/src/{lib,error,shared}.rs`, `services/api/tests/common/` |
