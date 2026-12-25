# Production Server

Status: the Phase 0 API and its first migration were deployed on 2026-12-25 with the owner's approval. It listens only on the server itself. Nothing is public. Phase 1 is not deployed: the sections on the sign-in service, photo storage, settings, reports and restoring describe what it needs. They follow the code and local tests, and none of it has been tried on this server.

## Host

A Mac mini (M4, 16 GB memory, macOS) shared with other projects. Docker runs through OrbStack. The address and login are kept out of this repository.

## FitnessCircle environment

Folder on the server: `~/project/fitness-prod`

| Part | Setting |
|---|---|
| PostgreSQL 17 | Own project, network and volume. No published port. 1 GB memory limit |
| `fitness_migrator` | Owns the schema and runs migrations |
| `fitness_api` | Reads and writes rows; cannot change the schema |
| Passwords | Generated on the server in `.env`, readable only by the owner |
| API | `fitness-api:<commit>`, on `127.0.0.1:8090`, read-only file system, 512 MB memory limit |
| Sign-in and photo storage | Not set up. Until then every private request is refused. See below |
| Backup | At start and every 24 hours, kept 14 days in `backups/` on the same disk |

## Rules

- Other projects on the server are not changed.
- The API will use its own hostname under fluxion.vn. `api.fluxion.vn` belongs to another project.
- The database network has no internet access. Only the API also has a second network, for token keys and photo storage. The sign-in service will need one too, for Google's public keys.
- Deployment and any change to the Cloudflare tunnel need the owner's approval.

## Sign-in service

A self-run copy of Supabase Auth, `supabase/gotrue:v2.189.0`, the version used by `services/dev`. Phones reach it at their own address, and the API reaches it inside the server. It needs its own database role and schema, which the API's role cannot read.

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

The last two settings were tested together on a temporary copy of this version: after a deletion, its tables and log no longer named the invented person. They affect new entries only. A table that already has rows must be emptied once. Google sign-in with a real client ID has not been tested.

Its `/admin` addresses can erase users. Do not make them reachable from outside.

## Photo storage

One private bucket that speaks the S3 protocol. Cloudflare R2 is proposed and not decided (D5). Local tests use MinIO.

- The key of the API needs to read, write and delete objects in this bucket only. Phones use signed links, so nothing is public.
- Set a rule in the storage that deletes everything under `uploads/` after one day. Original pictures can hold a location. The API deletes them itself, and the rule covers what it could not.
- Files are not part of the database backup.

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
| `TRUST_CF_CONNECTING_IP` | `true` only when every request comes through Cloudflare. Then the limit for requests without a valid token counts the visitor's address. Anyone who reaches the API directly could invent that address | `false`: all visitors through the tunnel share one limit |
| `DELETION_LOG` | File for accepted deletions, see below | After a restore, deleted data comes back. The API warns when it starts |

`DELETION_LOG` needs a volume of its own:

- The container's file system is read-only and the program does not run as root, so its user must be able to write to the volume.
- Keep the file outside the database and its backups, and copy it to another place. It holds ID, kind and time only.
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

There is no message when a new report arrives. Someone must look regularly (D10).

## Deploy a new version

1. Build with `docker build -f services/api/Dockerfile -t fitness-api:<commit> .` on a Mac with Apple silicon, and copy it with `docker save` and `docker load`.
2. Save a backup with `pg_dump`.
3. Set `API_VERSION` in `.env`, then run `docker compose run --rm migrate` and `docker compose up -d --wait api`.
4. Check `http://127.0.0.1:8090/health` on the server.

To go back, set the earlier `API_VERSION` and start the API again. Migrations are not undone, so each one must also work with the version before it. After migration 0003, a version from before it accepts used invite codes again until they expire, at most 7 days. After migration 0004, a version from before it does not check revisions, so a late request can undo a newer change again, and apps that need the revision cannot read profiles from it.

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

Before step 5, the owner must decide how to protect people whose blocks were lost (D13).

## Before real users

- Copy backups to a different place. A disk failure now loses the data and its backups together.
- Enable automatic restart after power loss, which is off, and test that the containers return.
- Consider FileVault. It is off, so the disk is not protected by it. With FileVault on, a restart needs someone to unlock the Mac.
- Test a restore again with real migrations and the deletion log. Tests only imitated a restore by putting rows back.
- Set up the sign-in service, storage and settings above, and try a sign-in with a real Google account on a phone.
- Build the release app with `FITNESS_API_URL`, `FITNESS_AUTH_URL` and `FITNESS_GOOGLE_CLIENT_ID`. Also set `RUSTFLAGS="--remap-path-prefix=$HOME=/home"`, because the library otherwise contains the path of the home folder. This last setting has not been tried.
