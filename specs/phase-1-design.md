# Phase 1: shared design

The owner asked for Phase 1 on 2026-12-25 with "implement phase 1", after a proposal to use Supabase Auth and to review each specification first. That instruction is taken as approval to build all of Phase 1 without a separate review step. The specifications are still written first, and the owner can change any of them later.

It covers F01 (002-authentication), F02 and F03 (003-friend-system), F04 (004-private-photo-sharing), F05 (005-private-social-feed) and the first part of F15 (006-privacy-settings). Shared types are in `crates/contracts/src/{social,rest}.rs`. Text and age rules are in `crates/domain/src/social.rs`, and every layer calls them instead of repeating them.

## Decisions

| # | Decision | Reason |
|---|---|---|
| P1 | People sign in with Google only. The owner decided this on 2026-12-25 so that no email service is needed. Email and password may come later | No passwords to protect, no codes, no email |
| P2 | The phone gets an identity token from Android's Credential Manager and exchanges it at a self-run copy of Supabase Auth. Its address is a build setting | The API keeps checking one kind of token, whatever sign-in methods are added later |
| P3 | Phone chooses IDs of posts, comments and media. Repeating a request returns the first result | Replaces the `idempotency_keys` table |
| P4 | Friend requests are addressed by the other person's user ID | One relationship per pair, so no extra ID is needed |
| P5 | A declined request still looks sent to its sender. The person who declined may send their own request | Declining is private |
| P6 | An invite code works for one person, lasts 7 days, and makes both people friends at once. Only its hash is stored | Creating and typing a code are both consent |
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
| `GET /me`, `PATCH /me` | `UpdateProfileRequest` to `MyProfile` | Self. `GET` is 404 when there is no profile yet. `PATCH` needs the current revision for words and for a wider audience (C18) |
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
| `POST /invites/accept` | `InviteCodeRequest` to `UserProfile` | Wrong, used by someone else, expired, own or blocked: all 404 |
| `POST /media/uploads`, `POST /media/{id}/complete` | exist since Phase 0 | |
| `DELETE /media/{id}` | 204 | Owner, unattached |
| `POST /posts` | `CreatePostBody` to `Post` | One picture. Own, READY, unattached. Default `ONLY_ME`. Same ID and author returns the first post |
| `GET /feed?cursor=` | `Page<Post>` | Own and permitted posts, hidden ones left out, newest first by (`published_at`, `id`) |
| `GET`, `PATCH`, `DELETE /posts/{id}` | `UpdatePostBody` to `Post` | View: `can_view_post`. Change: author, with the current revision for words and for a wider audience (C18). Someone who may view but not change gets 403 |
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

**Jobs**, every 30 seconds in the API process with `FOR UPDATE SKIP LOCKED`, exponential delay: delete stored files; remove unattached media older than 24 hours; erase deleted posts and removed files; clear declined requests after 30 days and expired invites; erase accounts (files first, then the sign-in user, then the profile). Account erasure calls `DELETE {AUTH_ADMIN_URL}/admin/users/{id}` with `AUTH_ADMIN_TOKEN`; 404 counts as done. Without these settings the job waits and logs one warning. Without storage, file jobs wait.

## Sign-in protocol (checked against the real service, v2.189.0)

1. Rust makes a random nonce (32 bytes, hex) and asks Android for a Google identity token with the SHA-256 of the nonce, in hex.
2. Rust sends it to the sign-in service with the plain nonce. The service checks Google's signature, the client ID and the nonce.

| Action | Call to `AUTH_URL`, JSON |
|---|---|
| Sign in | `POST /token?grant_type=id_token {provider:"google", id_token, nonce}`: session |
| Refresh | `POST /token?grant_type=refresh_token {refresh_token}`. The refresh token changes each time |
| Sign out | `POST /logout?scope=local` with the access token |

A session has `access_token`, `refresh_token`, `expires_in`, `user.id`. The token's `amr` has method `oauth` with the time of the Google sign-in, which a refresh keeps. Network failures and 5xx never end a session. 429 gives `RATE_LIMITED`. A refused identity token gives `UNAUTHENTICATED`.

