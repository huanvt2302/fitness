# Research: Project Foundation

**Date**: 2026-12-25

## Repository and computer

This table shows the state before setup. The tools were installed later the same day; see [quickstart.md](quickstart.md).

The folder was empty and is not a git repository. There was no code, instruction file or convention to preserve.

| Tool | Found before setup | Needed | Action |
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

Installed versions: Rust 1.100.1, Node.js 26.15.0, pnpm 11.5.2, Java 21.0.13.1, Android platform 37.0, build tools 37.0.0, NDK 29.0.14206865, Spec Kit 1.5.1, cargo-deny 0.22.3, Docker 29.4.0. Library versions are in the lock files.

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

Measured on 2026-12-25 on the owner's Mac (Apple silicon) with emulators. **No physical phone or watch has been tested.** Emulator times do not predict phone times.

| Spike | Result | In short |
|---|---|---|
| S1 Android build | Pass on emulator | Builds, opens, 16 KB aligned |
| S2 UI to Rust | Pass | A changed Rust field breaks the TypeScript check |
| S3 Rust to Kotlin | Pass on emulator | Secret storage and permission answers work, also when the screen is recreated |
| S4 SQLite | Pass on emulator | 20 forced stops, nothing lost |
| S5 Health Connect | Pass with limits | Android 17 only. Older versions with the separate app are not tested |
| S6 Recording | Pass with limits | Emulator only. The outdoor test needs a phone (D4) |
| S7 Reminders | Pass on emulator | Works offline, in deep sleep and after a restart; up to about 10 minutes late |
| S8 Private media | Pass | All forbidden requests refused, location removed |

### S1 and S2: app and typed calls

| Measure | Value |
|---|---|
| First Android build, debug | 191 s |
| Installation file | 164 MB debug, 22 MB optimized (arm64) |
| Cold start | 1,396 ms debug; optimized: median 0.68 s of 8 (0.44 to 1.02 s) |
| Memory (PSS), optimized, first screen | about 90 MB for the app, and about 190 MB more for Android's separate WebView process |
| 16 KB alignment | `zipalign -c -P 16` passes, library segments aligned to 0x4000 |

- Commands that are not listed, plugin commands and unknown commands are refused. A page from the internet cannot be opened or fetched.
- `ts-rs` was chosen over `tauri-specta`, whose version for Tauri 2 is a release candidate. `ts-rs` generates only types, so a small wrapper maps each command to its request and response. `export-types --check` fails when the committed file differs.
- **Defect found and fixed**: Android can create a new screen before it destroys the old one, for example after a font size change. Tauri then refused a second window named `main`, and the app stayed blank. Each screen now has its own window name.
- **Defect found and fixed**: Tauri ends the process when its last window closes, which would also end a run. The app now prevents this and opens a new window when the user returns.

### S3: secrets and permissions

- Four instrumented tests pass on Android 17 and Android 9: a new instance reads the secret, the file is unreadable, a damaged file returns nothing, and a name cannot leave the folder.
- Granting returns once. Refusing twice and then being blocked by Android returned `PERMISSION_DENIED` once each time, and no run was left behind.
- When the screen is recreated while the permission question is open, the grant is kept and no run starts. The user taps Start again.

### S4: local database

20 forced stops during continuous writing: 0 committed records lost, 0 damaged files. A save in airplane mode survives a forced stop. Android refuses to back up the app's data.

100,000 route points in 20,000 transactions, on the emulator with nothing else running:

| | Plain SQLite | SQLCipher |
|---|---|---|
| Total time | 43.5 s | 31.5 s |
| Median and 99th percentile per write | 1.35 ms, 18.3 ms | 1.40 ms, 3.8 ms |
| Read all points | 176 ms | 192 ms |
| Open again | 2.4 ms | 99 ms |
| File size | 7,472 KB | 7,608 KB |

One run each, so the difference in total time is noise and not a gain from encryption. The evidence for D9 is that encryption costs little except about 0.1 s when the app opens. The SQLCipher bundled today contains SQLite 3.53.4, which has a known flaw (RUSTSEC-2026-0459) that the plain 3.54.1 does not. The flaw needs a crafted database file, which this app never opens.

### S5: Health Connect

Android 17 with synthetic records: three imports added 1, 0 and 0 records. A deletion and a new record were both followed. With distance refused, other values are imported and distance is shown as not available. Import before permission returns `PERMISSION_DENIED`.

- Health Connect's own total left out the distance of an app that the user had not put in the priority list. Distance is therefore added up from the records of the app that wrote the session.
- **Not tested**: Android 9 to 13 with the separate Health Connect app, and real watch data.

### S6: recording

Emulator with a replayed route. A 30-minute recording with the screen off saved 920 points and 5,402 m of about 5,450 m replayed, with the notification visible throughout. The longest time between points was 4 s. Finishing stopped the service and location updates. Recording continues with the screen off and after the app is swiped away. Pause and resume work from the notification. Finishing stops the service. When the process was killed, all 19 saved points were kept, the user was notified, and the app offered to continue, save or discard.

- The emulator accepted batched location updates and then delivered none, so batching is off. Compare battery use on a phone before turning it on.
- Location uses Android's GPS provider directly, not Google's fused location. This avoids a dependency, and must be compared on a phone.
- The notification updates every second. Reconsider this with battery measurements.
- **Not tested**: a real outdoor run, battery use, and phone makers' battery managers (T038).

### S7: reminders

All on Android 17, with the time zone, restart and airplane-mode scenarios.

