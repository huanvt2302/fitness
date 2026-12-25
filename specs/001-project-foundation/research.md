# Research: Project Foundation

**Date**: 2026-12-25

## Repository and computer

This table shows the state before setup. The tools were installed later the same day; see [quickstart.md](quickstart.md).

The folder was empty and is not a git repository. There was no code, instruction file or convention to preserve.

| Tool | Found | Needed | Action |
|---|---|---|---|
| Rust | 1.100.1 through Homebrew rustup, not on PATH | 1.94 or newer | Add rustup to PATH |
| Rust formatting and lint tools | Not in the installed toolchain | rustfmt, clippy | Add components |
| Rust Android targets | None | arm64, x86_64 | Add targets |
| Tauri CLI | Missing | 2.13.1 | Project dependency through pnpm |
| Node.js | 20.16.0 | 22.13 or newer, required by the installed pnpm | Install a newer LTS with the existing nvm |
| pnpm | Installed, fails to start on this Node | Working | Fixed by the Node update |
| Java | 22 (arm64) by default, also 8 and 11; 21 for Intel only | 21 for arm64 proposed | Install, confirm in S1 |
| Android SDK | Platforms 34 and 36, build tools up to 36.1.0, emulator, platform tools | Platform 37 | Add |
| Android NDK | Missing | 28 or newer | Add |
| Android command-line tools | Not found | Needed to install packages | Add |
| Emulator image and device | None | One arm64 image with Google APIs | Add |
| `ANDROID_HOME`, `NDK_HOME`, `JAVA_HOME` | Not set | Set | Add to the shell profile or a project script |
| Docker | 29.4.0, running | Yes | None |
| PostgreSQL client, Supabase CLI | Installed | Yes | None |
| uv | 0.13.10 | Yes, for Spec Kit | None |
| Spec Kit | Not installed, no `speckit` skills available | 1.5.1 | Install after approval |
| GitHub CLI | Missing | Optional | None |

## Findings that shaped the plan

| Topic | Finding | Decision |
|---|---|---|
| Spec Kit | v1.5.1 (2026-12-15). Claude Code commands are skills named `/speckit-…`, including `/speckit-converge` | Use the names in the master specification |
| Spec Kit setup | Initializing a folder with files needs `--force`, which can replace files at paths it manages | Commit these documents first, then compare |
| Tauri | 2.13.1 is stable, 3.0 is alpha | Stay on 2.x |
| SQLite | SQLx 0.9.1 bundles SQLite and offers SQLCipher. Android behavior not confirmed from documents | S4 |
| Type generation | tauri-specta for Tauri 2 is a release candidate | S2 compares it with ts-rs |
| Local object storage | The MinIO repository is archived | Use the storage in the local Supabase stack |
| Health Connect | Unused change tokens expire within 30 days; default history is 30 days | Reread and match by ID |
| Location service | Cannot be started from the background with while-in-use permission | Recovery needs the user to open the app |
| Alarms | Windows shorter than 10 minutes are normally extended to 10 | Reminder text says "around" |
| Google Play | Target API 36 is required now, 37 from August 2027 | Target 37 |

Not confirmed: whether the official notification and geolocation plugins cover part of S6 and S7, exact Supabase email limits, and whether 32-bit ARM phones matter for the test group.

The proposed PostgreSQL and SQLite definitions were loaded into temporary databases without errors. The visibility function returned the expected viewers for an author, close friend, friend, pending, declined, unrelated and blocked accounts. This checks the proposal, not an implementation.

## Technical spikes

Each spike ends as **Pass**, **Pass with limits** or **Fail**. A fail uses the fallback, or returns to the product owner where none exists.

| Spike | Question | Method | Pass | Fallback |
|---|---|---|---|---|
| S1 Android build | Does Tauri 2 build and open on this Mac? | Scaffold, build for arm64, open on emulator, check 16 KB alignment, record size and time | Opens, no crash, aligned | None. Return to product owner |
| S2 UI to Rust | Are requests, errors and streamed updates typed end to end? | Two commands, one failure and one channel; compare both type generators | A changed Rust type breaks the TypeScript check | Maintain a small wrapper by hand, with a contract test |
| S3 Rust to Kotlin | Can the plugin return data, errors and permission results, and protect a secret? | Capability check, permission request, and Keystore round trip after a restart | All work after activity recreation | Direct JNI for the failing part |
| S4 SQLite | Does SQLx work on Android with WAL, migration and forced stops? | 20 forced stops during writes, 100,000 synthetic points, compare plain and SQLCipher | No loss of committed data, queries recorded | rusqlite |
| S5 Health Connect | Can records be read, changed, deleted and reread safely? | Synthetic records on Android 14 or later, plus one older version with the separate app | Three imports, no duplicates; refusal and expired token handled | Reread 30 days each time |
| S6 Recording | Does the service record without the interface, and recover? | JNI writes with activity destroyed, screen off, process killed; one 30-minute outdoor run per phone | No loss of saved samples, gap marked, service stops | Append-only file in Kotlin, imported by Rust |
| S7 Reminders | Do inexact alarms arrive once and survive restart? | 20 alarms, idle mode, restart, time-zone change; test the official plugin first | None duplicated or lost; delays recorded | Custom alarm module |
| S8 Private media | Can access be limited per request? | Local storage, three accounts, expired link, image with EXIF, repeated upload | All forbidden requests refused, EXIF removed | Send images through the API |

Order: S1, then S2 and S3, then S4. S5, S6 and S7 follow. S8 needs only the Rust workspace, so it can run at any time after setup.

## Results

None. No spike has been run.