In debug builds with `FITNESS_DEV_ISSUER` set, the identity token is read from the file `dev-id-token` (two lines: token, nonce) in the app folder instead of Google, and is sent with `provider` and `issuer` set to that issuer and `client_id` `dev-client`. This code is compiled only with `debug_assertions`. `services/dev/id-token.py <name> <nonce>` makes such a token for the local service.

Production allows Google only: email sign-up is off and no other issuer is accepted.

## Phone core

- `accounts.rs`: at most one open account (`Storage`, `RunService`). The file `active-account` in the app folder holds its ID, so Android services find it without a window. Phase 0 data (`account-0000….db`) is renamed for the first account that has no file yet.
- `session.rs`: refresh token through a `SecretVault` trait (Android Keystore), access token only in memory, one refresh at a time, refreshed 60 seconds early and once after a 401. Offline with a stored session counts as signed in.
- Sign-out: refused with 409 while a run is unfinished. Revokes the session if there is a connection, and always deletes tokens, pending posts, drafts, cached pictures and social cache. Fitness data stays.
- `api.rs`: the only HTTP client for the API. `reqwest` with `rustls-no-provider`, the `aws-lc-rs` provider and bundled roots through `tls_certs_only`, because the default verifier needs Android setup. No redirects. 10 s to connect, 30 s in all. Never logs addresses with queries, bodies or tokens. Addresses must be HTTPS except `localhost` in debug builds.
- `social.rs`: people, posts, comments, reports. `uploads.rs`: pending posts. `pictures.rs`: saved copies (100 MB limit, oldest removed first). `settings.rs`: language and theme in a file, available before sign-in.
- Offline: the first feed page and own profile come from `social_cache`, marked with their time. Copies of others end after 7 days (C16).
- Build settings: `FITNESS_API_URL`, `FITNESS_AUTH_URL`, `FITNESS_GOOGLE_CLIENT_ID` (the web client ID, which is public). Without them sign-in answers `CAPABILITY_UNAVAILABLE`.

## Pictures in the interface

`http://media.localhost/draft/{draftId}`, `/post/{postId}/{mediaId}`, `/avatar/{userId}/{avatarVersion}`. Anything else, or anything not permitted, gives 404. Replies have `Cache-Control: no-store` and `Content-Type: image/jpeg`. The security policy adds only this address to `img-src`.

## Screens

Signed out: welcome with one "Continue with Google" button, and new profile. Signed in, four tabs: Feed, Friends, Activity (the Phase 0 test screens), Profile. Others: compose, post with comments, a person, settings, blocked people, close friends. The compose screen always shows the audience in words, starts from the person's default audience (`ONLY_ME` unless they changed it and the current value is known, C18), and publishing is never offered after a workout. Android's back gesture returns to the previous screen.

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

## Changes made while building

- C1. `DELETE /posts/{id}/hidden` on one's own post gives 409, like `PUT`.
- C2. TLS uses the `aws-lc-rs` provider, because `ring` is deprecated in the pinned rustls.
- C3. The channel `app_watch` sends `AppEvent` to the interface. `DELETION_REFUSED` explains a deletion that was refused after a restart (R12).
- C4. The sign-in user is erased one hour after an accepted account deletion, not at once, so that a phone that missed the answer still learns that the account is being deleted (`GET /me`: 409). Content disappears for others at once, as before.
- C5. The API talks to storage through `S3_ENDPOINT` and signs links for the phone with `S3_PUBLIC_ENDPOINT` when it is set.
- C6. At most three pictures are processed at the same time. A turn begins before the download and ends when the result is stored. Up to 30 more requests wait for a turn, and at most 4 pictures of one person wait or are processed. Any further request gets 503 with `Retry-After: 5` and the code `RATE_LIMITED`, which the phone treats as temporary. Processing holds no database connection while it downloads or decodes.
- C7. A post ID that belongs to another person gives 409, whether or not that post still exists.
- C8. All jobs retry without end (R13 covers every kind).
- C9. An uploaded picture may have at most 6 megapixels and 10,000 pixels on a side. The phone sends at most 2048 by 2048, which is 4.2. A larger one is refused like a file that is not a picture (`file`/`notAnImage`). Only JPEG is accepted, because the phone sends nothing else.
  - Memory, measured on the arm64 image: five waves of 60 requests at once, each with a progressive JPEG of 8 to 10 MB and 6 megapixels, took at most 374 MB for the whole container. Square pictures of 2449 by 2449 needed the most. The server has 512 MB.
  - This depends on `MALLOC_MMAP_THRESHOLD_` in the Dockerfile. Without it, the memory allocator keeps large buffers for each thread, and the same load took up to 708 MB. Fewer turns did not help.
