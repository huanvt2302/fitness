# Android Integration

Status: everything below is built, apart from push messages. It was tested on emulators with Android 17, and in Phase 1 also Android 9, with invented data. On a real phone, only starting the app and one sign-in with Google were tested. The designs of the [phases](../specs/) hold the details.

## Platform levels

| Setting | Proposal | Reason |
|---|---|---|
| Oldest version | API 28, Android 9 | The Health Connect app needs Android 9 or later. Its library supports API 26, but those phones could not use it |
| Target | API 37 | Used by the current Tauri template. Google Play requires 36 now and 37 from August 2027 |
| NDK | 28 or newer | Produces the 16 KB page alignment Google Play requires |
| Processor types | arm64 and x86_64 | Phones and emulators. 32-bit ARM is decided from the test device list |

## Native modules

All belong to the single plugin `android-platform`, except where an existing plugin is enough.

| Module | Android API | Used by | Existing option | Phase |
|---|---|---|---|---|
| Secret storage | Keystore | F01 | None confirmed; own module since S3 | 1 |
| Google sign-in | Credential Manager with Google Play services | F01, F15 | None confirmed | 1 |
| Pictures | Photo Picker, the phone's camera app, `ImageDecoder` | F02, F04 | None that also decodes HEIC and removes metadata | 1 |
| Reminders | AlarmManager, receivers for restart, time and zone changes | F07 | Official notification plugin 2.8.1; S7 tests whether it covers rescheduling and snooze | 2 |
| Push | Firebase Cloud Messaging | F07 | None confirmed | 2 |
| Health | Health Connect client 1.1.0 | F10, F11 | None confirmed | 3 |
| Saving and opening a file | Android's file dialogs | F15 | None that also checks the saved file | 5 |
| Recording service | Foreground service, GPS provider | F12 | Official geolocation plugin does not provide this service; confirm in S6 | 4 |
| Widgets | `AppWidgetProvider` with RemoteViews. Glance was not used, because three lines of text do not justify another library | F17 | None | 6 |

Uploads are retried by Rust while the app process is alive and when the app opens. WorkManager is not used yet (P10), so a post waits until the app is opened again. This is a known limit. Community plugins are considered only if maintained and reviewed.

## Permissions

| Permission | Asked when | If refused |
|---|---|---|
| Notifications (Android 13+) | First reminder is enabled | Plans work without reminders |
| Precise location | First run starts | Manual run entry is offered |
| Health Connect read: exercise, distance, heart rate, steps | The person connects Health Connect | Other types continue |
| Foreground service, location type | Granted at install | Not applicable |
| Wake lock | Granted at install. Held only while a run is recorded and not paused, so that a tunnel does not look like a stopped app | Not applicable |
| Vibration | Granted at install. Only for the end of a rest when notifications are refused, because otherwise the notification vibrates | Not applicable |
| Start after a restart | Granted at install. Sets the reminders again | Not applicable |

The screen stays on through a flag of the window (`FLAG_KEEP_SCREEN_ON`), which needs no permission. It is set only while a guided workout is in front and the person has chosen it.

