# Security Model

Status: proposed.

## Private content authorization

A person may see a post only if all of these hold:

1. The post is not deleted or removed by moderation.
2. They are the author, or every check below passes.
3. Neither person has blocked the other.
4. They are friends now, by mutual acceptance.
5. The visibility allows them:

| Visibility | Author | Close friend | Other friend | Anyone else |
|---|---|---|---|---|
| ONLY_ME | Yes | No | No | No |
| FRIENDS | Yes | Yes | Yes | No |
| CLOSE_FRIENDS | Yes | Yes | No | No |
| SELECTED_GROUP | Rejected when creating a post until F18 | | | |

"Close friend" means a current friend whom the author placed on their own list. The list is never shown to its members.

### How it is enforced

- One function, `can_view_post`, defines the rule. It is in [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md). Feed, post, media, comment and reaction queries all call it.
- A denied or missing post gives the same 404 response, so its existence is not revealed.
- Media is requested by post and media ID. No endpoint accepts a storage key.
- The server checks access, then returns a storage link valid for 60 seconds. The Rust core downloads the image and gives the UI a local resource. The link never reaches JavaScript.
- Relationships are read at request time and are not cached.
- Only the author can edit or delete a post. A comment can be deleted by its author or by the post's author.
- Comments and reactions from a person the viewer has blocked are left out.
- Search returns only username, display name and avatar, and leaves out blocked pairs and people who turned off search.

### Limits of revoking access

Removing a friend, blocking, narrowing visibility or deleting a post stops later requests. It cannot recall a screenshot, a copy someone saved, or a link issued in the previous 60 seconds. The app clears its own cached copies on its next refresh and at logout. The privacy settings screen states this plainly.

### Test matrix

Every social endpoint is tested as: author, close friend, friend, pending friend, former friend, unrelated user, user blocked by the author, user who blocked the author, and signed-out caller.

## Sign-in and sessions

- Supabase Auth handles passwords, email codes and token issuing. FitnessCircle implements no cryptography of its own.
- Email verification and recovery use a code typed into the app, so no web domain or deep link is needed.
- The API checks signature, issuer, audience and expiry on every request using the published public keys.
- The refresh token is encrypted with a non-exportable Android Keystore key. The access token stays in Rust memory.
- Logout revokes the session, deletes tokens, the push token, cached media and social cache, and closes the account's database.
- A password passes from the form through IPC to Rust once and is not stored or logged.

## App boundary

- Only named commands are exposed, with a Tauri capability for the single main window. No shell, general filesystem or general HTTP plugin.
- The Content Security Policy allows only bundled scripts. The WebView cannot navigate to remote pages.
- Rust validates every command argument, even when the form already did.
- The app contains no service credentials. The Supabase public key and API address are not secrets.

## Server

- The API's database role cannot change the schema. Migrations use a separate role.
- Uploads: 10 MB limit, type determined from file content, decoded and re-encoded on the server. This removes EXIF and rejects malformed files even from a modified app. The phone also removes EXIF before uploading.
- Rate limits apply per user and per address, held in process memory while there is one instance. Sign-in limits belong to Supabase.
- Secrets come from the environment. Logs contain request ID, route, status and duration only.

## Main threats

| Threat | Protection |
|---|---|
| Guessing IDs to reach another user's content | Authorization on every request, 404 responses, random IDs |
| Sharing a media link | 60-second lifetime, issued per request |
| Former friend keeps access | Relationship checked at request time |
| Another account on the same phone reads health data | Separate database per account, opened only for the signed-in user |
| Lost phone | Android storage encryption and screen lock; remote session revocation |
| Script injection in the WebView | Strict CSP, text rendered as text, narrow commands |
| Contact discovery or harassment | Exact-prefix search with limits, opt-out, block, report |
| Leaked build secrets | No secrets in the repository; signing keys outside it |

A rooted phone can read any app's data. This is outside the protection the app can offer.