- C10. When the sender of a declined request blocks the person who declined it, the declined request stays and is marked as withdrawn. Otherwise the sender could block, unblock and ask again. Every other block deletes the friendship or request.
- C11. The person who used an invite code may enter it again until it expires, because the first answer can be lost. This only shows the profile again, and only while the two are friends.
- C12. The deletion log also holds removed comments, whether their writer, the post's author or the operator removed them.
- C13. When the answer to an account deletion is unknown, the phone answers `OFFLINE` with field `account`/`maybeDeleted`. For "delete content" the field is `content`/`maybeDeleted`: after a lost answer, a 5xx or an answer that cannot be read. Posts that wait stay held until the person decides. A 429, a refusal or a request that never left deletes nothing and releases them.
- C14. A picture that needs more than 25 seconds gives 503 at the app-only address. The download goes on, and asking again shows the picture.
- C15. If Android cannot start the recording service when a run is recovered or resumed, the run is paused and the error is returned.
- C16. Copies of other people's content (posts on the saved feed page, saved post and profile pictures) are deleted 7 days after the server last confirmed access. One's own are exempt.
  - Only a successful answer confirms: for a picture its link, for the page the first feed page. Looking at a copy offline, a server error or a change to one post does not.
  - Age is a counter in the local database that never goes back. Between two readings it grows by the longer of what the wall clock and the running time of the phone show. If the wall clock went back by more than 5 minutes, the time in between is unknown and all copies of others end.
  - Expired copies are deleted, not hidden: when the records are opened, about once an hour while the app process runs and the phone is awake, and before any copy is shown without the server. If the check fails, nothing is shown.
  - A picture whose confirmation or owner is not known counts as another person's. Pictures saved by an earlier version of the app are therefore deleted once.
  - A saved page that held only posts of others is deleted as a whole, so the feed answers `OFFLINE` and not an empty page.
