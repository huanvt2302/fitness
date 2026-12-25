# Validation: sign-in, session and profile

**Date**: 2026-12-25, 16:40 to 17:50 (+07). **Result**: 44 acceptance scenarios: 34 PASS, 0 PARTLY, 0 FAIL, 10 NOT RUN.

- App: debug build of the working tree, on the emulator with Android 17 (API 37), 1080 x 2400. English unless stated.
- Server: a local copy of the API with the sign-in service, database and storage of `services/dev`. Google was replaced by the debug stand-in, which reads an invented token from a file.
- People, all invented: An and Binh (both used in the app), Dũng (friend) and Chi (unrelated), who acted through the API.
- Offline means airplane mode with the connection to the local API cut. Lost answers and server errors came from a small proxy in front of the API.
- **API** in a row means that the scenario was checked with requests or the database, not on a screen.
- PASS means that it was run on this day. An empty "How" means on the app's screens, exactly as the scenario describes it. PARTLY names what is missing. Never run here: TalkBack. A real phone and real Google were used only as the next section says.

## On a real phone

Later on 2026-12-25, the app from `scripts/build-android.sh`, signed with a debug key, was installed on an OPPO Find X8 with Android 17 as an update over Phase 0, against the production server. It started without a crash in the one start that was watched. The owner signed in with a real Google account and reached the new-profile screen. This proves US1 scenario 2 and the sign-in part of E1. Every other result in this file comes from the emulator.

## US1 Sign in with Google

| # | Result | How |
|---|---|---|
| 1 | PASS | One button, no fields |
| 2 | PASS | New person reached the new-profile screen. Also with real Google on a real phone |
| 3 | PASS | An and Binh signed in again and saw the signed-in screens |
| 4 | PASS | Stand-in only: no token file counts as a closed sheet. Screen unchanged, no error |
| 5 | NOT RUN | Needs a phone without Google |
| 6 | PASS | Offline text, button stays |
| 7 | PASS | 5 quick taps, one session |
| 8 | PASS | Damaged token: "Google sign-in did not work. Try again." |
| 9 | NOT RUN |  |
| 10 | NOT RUN |  |
| 11 | PASS | After the account deletion: "This account is being deleted." |

## US2 Stay signed in

| # | Result | How |
|---|---|---|
| 1 | PASS | Repeated forced stops |
| 2 | PASS | Offline start, test record saved and listed |
| 3 | NOT RUN |  |
| 4 | PASS | Session deleted at the sign-in service: welcome screen with the reason, social copies gone, fitness database and waiting post kept |
| 5 | PASS | Sign-in service unreachable: stayed signed in with the saved feed |
| 6 | PASS | API answered 401 during a run. Recording went on (0:10 to 0:37, 8 to 20 points) and was saved to Binh |
| 7 | PASS | An was refused with the reason, Binh could sign in and finish |
| 8 | PASS | Same account: post sent once. Other account: draft deleted, nothing published |

## US3 Create a profile as an adult

| # | Result | How |
|---|---|---|
| 1 | PASS | Profile created |
| 2 | PASS | The field names the problem and values stay. The text above the form told people to refresh; corrected, see below |
| 3 | PASS | 2008-12-26 refused, no request |
| 4 | PASS | 2008-12-25 accepted |
| 5 | PASS | Captured request: `adultConfirmed`, no birth date |
| 6 | PASS | Terms marked, no request |
| 7 | PASS | Answer dropped, form sent again, one profile |
| 8 | PASS | Forced stop, form again |
| 9 | PASS | "Use another account" asks and signs out |
| 10 | NOT RUN | The form was seen offline only after the server had said that the profile is missing |

## US4 Keep each account's records apart

| # | Result | How |
|---|---|---|
| 1 | NOT RUN | Needs records of a Phase 0 build |
| 2 | PASS | Binh: "No records yet" |
| 3 | PASS | Binh saw none of An's records on the Activity screen |
| 4 | PASS | An's run and record were back |
| 5 | NOT RUN |  |
| 6 | PASS | Interface closed during a run, recording went on, saved to the same account |
| 7 | NOT RUN |  |

## US5 Sign out

| # | Result | How |
|---|---|---|
| 1 | PASS | Dialog names one unsent post, what is deleted and what stays |
| 2 | PASS | Session at the service: 1 before, 0 after |
| 3 | PASS | Same cleaning without a connection |
| 4 | PASS | "A run is not finished", nothing changed |
| 5 | PASS | Back, then a new start: welcome screen |
| 6 | NOT RUN |  |
| 7 | NOT RUN | Needs real Google |
| 8 | PASS | The planned alarm was cancelled |

## End-to-end scenarios

| # | Result | How |
|---|---|---|
| E1 Register and sign in | PASS with the Google stand-in | US1 and US3 above. With real Google only the sign-in was run, not the registration |
| E14 Log out, caches cleared | PASS | After sign-out the app folder had no session, draft, picture, caption, name or token. What remained: the fitness database, `settings.json`, an empty alarm list and WebView counters |

## Phase 0 while signed in

- Test run: start, pause, resume, closed interface and finish offline worked, 351 m saved.
- Reminder: there is no screen for schedules yet, so an invented row was written to An's database. The alarm was set at the next start and arrived on time with the interface closed and airplane mode on. The text named no plan details.

## Defects

1. Corrected: with a username in use, the text above the form said "This changed in the meantime. Refresh and try again." It now says "Check the highlighted information." Test in `auth.test.ts`, checked in the app.
2. Corrected: after leaving the app with Back and opening it again in the same process, Back closed the app from every inner screen. Tauri listens for Back only in the first activity. Test in `BackTest.kt`, failed before and passed 3 times after, and 3 rounds by hand passed.
3. Open, small: with the keyboard open, text can run under the clock at the top of the screen.

## Logs

The full Android log (no crash, no "not responding") and the log of the API copy were searched for tokens, email addresses, names, usernames, birth dates, captions, comments, signed links and positions. The only finds were in lines of `adbd`, which records the typing commands of this test. The search does not prove that nothing else was logged.

## Not run

Everything marked above, TalkBack, 20 counted forced restarts, the records of a Phase 0 installation after an update, everything on a real phone after the new-profile screen opens, and the success criteria that need them.
