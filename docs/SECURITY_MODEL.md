# Security Model

Status: describes what is built. The API of Phases 1 to 8 runs in production. The main points were compared with the code by hand on 2026-12-26, see [validation](../specs/validation-phases-2-to-7.md#security-model-read-against-the-code). No outside person has reviewed it.

## Private content authorization

A person may see a post only if all of these hold:

1. The post is not deleted or removed by moderation.
2. They are the author, or every check below passes.
3. The author has not asked for their account to be deleted.
4. Neither person has blocked the other.
5. They are friends now, by mutual acceptance or an invite code.
6. The visibility allows them:

| Visibility | Author | Close friend | Other friend | Anyone else |
|---|---|---|---|---|
| ONLY_ME | Yes | No | No | No |
| FRIENDS | Yes | Yes | Yes | No |
| CLOSE_FRIENDS | Yes | Yes | No | No |
| SELECTED_GROUP | Yes | Only members of the group | Only members of the group | Only members of the group |

For a group post, points 3 and 4 hold too, and membership replaces friendship (point 5). Author and viewer must both be in the group now.

"Close friend" means a current friend whom the author placed on their own list. The list is never shown to its members.

### How it is enforced

- One function, `can_view_post`, defines the rule. It is in [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md). Feed, post, media, comment, reaction and report queries all call it.
- A denied or missing post gives the same 404 response, so its existence is not revealed. The same is true for people: not found, in a block with the viewer in either direction, or being deleted.
- The audience of a post is sent only to its author. Otherwise a friend would learn that they are on a close-friends list.
- Media is requested by post and media ID. No endpoint accepts a storage key.
- The server checks access, then returns a storage link valid for 60 seconds. The Rust core downloads the image and serves it to the UI at `http://media.localhost/`, which exists only inside the app. The link never reaches JavaScript.
- The phone asks the API again for each view. A saved copy is used only after permission is confirmed, or while offline, and is deleted when the API answers 404. Offline use of other people's copies ends 7 days after the last confirmation.
- Relationships are read at request time and are not cached.
- Only the author can edit or delete a post. A comment can always be deleted by its writer, and by the post's author on a post they can see.
- Comments and reactions are left out, and not counted, when their writer is in a block with the viewer or with the post's author, or is being deleted.
- Search returns only username, display name, avatar and one's own relationship, and leaves out blocked pairs and people who turned off search.
- A declined request looks the same to its sender as a pending one in every answer.
- A report about a person always gives the same answer, so it cannot be used to find out who exists or who blocked whom.

- In a group, `can_view_in_group` decides for posts, challenges, numbers, events and answers, and `can_view_notification` for each entry of the bell. Someone who is only invited sees name, owner and number of members.
- An invitation that was declined still looks open to the owner of the group, for the same reason as a declined friend request.

### Limits of revoking access

Removing a friend, blocking, narrowing visibility or deleting a post stops later requests. It cannot recall a screenshot, a copy someone saved, or a link issued in the previous 60 seconds. The app deletes its own saved copy when the API refuses the next view, and all copies at sign-out. Without a connection it cannot learn that access has ended, so copies of other people's posts and pictures are deleted 7 days after the server last confirmed access (C16 of the [shared design](../specs/phase-1-design.md#changes-made-while-building)). Setting the clock back does not extend this. While the app does not run, expired copies stay in its private folder, and they are deleted before anything is shown. The privacy settings screen states this plainly.

### Test matrix

Every endpoint is tested as nine viewers: author, close friend, friend, pending friend, former friend, unrelated user, user blocked by the author, user who blocked the author, and signed-out caller. Each is also tested as a person without a profile and as a person being deleted. `services/api/tests/matrix.rs` lists every method and path once and fails when a route has no entry.

## Sign-in and sessions

- People sign in with Google only. There is no password, emailed code or email sent by FitnessCircle. The owner may add other ways later, and the API would not change, because it checks one kind of token.
- The phone makes a new random nonce for each sign-in, and Google puts its hash into the identity token. The self-run sign-in service (Supabase Auth) checks Google's signature, the client ID and the nonce, then issues a session. FitnessCircle implements no cryptography of its own.
- In production the service accepts Google only. Email sign-up is off, and no other issuer is allowed. The stand-in for local tests is compiled only into debug builds.
- The API checks signature, issuer, audience and expiry on every request using the published public keys, then that the person has a profile and is not being deleted.
- The refresh token is encrypted with a non-exportable Android Keystore key. The access token stays in Rust memory. No token reaches the interface.
- A Keystore failure does not end the session, because it can pass. The stored token is given up only when its key failed in three separate loads, each at least 30 seconds after the one before or after a restart of the phone, while a new key worked every time and no load succeeded in between. A stored token that was changed or damaged fails its authentication check and is given up at once. The person then signs in again.
- A session ends by itself only when the service says that it is over, with one of the codes in R2 of the design. The phone then deletes tokens, social cache and saved pictures at once. A lost connection or a server failure never ends it.
- Signing out revokes the session when there is a connection, and always deletes tokens, unsent posts, drafts, saved pictures and social cache, cancels alarms and closes the account's database. There is no push token.
- Deleting content or the account needs a Google sign-in from the last 5 minutes, shown by the `amr` entry `oauth` in the token. Renewing a session does not count. The phone also checks that the new sign-in belongs to the open account.
- After erasure, the profile row stays 24 hours longer than the sign-in user, so that an old access token cannot create a profile again.

## App boundary

- Only named commands are exposed, with a Tauri capability for the single main window. No shell, general filesystem or general HTTP plugin.
- The Content Security Policy allows only bundled scripts. The WebView cannot navigate to remote pages. Pictures may come only from the app itself and from `http://media.localhost`. Every permission that a page asks for, such as location, is refused.
- Rust validates every command argument, even when the form already did.
- The app contains no service credentials. The addresses of the API and the sign-in service and the Google web client ID are not secrets.
- The HTTP client follows no redirects, uses bundled root certificates and accepts only HTTPS, except `localhost` in debug builds.

## Server

- The API, the sign-in service and the photo storage are public through a Cloudflare Tunnel, which passes on only a short list of paths. The admin and sign-up addresses of the sign-in service and the list of stored files are not reachable from outside. The [checks](PRODUCTION_SERVER.md#public-addresses) were made on 2026-12-25.
- The API's database role cannot change the schema. Migrations use a separate role.
- Uploads: only JPEG, 10 MB limit, 6 megapixel limit, type determined from file content, a limited number at a time (C6), decoded and re-encoded on the server. This removes EXIF and rejects malformed files even from a modified app. The phone also removes EXIF before uploading.
- A stored picture always has a record or a delete job. The job is saved before the file is, so a stop in between leaves nothing behind.
- Rate limits apply per person, and per address for requests without a valid token. They are held in process memory while there is one instance. Sign-in limits belong to the sign-in service. The address is taken from `CF-Connecting-IP` only when `TRUST_CF_CONNECTING_IP=true`, because anyone can send that header directly. It is `true` in production, where the port is published on the server itself only.
- Secrets come from the environment. The token that may erase sign-in users is held only by the API and never logged. Logs contain method, route without its IDs, status and duration, and for jobs their kind and attempt. Technical errors are added without links and tokens. The sign-in service has its own log and audit table. In production the table is off and the log level is `warn`, for the reasons in [PRODUCTION_SERVER.md](PRODUCTION_SERVER.md#sign-in-service).
- The operator handles reports with commands on the server. Their output does not name the person who reported.

## AI service

- The key of the service is entered on the administration website by an administrator, sent once over HTTPS, encrypted with AES-256-GCM and bound to its service and address. It is never sent back: the screen gets its last four characters. A new address or service needs the key again, so an administrator's session cannot send a saved key to another place.
- `AI_SECRET` exists only in the environment of the API. A copy of the database alone does not reveal the key.
- Administrators are made only on the server. Others get the answer of a missing page.
- The website is three public files without any setting in them. A content security policy lets it run only its own script and Google's sign-in. The access token stays in the memory of the page for at most an hour, the refresh token is dropped, and every request is checked like one from a phone. Google's script sets its own cookie there.
- An address must be HTTPS with a public name. Redirects are not followed, an answer may have 1 MB, and four requests run at the same time. A public name can still point to an inner address; only an administrator can enter one.
- The answer of a model is untrusted. Server and phone each correct it to known exercises and fixed limits, and show texts as plain text. No text typed by a person is sent, so nobody can give the model instructions.
- Requests and answers are not logged. `ai_logs.rs` searches the log for values and key.

## Main threats

| Threat | Protection |
|---|---|
| Guessing IDs to reach another user's content | Authorization on every request, 404 responses, random IDs |
| Sharing a media link | 60-second lifetime, issued per request |
| Former friend keeps access | Relationship checked at request time. Saved copies end after 7 days without the server |
| Another account on the same phone reads health data | Separate database per account, opened only for the signed-in user |
| Lost phone | Android storage encryption and screen lock. Ending a session from another phone is not possible yet |
| Script injection in the WebView | Strict CSP, text rendered as text, narrow commands |
| Contact discovery or harassment | Exact-prefix search with limits, opt-out, block, report. The operator can remove content but cannot suspend a person yet |
| Someone with the unlocked phone deletes the account | A new Google sign-in is needed first |
| A restored backup brings deleted data back | Deletion log outside the database. The operator must apply it before the API starts; nothing in the program checks this. Blocks, removed friends, narrowed audiences and left groups since the backup are lost |
| A saved file is changed or made to harm | Number and size of entries are limited while reading, every value is checked like typed input, and the file is applied completely or not at all |
| Another app reads the saved file | Not prevented. The file is not encrypted, and the screen says so |
| A route in a screenshot shows where someone lives | The first view leaves out 200 m around start and end |
| The widget shows private things to people nearby | Week and plan only when chosen, the companion until it is turned off, never names or photos of others |
| A library with a known fault | `cargo deny`, `pnpm audit` and `scripts/check-android-libraries.sh`, also in CI |
| Leaked build secrets | No secrets in the repository; signing keys outside it |

A rooted phone can read any app's data. This is outside the protection the app can offer.