- C17. A sent or cancelled post and its picture leave the phone together: the picture is deleted just before its row is committed. After a stop in between, the next start deletes a row without a picture, or a picture without a row (R27). A post that was stopped during its transfer and released again is sent, not dropped.
- C18. A change towards fewer people always wins, and a late change towards more people never takes effect unnoticed.
  - `ONLY_ME` is narrower than `CLOSE_FRIENDS`, which is narrower than `FRIENDS`. Being found in search is wider than not being found.
  - Posts and profiles have two numbers. `privacyRevision` belongs to the audience of a post, the default audience and the search switch. `wordsRevision` belongs to the caption, or to the name, bio and activities. Every accepted request raises the number of each part that it contains, also when no value changes.
  - The server accepts an audience or search value that is equal to or narrower than the stored one, whatever the revision. It accepts a wider one only with the current `privacyRevision`. Words need the current `wordsRevision` and have nothing to do with the privacy one.
  - One statement checks both parts and saves the whole request, or refuses it. A refusal is 409 with field `wordsRevision`/`outdated`, `privacyRevision`/`outdated` or both. In the same transaction it still counts each audience or search value that is narrower than the stored one or equal to it, and then raises `privacyRevision`, because the app can stop before it sends anything more, and an older wider choice must not replace the last one.
  - After a refusal the phone core reads the state. Everything as asked counts as success. Otherwise it reports the conflict. If the state is still wider than asked, for example from an older server, it first sends the narrower part on its own. It never sends words or a wider value again with a newer revision by itself.
  - When the answer to a choice that could widen something is lost, or is a 5xx, the phone core reads the state. As asked is a success. Otherwise it sends the stored values once more without a revision, which can never widen anything and raises the number, so the late request is refused. Only then is the state known.
  - The core notes such a choice in the local database before the request leaves, so this also works after a restart of the page or the app. Until it is settled, and while a choice is being sent, `profile_me` says `privacyKnown: false` and one's own post comes without `visibility`. Each look at the profile or post tries to settle it. An earlier choice that ends removes the note only if no later choice has begun.
  - On a page, an answer that crosses a newer change, or that is about words or a picture while the audience is not known, does not make the audience known. It is read again first.
  - A late change towards fewer people may still replace a newer one towards more people. That is safe, and the person sees the real value. A late change also raises `privacyRevision`, even if no value changes, so a wider choice made just before can be refused although nobody else changed anything. The person is then asked to choose again.
  - A new post starts with "Only me" unless the default audience is known. If a post has changed its audience, a chosen audience that differs from the current one has to be chosen again. The typed text stays.
  - Only the author receives the two numbers of a post, because they tell that something was changed. A new profile picture, a reaction and a comment raise neither. Clearing a profile after a report raises `wordsRevision`.

## Rules settled by the specification review

These win where an earlier line, a specification or another document differs.

**Sign-in**

- R1. `auth_sign_in_google` answers `null` when the person closes Google's sheet. No Google account or no Google Play services on the phone gives `CAPABILITY_UNAVAILABLE` with field `google`/`unavailable` and a text that says what to do.
- R2. A session ends by itself only for a JSON answer with `error_code` `refresh_token_not_found`, `refresh_token_already_used`, `session_not_found`, `session_expired`, `user_not_found` or `user_banned`. Everything else is temporary.
- R3. After sign-out the next sign-in shows Google's account chooser again (`clearCredentialState`).
- R4. When a session ends by itself: delete tokens, `social_cache` and saved pictures at once; keep unsent posts for the same account. The database stays open while a run is unfinished, and no other account may sign in during that run. Before another account opens, delete the first one's unsent posts and drafts.
- R5. Manual sign-out: 409 with field `run`/`unfinished` during a run. The interface asks first and names the number of unsent posts. Deletes `active-account` and cancels the account's alarms.
- R6. `acceptsTerms` false gives `acceptsTerms`/`required`. The new-profile screen opens only after a 404 from `GET /me`.
- R7. Before renaming Phase 0 data, close the database after a WAL checkpoint, and also move `-wal` and `-shm`. A repeated or interrupted rename must be safe.
- R8. A 409 with field `account`/`deleting` signs the person out with the text "This account is being deleted".

**Account**

- R9. `GET /me`, `POST /me` and `POST /me/deletion` use `Viewer`. Being deleted: `GET` and `POST /me` give 409 `account`/`deleting`. `POST /me/deletion` gives 204 to someone already being deleted before it checks the recent sign-in. It also works without a profile, and then erases only the sign-in user. All other routes use `Member`, including the three media routes from Phase 0.
- R10. Recent sign-in means an `amr` entry with method `oauth`, at most 5 minutes old and 30 seconds in the future; a refresh does not renew it. `account_delete` and `account_delete_content` therefore ask Google again, and the phone checks that the new session belongs to the open account before it sends the request. They answer `false` when the person closes Google's sheet. The interface also asks the person to confirm in words first.
- R11. The profile row stays 24 hours after the sign-in user is erased, so that an old token cannot create a profile again.
- R12. The phone deletes the local database only after a 204. A marker file records that the request was sent. While it exists, the phone repeats the request: 204 continues, 403 removes the marker and says that nothing was deleted, anything else keeps the data. Before asking, the screen says in its own sentence that all workouts and health records on this phone are deleted and cannot be recovered.
- R13. Jobs that erase personal data retry without end, at most a day apart, and log each failure with kind and attempt.
- R14. Accepted deletions of accounts, contents, posts and comments are added as ID, kind and time to the file named by `DELETION_LOG` when it is set. `fitness-api reapply-deletions` applies it again after a backup is restored.
- R15. `termsVersion` must equal `fitness_domain::social::TERMS_VERSION`, otherwise 422 `termsVersion`/`unknown`.
- R16. The admin token is sent as `apikey` and as bearer token, and is never logged.

