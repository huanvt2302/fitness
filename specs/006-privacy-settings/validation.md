# Validation: settings, blocked people and deletion

**Date**: 2026-12-25, 16:40 to 17:50 (+07). **Result**: 45 acceptance scenarios: 33 PASS, 7 PARTLY, 0 FAIL, 5 NOT RUN. US6 scenarios 3 and 5 failed in this run and passed after a correction on the same day.

- App: debug build of the working tree, on the emulator with Android 17 (API 37), 1080 x 2400. English unless stated.
- Server: a local copy of the API with the sign-in service, database and storage of `services/dev`. Google was replaced by the debug stand-in, which reads an invented token from a file.
- People, all invented: An and Binh (both used in the app), Dũng (friend) and Chi (unrelated), who acted through the API.
- Offline means airplane mode with the connection to the local API cut. Lost answers and server errors came from a small proxy in front of the API.
- **API** in a row means that the scenario was checked with requests or the database, not on a screen.
- PASS means that it was run on this day. An empty "How" means on the app's screens, exactly as the scenario describes it. PARTLY names what is missing. Never run here: a real phone, real Google sign-in and TalkBack.

## US1 Choose who finds me and who sees new posts

| # | Result | How |
|---|---|---|
| 1 | PASS |  |
| 2 | PASS |  |
| 3 | PARTLY | Friends lists work. A code with search turned off was not tried |
| 4 | PASS |  |
| 5 | PASS |  |
| 6 | PASS |  |
| 7 | PASS | 7 quick taps on a slow connection |

## US2 Review and unblock people

| # | Result | How |
|---|---|---|
| 1 | PARTLY | One person listed. Pages were not tried |
| 2 | PASS |  |
| 3 | PASS |  |
| 4 | PASS |  |
| 5 | PASS | API: Binh's list was empty while An blocked Binh |
| 6 | PASS | The person stays on the list |
| 7 | NOT RUN | See US3 scenario 7 in `../003-friend-system/validation.md` |

## US3 Delete my account

| # | Result | How |
|---|---|---|
| 1 | PASS |  |
| 2 | PASS | Stand-in: "You closed the Google window. Nothing was deleted." |
| 3 | PASS |  |
| 4 | PASS |  |
| 5 | PARTLY | API as Binh: post, profile, search, feed and list. Comments and pictures were not checked one by one |
| 6 | PARTLY | Waiting times shortened by changing the job's dates: sign-in user gone, a day later the profile. The storage was not searched for files |
| 7 | NOT RUN |  |
| 8 | PASS |  |
| 9 | NOT RUN |  |
| 10 | PASS |  |
| 11 | NOT RUN |  |
| 12 | PARTLY | Answer dropped: explained, asked again at the next start, phone cleaned. A refusal was not tried |
| 13 | PARTLY | Accepted from the new-profile screen. Erasure of the sign-in user was not awaited |
| 14 | PASS |  |
| 15 | PASS | Reporter and details empty, report still there |

## US4 Delete what I have posted

| # | Result | How |
|---|---|---|
| 1 | PASS | Posts, comments and reactions: 0 in the database |
| 2 | PASS | Profile, friends and settings unchanged |
| 3 | NOT RUN |  |
| 4 | PASS | Second request without content |
| 5 | PASS | Answer dropped, then sent again |
| 6 | PASS |  |
| 7 | PASS | Held during the request, kept after a server error, cancelled after success |

## US5 Know what revoking can and cannot do

| # | Result | How |
|---|---|---|
| 1 | PASS |  |
| 2 | PASS |  |
| 3 | PASS | Vietnamese and English |

## US6 Choose language and theme

| # | Result | How |
|---|---|---|
| 1 | PASS | English phone. A Vietnamese phone was not tried |
| 2 | PARTLY | Failed at first: an open message kept the old language. Corrected and seen in the app. TalkBack's voice was not tried |
| 3 | PASS | Failed at first: the clock and signal signs of the phone stayed dark on the dark app. Corrected; `StatusBarTest` passes on the emulator |
| 4 | PASS | Forced stop, offline |
| 5 | PASS | Failed at first: the clock and signal signs did not follow until the next start. Corrected; `StatusBarTest` passes on the emulator |
| 6 | PASS |  |

## Defects

1. Corrected: after a change of theme in the app or the phone, the signs at the top of the screen kept their old color. Test in `StatusBarTest.kt`, 3 of 3 passed on the emulator.
2. Corrected: a message stayed in the old language after a change of language. Test in `settings.test.ts`.

## Logs

The full Android log (no crash, no "not responding") and the log of the API copy were searched for tokens, email addresses, names, usernames, birth dates, captions, comments, signed links and positions. The only finds were in lines of `adbd`, which records the typing commands of this test. The search does not prove that nothing else was logged.

## Also run

Rotation keeps typed text. Back closes a question before a screen. Screens were looked at in English and Vietnamese, light and dark, and at 320 dp with 200% text: no sideways scrolling and no cut text was seen.

## Not run

TalkBack, a real phone and everything marked above.
