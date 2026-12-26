# Production Server

Status: Phase 1 runs here since 2026-12-25, and the API of Phases 2 to 8 since 2026-12-26: image of version 0.8.1 with migrations 0001 to 0006 and the administration website, the sign-in service and photo storage. A database dump was saved before each update. With the owner's approval, three addresses are public through the existing Cloudflare Tunnel. `CONTACT_EMAIL` is not set, so the pages for account deletion and privacy answer 404.

Tried on this server: the checks under [Public addresses](#public-addresses), and one sign-in with a real Google account from a phone, up to the new-profile screen. Not tried: a photo upload over the internet, and two people on two phones. The sections on reports and restoring follow the code and local tests.

## Host

A Mac mini (M4, 16 GB memory, macOS) shared with other projects. Docker runs through OrbStack. The address and login are kept out of this repository.

## FitnessCircle environment

Folder on the server: `~/project/fitness-prod`

| Part | Setting |
|---|---|
| PostgreSQL 17 | Own project, network and volume. No published port. 1 GB memory limit |
| `fitness_migrator` | Owns the schema and runs migrations |
| `fitness_api` | Reads and writes rows; cannot change the schema |
| Passwords | Generated on the server in `.env`, readable only by the owner. All were replaced once before the addresses were opened |
| API | `fitness-api:<commit>`, on `127.0.0.1:8090`, read-only file system, 512 MB memory limit |
| `auth` | Sign-in service, GoTrue v2.189.0, Google only |
| `storage` | Photo storage, Versity S3 Gateway v1.12.0. Keeps plain files on a volume |
| `files` | Every hour, removes files under `uploads/` that are older than one day. Every day, saves photos and the deletion log in a tar file, kept 14 days on the same disk |
| Deletion log | On a volume of its own |
| Database backup | At start and every 24 hours, kept 14 days in `backups/` on the same disk |

## Public addresses

The tunnel passes on only these paths:

| Address | Paths |
|---|---|
| `fitness-api.fluxion.vn` | `/health`, `/api/v1/` |
| `fitness-auth.fluxion.vn` | `/token`, `/logout`, `/.well-known/jwks.json` |
| `fitness-media.fluxion.vn` | `/media/...` |

Checked from outside on 2026-12-25:

| Request | Answer |
|---|---|
| Health of the API | 200 |
| Private request without a token | 401 |
| Admin, health and sign-up addresses of the sign-in service | 404 |
| Picture without a signed link | 403 |
| List of the files in the bucket | 404 |

## Rules

- Other projects on the server are not changed.
- FitnessCircle uses its own hostnames under fluxion.vn. `api.fluxion.vn` belongs to another project.
- The database network has no internet access. The API also has a second network, for token keys and photo storage. The sign-in service needs internet access for Google's public keys.
- Deployment and any change to the Cloudflare tunnel need the owner's approval.

## Sign-in service

A self-run copy of Supabase Auth, `supabase/gotrue:v2.189.0`, the version used by `services/dev`. Phones reach it at its public address, and the API reaches it inside the server. It needs its own database role and schema, which the API's role cannot read.

| Setting of the service | Value | Reason |
|---|---|---|
| Google provider | On, with the web client ID that the app is built with | The only way to sign in |
| `GOTRUE_EXTERNAL_EMAIL_ENABLED` | `false` | No email sign-up |
| `GOTRUE_EXTERNAL_ALLOWED_ID_TOKEN_ISSUERS` | Not set | It admits the stand-in for Google that local tests use |
| `GOTRUE_JWT_KEYS` | A private ES256 key made on the server | The API accepts only ES256 |
| `GOTRUE_JWT_ISSUER`, `GOTRUE_JWT_AUD` | The same issuer as `AUTH_ISSUER`; `authenticated` | The API checks both |
| `GOTRUE_JWT_EXP` | `3600`. Never more than 24 hours | An erased account relies on old tokens having ended after 24 hours |
| `GOTRUE_SECURITY_REFRESH_TOKEN_ROTATION_ENABLED` | `true` | The phone expects a new refresh token each time |
| `GOTRUE_AUDIT_LOG_DISABLE_POSTGRES` | `true` | Otherwise its audit table keeps the email address after an account was deleted |
| `GOTRUE_LOG_LEVEL` | `warn` | Set together with the line above so that the container log does not hold the address either |

The last two settings were tested together on a temporary copy of this version: after a deletion, its tables and log no longer named the invented person. They affect new entries only. A table that already has rows must be emptied once. Both are set on this server. A sign-in with a real Google account worked on 2026-12-25.

Its `/admin` addresses can erase users. They answer 404 from outside. Keep it so.

## Photo storage

One private bucket that speaks the S3 protocol, on this Mac (D5). Versity S3 Gateway serves it and keeps plain files on a volume. Local tests use MinIO.

- The key of the API needs to read, write and delete objects in this bucket only. Phones use signed links, so nothing is public.
- Original pictures under `uploads/` can hold a location. The API deletes them itself. The service `files` removes every hour what is older than one day, which covers what the API could not delete.
- Files are not part of the database backup. The service `files` saves them in a daily tar file. File attributes, such as the content type, are not in it, so unpacking it does not bring them back. No restore from it is recorded.

## Settings of the API

They are environment variables from `.env`. A partly filled group stops the start.

| Setting | Meaning | Without it |
|---|---|---|
| `DATABASE_URL` | Connection of the role `fitness_api` | Does not start |
| `MIGRATION_DATABASE_URL` | Connection of the role `fitness_migrator`. Only for `migrate` | `migrate` fails |
| `BIND` | Address and port | `127.0.0.1:8080` |
| `RUST_LOG` | Which log lines are written. Keep `info`, because only that level was searched for personal data | `info` |
| `AUTH_ISSUER`, `AUTH_JWKS_URL` | Issuer of the tokens, and where the public keys are. The API reads the keys when it starts, so the sign-in service must run first | Every private request is refused, with a warning |
| `AUTH_ADMIN_URL`, `AUTH_ADMIN_TOKEN` | The sign-in service inside the server, and a token with the role `service_role` | Erasing accounts waits before the sign-in user, with a warning |
| `S3_ENDPOINT`, `S3_REGION`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY` | Photo storage as the API reaches it | Photo requests answer 503, and file deletions wait |
| `S3_PUBLIC_ENDPOINT` | The address in links for phones, when it differs from `S3_ENDPOINT`. Must be HTTPS | Links use `S3_ENDPOINT` |
| `TRUST_CF_CONNECTING_IP` | `true` only when every request comes through Cloudflare. Then the limit for requests without a valid token counts the visitor's address. Anyone who reaches the API directly could invent that address | `false`: all visitors through the tunnel share one limit. Here it is `true`, because the port is published on this Mac only |
| `CONTACT_EMAIL` (from Phase 5) | The address that the pages for account deletion and privacy name. The API does not start with something that is not one plain address | Both pages answer 404 |
| `DELETION_LOG` | File for accepted deletions, see below | After a restore, deleted data comes back. The API warns when it starts |
| `AI_SECRET` (from Phase 8) | 32 random bytes in Base64, made with `openssl rand -base64 32`. Encrypts the key of the AI service in the database. Keep it out of the backups of the database. After a change the key of the AI service must be entered again | The AI coach is off, and the administration says why |
| `GOOGLE_CLIENT_ID` (from 0.8.1) | The web client ID that the app is built with. Turns on the administration website. The API does not start with something that is not a plain ID, or without `AUTH_ISSUER` | The website answers 404 |

`DELETION_LOG` needs a volume of its own, and has one here:

- The container's file system is read-only and the program does not run as root, so its user must be able to write to the volume.
- Keep the file outside the database and its backups, and copy it to another place. The daily copy is still on the same disk. It holds ID, kind and time only.
- Never empty or replace it while a backup older than its lines still exists.
- If it cannot be written, erasure waits and the API logs an error every 30 seconds. A deletion can take up to 30 seconds to reach the file.

## Handle reports

Run these in the API's container. The output holds private text, so do not save it.

| Command | Effect |
|---|---|
| `docker compose exec api /fitness-api reports` | Lists open reports, without naming who reported |
| `docker compose exec api /fitness-api reports <report> --link` | Prints a link to the reported picture that works for 60 seconds |
| `docker compose exec api /fitness-api resolve <report> dismiss` | Closes the report. The content stays |
| `docker compose exec api /fitness-api resolve <report> remove` | Hides a post or comment at once and closes all open reports about it. It is erased after 14 days. For a person it clears picture, bio and display name |

From Phase 6, reports can also be about a group, a challenge or an event. Removing clears the name of a group, or deletes the challenge or event at once.

There is no message when a new report arrives. Someone must look regularly (D10).

## AI coach (from Phase 8)

1. Put `AI_SECRET` and `GOOGLE_CLIENT_ID` into `.env` and restart the API. In Google Cloud, add the address of the API, such as `https://fitness-api.fluxion.vn`, to the JavaScript origins of this web client.
2. Make a person an administrator. The ID is the one of the profile:

| Command | Effect |
|---|---|
| `docker compose exec api /fitness-api grant-admin <user-id>` | This person can enter the administration website |
| `docker compose exec api /fitness-api revoke-admin <user-id>` | Takes it back at once |
| `docker compose exec api /fitness-api list-admins` | Lists the IDs |

3. The administrator opens `/api/v1/pages/admin`, signs in with the Google account of the app, chooses the service, enters its key and a model, tests it and switches it on. The key never belongs into a chat, a file or `.env`.
4. Set a spending limit at the service. The app limits requests for each person and day, not money.

## Delete an account on request by email (from Phase 5)

1. Make sure that the request comes from the address of the account.
2. `docker compose exec -T api /fitness-api find-account`, then type the address. It is not in the shell history that way. The answer is the user ID and username.
3. `docker compose exec api /fitness-api erase-account <user-id>`. This is the same as deleting the account in the app, and cannot be undone.

## Deploy a new version

1. Build with `docker build -f services/api/Dockerfile -t fitness-api:<commit> .` on a Mac with Apple silicon, and copy it with `docker save` and `docker load`.
2. Save a backup with `pg_dump`.
3. Set `API_VERSION` in `.env`, then run `docker compose run --rm migrate` and `docker compose up -d --wait api`.
4. Check `http://127.0.0.1:8090/health` on the server.

To go back, set the earlier `API_VERSION` and start the API again. Migrations are not undone, so each one must also work with the version before it. After migration 0003, a version from before it accepts used invite codes again until they expire, at most 7 days. After migration 0004, a version from before it does not check revisions, so a late request can widen an audience again, and apps that need the revisions cannot read profiles from it.

Migration 0005 (Phase 6) adds groups. Going back to an API from before it is for emergencies only. The database still decides correctly who sees a group post, but that version tells the author "Only me", and it does not clear up invitations, challenges, events and notifications. To make the display true, run `UPDATE posts SET visibility = 'ONLY_ME', privacy_revision = privacy_revision + 1 WHERE visibility = 'SELECTED_GROUP'` afterwards. Update the API before anyone gets the app of Phase 5 or later. The app of Phase 1 keeps working with the new API: its core was tried against it locally, its screens were not.

## Restore a backup

1. Stop the API. It must not run before step 5, because deleted content would be visible. Nothing in the program checks this.
2. Copy the current deletion log to a safe place.
3. Restore the database.
4. Run `docker compose run --rm migrate`, then `docker compose run --rm api reapply-deletions`. It must end without an error; an error means that a line could not be read or the database refused a change. Running it again is harmless.
5. Start the API. Its jobs then erase files and sign-in users again.

The log covers deleted accounts, contents, posts and comments, including posts and comments that the operator removed. These changes since the backup are lost:

- blocks, removed friends and narrowed audiences, so someone can see posts again who should not
- reactions that were taken back, and hidden posts
- profile texts that the operator removed. Repeat those removals, if the report is known
- from Phase 6: leaving a group, being removed from one, numbers and answers taken back, and names of groups that the operator removed

Before step 5, the owner must decide how to protect people whose blocks were lost (D13). For groups, the [design](../specs/phase-6-design.md#clearing-up) names what to delete before the API starts.

## Before real users

- Copy the backups of database, photos and deletion log to a different place. A disk failure now loses the data and its backups together.
- Enable automatic restart after power loss, which is off, and test that the containers return.
- Consider FileVault. It is off, so the disk is not protected by it. With FileVault on, a restart needs someone to unlock the Mac.
- Test a restore again with real migrations, photos and the deletion log. Tests only imitated a restore by putting rows back.
- Try a photo upload over the internet, and two people on two phones.
- Sign the app with a release key. The one on the test phone was built with `scripts/build-android.sh` and signed with the debug key of the development Mac.