**People**

- R17. Pending and declined requests are both removed 30 days after `created_at`. Nothing the sender can call may differ between them. Cancelling a declined request sets `withdrawn_at`: the sender sees `NONE`. Sending again clears it and sets `created_at`, stays declined, and the recipient sees nothing.
- R18. Blocks: `PUT` answers `BLOCKED` when the caller's block exists already, otherwise 404 when the person is not visible. `DELETE` always answers `NONE`. Lock the pair first.
- R19. Friends are ordered by `responded_at` (also set for invites), requests by `created_at`. A repeated accept or decline gives the recipient the current state, and gives the sender 404 while they are not friends.
- R20. `DELETE /invites` cancels all of one's open codes. Too many open codes: 409 `code`/`limit`. A creator who is being deleted makes the code unusable. Accepting a code from a friend returns the profile and keeps the code. A used code can be repeated by the person who used it (C11).
- R21. `avatar_version` is the media ID.

**Posts**

- R22. The erase job removes files, media rows, comments, reactions and the caption at once, but keeps the empty post row 30 days. `POST /posts` with the ID of a deleted or removed post gives 404, and the phone drops the pending post. The phone gives up on posts first sent more than 30 days ago. Pictures that are missing, foreign, not ready or used give 422 `mediaIds`/`notReady`, and the phone uploads once more with a new media ID.
- R23. A comment or reaction is shown only if neither the viewer nor the post's author is in a block with its writer. One shared SQL condition serves lists, counts and report targets.
- R24. Comments: the writer may always delete their own (204). The post's author may delete any comment on a post they can see. A person who can see but not delete it gets 403. Everyone else gets 404.
- R25. Reports about a person always answer 204, except about oneself (409), and are stored when the profile exists. Posts and comments must be visible, and must not be one's own (409). A new report on a closed one opens it again. `remove` closes all open reports on the same target, and for a person it deletes picture and bio and sets the display name to the username. Files of removed posts and the text of removed comments are erased after 14 days. Closed reports are deleted after one year. Account erasure clears `details` on that person's reports. The operator's list leaves out the reporter, and `fitness-api reports <id> --link` prints a 60-second picture link.
- R26. `GET /users/{id}/posts` belongs to 005: 404 when the person is not visible, an empty page for a visible stranger, and hidden posts are shown.
- R27. The draft ID is the post ID. File transfers have a 5-minute limit. At start, delete only files that no `pending_uploads` row names. Delete a saved picture on a 404 from the API, not on 401, 429 or 5xx.
- R28. Before storing a finished picture, commit a delete job for its key, one hour later, that acts only if no row uses the key. Erase jobs also delete `uploads/{id}`.
- R29. 502, 503 and 504 without `application/problem+json` count as offline.
- R30. An ID chosen by the phone that belongs to someone else gives 409 without fields, after all other checks.

**Tests**

- R31. `services/api/tests/matrix.rs` lists every method and path once and fails when a route has no entry. Each entry has a result for the nine viewers in the security model, for a person without a profile and for a person being deleted.

Known limits: no WorkManager retry, no picture description yet, posts waiting on a second phone may still be sent after "delete content", a sign-in without a finished profile stays in the sign-in service unless the person deletes it, an operator cannot suspend a person, and records on a second phone cannot be opened any more after the account was deleted elsewhere. After a backup is restored, blocks, removed friends and narrowed audiences since that backup are lost (see [PRODUCTION_SERVER.md](../docs/PRODUCTION_SERVER.md#restore-a-backup)).
