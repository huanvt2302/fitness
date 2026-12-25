# Validation of Phases 2 to 7

One file for the features 007 to 020, instead of a `validation.md` in each folder. No task in these folders is ticked: a task needs every point of its acceptance, and some points need a person, a real phone or a watch.

Meaning: **PASS** was run and seen to work. **PARTLY** names what is missing. **NOT RUN** gives the reason. "Emulator" is Android 17 (API 37) with invented data and the local development services. Nothing here was tried on a real phone.

## Automated checks

| When | Rust | Interface | Android |
|---|---|---|---|
| Phase 2, 2026-12-25 | 373 passed | 241 passed | Build passed |
| Phase 3, 2026-12-26 | 391 passed | 250 passed | Build passed; `HealthReaderTest` 5 passed, 1 skipped (step totals, because the test app cannot add itself to the phone's list of step sources) |
| Phase 4, 2026-12-26 | 428 passed | 269 passed | Build passed; `RecordingTest` 4 passed |
| Phase 5, 2026-12-26 | 458 passed | 368 passed | Build and lint passed; all plugin tests 71 passed, 1 skipped (as in Phase 3) |

Each run also includes formatting, Clippy without warnings, the check that the domain has no outside effects, `cargo deny`, ESLint, the type check, the interface build and `pnpm audit`.

## Phase 2: personal fitness (007 to 011)

| Scenario | Result |
|---|---|
| Plan a gym workout, get the reminder, record it, see it in progress, in airplane mode | PASS on the emulator. The reminder came 2 to 3 minutes late, which is expected of inexact alarms |
| "Skip" and "Done" on the reminder | PARTLY: tested by automated tests, not tapped in the app |
| A weekly goal counts the workouts | PARTLY: automated tests only |
| 320 dp, text at 200%, TalkBack, both themes, on every screen | See Phase 5 |

## Phase 3: Health Connect and watches (012)

| Scenario | Result |
|---|---|
| Android's permission sheet, then the import of an invented watch run with distance and heart rate | PASS |
| The same workout entered by hand is counted once; "Count separately" undoes it | PASS |
| Disconnecting keeps the data; deleting it asks first and says how many workouts go | PASS |
| Steps | PARTLY: the list says "Not available" correctly. A real total was not seen, for the reason in the table above |
| Only some permissions given | PARTLY: automated tests only |
| A real watch, and Android 9 to 13 | NOT RUN: needs devices |

## Phase 4: runs (013)

| Scenario | Result |
|---|---|
| Location off, no permission, only the approximate location | PASS. Each says why and leads to the right settings |
| A run of 1.33 km with invented positions: time, distance, both paces, last kilometre | PASS |
| The notification shows time, distance and pace; pause, resume and finish from it | PASS |
| The window is swiped away while a run is recorded | PASS. The run went on and was finished from the notification |
| The app is stopped by force | PASS. "Your run was interrupted" on every tab, continuing works, and the lost 14 seconds are named and not counted |
| Location is switched off during a run | PASS. No distance is invented, and the route has a gap. The message after 30 seconds was tested automatically only |
| Route: ends hidden first, whole route after a tap, deleting it | PASS |
| Battery texts for each maker | NOT RUN: need the phones |
| Outdoors, with the screen off, for an hour, with battery use | NOT RUN: see the [field protocol](013-running-tracker/field-protocol.md) |

## Phase 5: beta readiness (014)

| Scenario | Result |
|---|---|
| Save a file, delete all records, restore it. A second file has the same records, routes and sets, byte for byte | PASS. The first try found a fault that no test had: some distances came back from the file with another last digit, so the app refused its own file. It is fixed and has a test |
| No connection, airplane mode: the file is made without the social part, and the screen says so | PASS |
| Cancel a restore; damaged, foreign and newer files; repeated restore; every limit of the storage | PASS in automated tests, not tapped in the app |
| 1,000 activities with routes | PASS on this Mac: saved in 1.54 s, restored in 2.05 s, 287 MB at most (limits 10 s, 20 s, 300 MB). Not measured on a phone |
| A crash is written down, one notice appears at the next start, the list can be deleted | PASS with a crash that Android caused. Rust panics, Kotlin exceptions and page errors: automated tests |
| The privacy policy opens in the browser | PASS. The page itself is a draft and answers 404 |
| `/pages/delete-account` | PASS on the local server |
| The log holds no file name, title or note | PASS |
| Text at 200% on a screen 320 dp wide: 24 screens without sideways scrolling, cut words or controls below 48 dp | PASS for the screens reached from the four tabs and Settings. NOT RUN: screens inside a running workout or run |
| Accessible names and roles on every route, in both languages | PASS in automated tests. TalkBack itself NOT RUN: needs a person |
| Android 9 | NOT RUN after Phase 1 |
| Known faults in Android libraries | PASS: 101 libraries, none open. Newer Guava and Jackson are forced |

**Release build on the emulator** (an emulator says little about a phone, so these numbers only show that nothing is badly wrong): 28.9 MB for all processors; first picture after 248 ms and first screen with its data after 680 ms (medians of 20 cold starts); 166 MB of memory with the WebView; in 60 seconds with the screen off about 0.7 s of processor time, no wake lock held by the app, no alarm and no location request.