| Situation | Result |
|---|---|
| Deep sleep, `setWindow` alone, 13 due | 0 delivered while asleep; they arrived together on waking |
| Deep sleep, with a second `setAndAllowWhileIdle` alarm, 14 due | 14 delivered while asleep, in two groups, none twice. Longest delay 8 min 17 s |
| Airplane mode and a restart | Delivered 33 s after its time |
| Three reminders due during and after a restart | All delivered once: 43 s, 12 s and 3 min 57 s after their times |
| Time zone changed to Tokyo and back | Alarms follow the local time |

Android delivers these alarms in groups, so a delay of up to about 10 minutes is normal.

- **Defect found and fixed**: rebuilding the list dropped a reminder that was already due but not delivered yet, for example during a restart. The list now includes the last hour, and a missed reminder is shown once. In the repeated test, a reminder due while the emulator was restarting appeared as soon as it had started, and four automated Android tests cover the rule.
- After a restart, Android can take up to two minutes to tell the app. This was seen on a heavily loaded emulator.
- After a forced stop in Android settings, reminders stay off until the app is opened again. Apps cannot change this.

- The official notification plugin restores reminders after a restart but not after a time or time-zone change, and uses exact alarms. The project uses its own `alarmsReplace`.

### S8: private photos

Seven test groups pass against PostgreSQL 18 and an S3-compatible store.

- Nine kinds of viewer (author, friend, close friend, pending, declined, stranger, blocked, blocker, former close friend) were tested with four visibility settings. A refusal is identical to the answer for a photo that does not exist.
- Links stop working after their time, when changed, and without a signature. Expired, altered, unsigned, wrong-audience, wrong-issuer and wrong-key tokens are refused.
- Stored photos contain no EXIF data. The original is deleted. Files that are not JPEG or WebP, damaged files, and files with another size or type than declared are refused.
  - Note of 2026-12-25: this changed in Phase 1. The server accepts only JPEG (C9 of the [shared design](../phase-1-design.md#changes-made-while-building)). A damaged file is refused when it cannot be decoded. A JPEG that was cut off but can still be decoded is accepted.
- A link that was already given out works until its 60 seconds end, even if access is removed meanwhile.
- **Different from the plan**: the tests use PostgreSQL and a MinIO image instead of the local Supabase stack, and sign their own tokens, because the owner chose their own server (D5). The MinIO project is archived, so this image is for tests only. Real sign-in and the chosen photo storage must be tested in Phase 1.
- Storage needs a rule that deletes everything under `uploads/` after one day, for uploads that are never completed.

### Android 9

The app installs and opens on an Android 9 emulator, and secret storage works. That emulator has WebView 66 from 2018, which cannot run the interface. The app now explains in English and Vietnamese how to update instead of staying blank. The interface needs WebView 111 or newer. **Not tested**: the interface on an Android 9 phone with an updated WebView.

### Checks

Every gate was tested with a deliberate fault, and each fault was caught:

| Gate | Fault |
|---|---|
| Formatting | Wrong spacing |
| Clippy | Unused variable |
| Domain rule | SQLx added to `crates/domain` |
| Rust tests | Quiet hours condition reversed |
| Contracts | Field renamed only in Rust |
| TypeScript | Text assigned to a number |
| ESLint | `var` |
| Licenses | A license removed from the allowed list |
| Rust vulnerabilities | An old `time` version |
| Node vulnerabilities | An old `lodash` version |

`cargo deny` also found two real problems. `chrono` and `chrono-tz` are no longer maintained (RUSTSEC-2026-0555), so dates now use `jiff`. The bundled SQLite had RUSTSEC-2026-0459 and was updated.

The workflow has not run on GitHub yet. Android libraries from Gradle are not scanned for vulnerabilities.

## Dependencies

All licenses allow this use. `deny.toml` lists the accepted ones.

| Dependency | License | Why |
|---|---|---|
| tauri, tauri-build, tauri-plugin | MIT or Apache-2.0 | Android app shell |
| sqlx, libsqlite3-sys | MIT or Apache-2.0, MIT | SQLite and PostgreSQL. The second selects a fixed SQLite version |
| tokio, async-trait, tower | MIT, MIT or Apache-2.0 | Asynchronous work |
| serde, serde_json, uuid, url, base64 | MIT or Apache-2.0 | Data formats |
| jiff | MIT or Unlicense | Dates, time zones and daylight saving |
| thiserror, tracing, tracing-subscriber | MIT or Apache-2.0, MIT | Errors and logs |
| rustix | MIT or Apache-2.0 | Monotonic clock that counts sleep |
| jni | MIT or Apache-2.0 | Calls from the Android service to Rust |
| ts-rs | MIT | TypeScript types |
| axum, tower-http, reqwest | MIT, MIT or Apache-2.0 | API server and HTTP client |
| jsonwebtoken | MIT | Verifies sign-in tokens |
| rusty-s3 | BSD-2-Clause | Signs storage links without a large cloud library |
| image | MIT or Apache-2.0 | Re-encodes photos, which removes metadata |
| proptest, tempfile, p256 | MIT or Apache-2.0 | Tests only |
| Svelte, Vite, Tailwind CSS, Vitest, Testing Library, typescript-eslint | MIT | Interface, build and tests |
| TypeScript, ESLint, Prettier | Apache-2.0, MIT | Checks. TypeScript stays at 6.0 because typescript-eslint does not support 7 |
| AndroidX, Health Connect client, coroutines, Jackson | Apache-2.0 | Android side. Jackson comes with the Tauri template |
