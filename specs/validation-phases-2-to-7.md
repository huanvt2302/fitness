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
| Phase 6, 2026-12-26 | 512 passed | 438 passed | Build and lint passed; all plugin tests 75 passed, 1 skipped (as in Phase 3) |
| Phase 7, 2026-12-26 | 519 passed | 450 passed | Build and lint passed. No Kotlin changed, so the plugin tests were not repeated |

Each run also includes formatting, Clippy without warnings, the check that the domain has no outside effects, `cargo deny`, ESLint, the type check, the interface build and `pnpm audit`.

## Phase 2: personal fitness (007 to 011)

| Scenario | Result |
|---|---|
| Plan a gym workout, get the reminder, record it, see it in progress, in airplane mode | PASS on the emulator. The reminder came 2 to 3 minutes late, which is expected of inexact alarms |
| "Skip" and "Done" on the reminder | PARTLY: tested by automated tests, not tapped in the app |
| A weekly goal counts the workouts | PASS: "5 of 6 workouts", then "Reached" after another workout |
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

## Phase 6: groups, challenges, events, Journey, widget (015 to 019)

One person used the app; the others were invented accounts that called the local API directly. The numbers are those of the [design](phase-6-design.md#acceptance-for-the-phase).

| Scenario | Result |
|---|---|
| 1. Invitation, bell, joining. A declined invitation still looks open to the owner, and a second one reaches nobody | PASS |
| 2. A photo published to a group is seen by its members only there, not in the feed. A close friend outside the group gets 404 | PASS. The first try found a fault: the group did not show one's own new photo until it was opened again. It is fixed and has a test. An invitation made 31 days older in the database could still be accepted; that the hourly clearing removes such rows is tested automatically |
| 3. Sharing 3 workouts, recording a fourth: the group still sees 3 until sharing again | PASS. That the request holds one number and nothing else: automated test |
| 4. Answer to an event, own plan made from it, reading it without a connection, reminder | PASS. The reminder came 1.5 minutes late, which is expected of inexact alarms. The plan proposes "Gym" for every event, and the person chooses |
| 5. A block inside a group hides photos, numbers and answers both ways, and the owner sees all | PASS |
| 6. The owner deletes the account after reading which group ends. The member's photo becomes "Only me" | PASS |
| 7. The Phase 1 app beside the new API | PARTLY: the Phase 1 core signed in with three accounts and read profile, feed, own posts, single posts and all lists of people without an error. The Phase 1 screens were not opened |
| 8. The widget shows only the name of the app until a line is turned on, and again after signing out; light and dark | PASS. Lint found that its theme does not exist on Android 9, so the theme is removed |
| Journey: month, distance, first workout | PASS. Own old photos: automated tests |
| Text at 200% on a screen 320 dp wide: the 11 new screens | PASS |
| TalkBack, other launchers, Android 9, a group of real people | NOT RUN: need a person or devices |
| Sign-in protocol against the real sign-in service | PASS, local service |

Release build with these screens: 30.2 MB for all processors, and an App Bundle for Google Play of about 23 MB, both signed with a test key.

## Phase 7: year recap and training details (020)

| Scenario | Result |
|---|---|
| Both screens with the records of the earlier trials, in airplane mode | PASS. One difference was found and corrected: the fastest pace was cut to whole seconds here and rounded elsewhere |
| Years, months, New Year, a copy that counts once, missing distances, sets without a weight, a year that disappears | PASS in automated tests |
| 500 invented workouts over three years against a second calculation (SC-001) | PASS |
| 5,000 workouts, 50,000 sets, 20,000 kilometres (SC-002, limit 1 s) | PASS on the emulator, with a slower debug build: recap 67 ms from tap to text, training details 200 ms |
| Text at 200% on a screen 320 dp wide, English in light and Vietnamese in dark | PASS |
| TalkBack (SC-003) | NOT RUN: needs a person. Names, roles and tables are tested automatically |
| The log holds nothing of both screens | PASS |

One difference from the design: running pace by week is a list ("2 runs · 15 km · 5:40 /km") and not a table with four columns, which does not fit on a small screen with large text.

## Security model read against the code

Done on 2026-12-26 by Claude, who also wrote the code. It is not an independent review.

| Point | Result |
|---|---|
| Every server query that reads posts, pictures, comments, reactions, challenges, numbers, events, answers or notifications for a person | Holds. Each one uses `can_view_post`, `can_view_in_group` or `can_view_notification`, or reads only the person's own rows |
| One definition of who sees what | Holds. The functions are in the migrations, and `matrix.rs` covers every route |
| Tokens: only ES256, issuer and audience checked, fresh sign-in from `amr` | Holds |
| Page: only bundled scripts, no frames, no remote navigation, no raw HTML in the interface | Holds |
| HTTP client: no redirects, bundled root certificates, plain HTTP only for `localhost` in debug builds | Holds |
| Own log lines in Rust and Kotlin | Hold codes, counts and technical errors. Kotlin writes only error codes or names, and once the stack of a Keystore error |
| Keys or passwords in the repository | None found with a search for private keys and the usual forms of cloud and Google secrets |
| Settings of the production server, a rooted phone, attacks by an outside person | NOT CHECKED in this read |