Not requested: camera (the phone's camera app takes the picture), background location, exact alarms, broad photo access, contacts, body sensors, Health Connect write, background or history access.

## Google sign-in

1. Rust makes a random nonce of 32 bytes and passes its SHA-256 and the public web client ID to Kotlin.
2. Kotlin shows Android's own sheet and returns the identity token. It does not log or keep it.
3. Rust exchanges the token at the sign-in service. See [SECURITY_MODEL.md](SECURITY_MODEL.md#sign-in-and-sessions).

| Result | Behavior |
|---|---|
| The person closes the sheet | No error. The command answers `null`, or `false` when it was asked before a deletion |
| No Google account, or no Google Play services | `CAPABILITY_UNAVAILABLE` with `google`/`unavailable`, and a text that says what to do |
| The person signs out | `clearCredentialState`, so that the next sign-in shows the account chooser |

The sheet needs Google Play services, so phones without them cannot sign in. In debug builds with `FITNESS_DEV_ISSUER` set, the token comes from a local file instead. That code does not exist in release builds.

## Pictures

- Android's picker gives access to the one chosen picture. No photo permission is requested.
- Kotlin decodes it, fixes the rotation, limits it to 2048 px on the longer side and writes a new JPEG into the app's private folder. This reads HEIC and leaves out metadata such as the location. The server encodes the picture again.
- The original from the camera is deleted as soon as the draft is ready, fails or is cancelled. `photosClear` deletes prepared pictures that Rust has not moved away.
- If Android ends the app while the picker or camera is open, the draft is not restored.

## Reminders

- Rust calculates the next 14 days of occurrences from the plan, rest days, exceptions and quiet hours. It passes the complete list to Android, which replaces everything scheduled before.
- Each reminder has a `setWindow` alarm (10 minutes) and a `setAndAllowWhileIdle` alarm, because the first kind waits while the phone sleeps deeply. The first to arrive counts. See [0007](decisions/0007-inexact-reminders.md).
- The list includes the last hour. A reminder that was due but never delivered, for example during a restart, is shown once.
- The list is rebuilt after a restart, app update, time or time-zone change, plan edit and app start. Receivers run Rust through JNI, so there is no second rule set in Kotlin.
- If the app is not opened for 14 days, a daily maintenance alarm extends the list.
- Signing out and deleting the account cancel all alarms of that account.

## Health Connect

**Availability.** Android 14 and later include it. Android 9 to 13 need the separate app. The UI has a state for available, needs update and unavailable.

**Reading**

1. The first import reads the last 30 days, the limit without the history permission, then stores one changes token, for sessions.
2. Later imports read changes since the token, and the last 7 days again, because a watch app may write distance and heart rate after the session. The records and the new token are saved in one transaction, so an interruption repeats work without duplicating it.
3. An unused token expires within 30 days. The app then reads all 30 days again and matches by external ID.
4. Import runs when the app comes to the front, at most every 15 minutes, or when the user asks, because background reading is not requested.

**Duplicates and conflicts**

| Situation | Rule |
|---|---|
| Same external ID | Update the existing record if the external version is newer |
| Deleted in FitnessCircle | Stays deleted. Its ID is kept without values |
| Deleted at the source | Delete the imported record. A session with the user's own notes is kept and marked as removed at the source |
| Same time, different source | Same or compatible activity type and at least 50% overlap of the shorter session: treat as the same activity |
| Which one counts | Session recorded in FitnessCircle, then the import with more metrics, then the earliest import. The other is linked and excluded from totals |
| User disagrees | They can separate or merge the sessions, and later imports respect it |
| Distance of one session | Add up the records of the app that wrote the session. Health Connect's total leaves out apps that are not in the user's priority list |
| Steps per day | Health Connect's own daily totals, with the same limit, so both show the same number. There is no distance per day (H7) |
| Metric missing | Stored as empty and shown as "not available" |

The 50% value was tested with invented records. It has not been tried with a real watch.

## GPS recording

- Service type `location`, started only by a tap while the app is visible, stopped when the run ends.
- One position a second from the GPS provider, without batching. Battery use has not been measured on a phone (T10).
- Rust rejects points with accuracy worse than 30 m, out-of-order times, or a speed above 12.5 m/s. These limits are starting values.
- Distance is the sum between accepted neighboring points in one segment. Pause, or more than 30 seconds without a good point, starts a new segment. Nothing is interpolated.
- A phone without a GPS receiver cannot start a run (`CAPABILITY_UNAVAILABLE`).
- On a locked screen the notification hides time and distance, unless the person lets Android show all notification content there.
- While the signal is poor, the UI shows the last known distance and a signal warning.
- After the process is killed, Android does not allow a while-in-use location service to restart from the background. The app posts a notification and continues only when the user opens it.

## Home screen widget

- It shows the companion and the streak until the person turns them off, and other lines only after they were turned on. After signing out or when something fails it shows only the name of the app.
- Its arrangement follows the size that the home screen tells ([F29](../specs/027-streak-widget/spec.md)).
- It renews itself once an hour and after a change in the app, without alarm, network or extra library.
- Newer phones do not offer it on the lock screen.

## Saved file

Android's own dialogs choose the place, so no storage permission is needed. After saving, the app opens the file again and checks it. A file that is opened is untrusted: its number and size of entries are limited while reading. See the [design](../specs/phase-5-design.md#kotlin).

## App lifecycle

| Event | Behavior |
|---|---|
| WebView reload or activity recreation | UI asks Rust for the current state. Each new activity gets its own window name, because the old one can still exist |
| WebView older than 111 | A static page explains how to update it |
| App swiped away during a run | Service continues where the phone allows it; behavior is recorded per device |
| Low memory kill | Unfinished session is recovered at next start |
| Back button | Closes sheet, then screen, then returns to the first tab, then leaves the app; never ends a run |
| Nobody is signed in | Android services find no account and do nothing |
| The records cannot be opened | Android services get an error and keep the alarms set before. The next call tries again |
| The recording service cannot start | A new run is discarded. A recovered or resumed run is paused, so that "Resume" can try again |
| The session cannot be read from the Keystore for a moment | Nothing is deleted, and the app tries again. Only a session that is certainly lost needs a new sign-in |
| Session ends by itself during a run | The account's database stays open and recording continues. No other account can sign in until the run is finished or discarded |

## Google Play requirements to prepare

| Topic | Needed |
|---|---|
| Health permissions | Declaration of each data type and approved use, and a privacy policy |
| Precise location | Google's preview policy describes a new declaration for precise location around January 2027. Check the final text before release |
| Foreground service | Declaration and a video showing the user starting a run |
| User content | Accepted terms before posting, report, block, and active moderation |
| Account deletion | In the app (006) and on a public web page, which does not exist yet |
| Data Safety form | Matches [PRIVACY_MODEL.md](PRIVACY_MODEL.md) |

## Sources

Checked on 2026-12-25:

- [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), [mobile plugins](https://v2.tauri.app/develop/plugins/develop-mobile/) and [Tauri 2.12](https://tauri.app/blog/tauri-2.12/)
- Health Connect [setup](https://developer.android.com/health-and-fitness/health-connect/get-started), [synchronization](https://developer.android.com/health-and-fitness/health-connect/sync-data), [routes](https://developer.android.com/health-and-fitness/health-connect/features/exercise-routes) and [releases](https://developer.android.com/jetpack/androidx/releases/health-connect)
- Android [foreground service types](https://developer.android.com/develop/background-work/services/fgs/service-types) and [alarms](https://developer.android.com/develop/background-work/services/alarms/schedule)
- Google Play [target API](https://support.google.com/googleplay/android-developer/answer/11926878), [health permissions](https://support.google.com/googleplay/android-developer/answer/12991134), [foreground services](https://support.google.com/googleplay/android-developer/answer/13392821), [location](https://support.google.com/googleplay/android-developer/answer/9799150), [location preview policy](https://support.google.com/googleplay/android-developer/answer/17033915), [user content](https://support.google.com/googleplay/android-developer/answer/9876937) and [account deletion](https://support.google.com/googleplay/android-developer/answer/13327111)
