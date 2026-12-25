# Production Server

Status: the Phase 0 API and its first migration were deployed on 2026-12-25 with the owner's approval. It listens only on the server itself. Nothing is public.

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
| Sign-in and photo storage | Not configured (D5). Until then every private request is refused |
| Backup | At start and every 24 hours, kept 14 days in `backups/` on the same disk |

## Rules

- Other projects on the server are not changed.
- The API will use its own hostname under fluxion.vn. `api.fluxion.vn` belongs to another project.
- The database network has no internet access. Only the API also has a second network, for token keys and photo storage.
- Deployment and any change to the Cloudflare tunnel need the owner's approval.

## Deploy a new version

1. Build with `docker build -f services/api/Dockerfile -t fitness-api:<commit> .` on a Mac with Apple silicon, and copy it with `docker save` and `docker load`.
2. Save a backup with `pg_dump`.
3. Set `API_VERSION` in `.env`, then run `docker compose run --rm migrate` and `docker compose up -d --wait api`.
4. Check `http://127.0.0.1:8090/health` on the server.

To go back, set the earlier `API_VERSION` and start the API again. Migrations are not undone, so each one must also work with the version before it.

## Before real users

- Copy backups to a different place. A disk failure now loses the data and its backups together.
- Enable automatic restart after power loss, which is off, and test that the containers return.
- Consider FileVault. It is off, so the disk is not protected by it. With FileVault on, a restart needs someone to unlock the Mac.
- Test a restore again with real migrations.
