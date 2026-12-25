# Production Server

Status: database prepared on 2026-12-25. The API is not deployed, because it does not exist yet. Nothing is public.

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
| Backup | At start and every 24 hours, kept 14 days in `backups/` on the same disk |

## Rules

- Other projects on the server are not changed.
- The API will use its own hostname under fluxion.vn. `api.fluxion.vn` belongs to another project.
- The API network currently has no internet access. The API container gets a second network when it is deployed, for token keys and photo storage.
- Deployment and any change to the Cloudflare tunnel need the owner's approval.

## Before real users

- Copy backups to a different place. A disk failure now loses the data and its backups together.
- Enable automatic restart after power loss, which is off, and test that the containers return.
- Consider FileVault. It is off, so the disk is not protected by it. With FileVault on, a restart needs someone to unlock the Mac.
- Test a restore again with real migrations.
