# Validation: private photos

**Date**: 2026-12-25, 16:40 to 17:50 (+07). **Result**: 45 acceptance scenarios: 39 PASS, 0 PARTLY, 0 FAIL, 6 NOT RUN.

- App: debug build of the working tree, on the emulator with Android 17 (API 37), 1080 x 2400. English unless stated.
- Server: a local copy of the API with the sign-in service, database and storage of `services/dev`. Google was replaced by the debug stand-in, which reads an invented token from a file.
- People, all invented: An and Binh (both used in the app), Dũng (friend) and Chi (unrelated), who acted through the API.
- Offline means airplane mode with the connection to the local API cut. Lost answers and server errors came from a small proxy in front of the API.
- **API** in a row means that the scenario was checked with requests or the database, not on a screen.
- PASS means that it was run on this day. An empty "How" means on the app's screens, exactly as the scenario describes it. PARTLY names what is missing. Never run here: a real phone, real Google sign-in and TalkBack.

## US1 Publish a picture to a chosen audience

| # | Result | How |
|---|---|---|
| 1 | PASS | Android's picker, no permission question, upright |
| 2 | PASS | "Only me" |
| 3 | PASS | Tried with close friends as the default |
| 4 | PASS | Published without a caption |
| 5 | PASS | Source had GPS and orientation data. The draft and the stored file had none |
| 6 | PASS |  |
| 7 | PASS |  |
| 8 | PASS | Caption kept |
| 9 | PASS | Screenshots at 320 dp and 200% |
| 10 | NOT RUN |  |
| 11 | PASS | Labels in both languages |

## US2 Only the chosen people see the picture

| # | Result | How |
|---|---|---|
| 1 | PASS | API as Binh, later in the app |
| 2 | PASS | API as Dũng: 404, same as a missing post |
| 3 | PASS | API: post and picture 404 |
| 4 | PASS | Blocked while looking: next view refused and not shown offline. The saved files stay in Binh's app folder until they are cleared |
| 5 | PASS | API: 403 after 61 seconds for a profile picture and after 62 for a post picture |
| 6 | PASS | `visibility` is null |
| 7 | PASS |  |
| 8 | PASS | Text and "Try again" after about 7 seconds. Until then the WebView shows its broken-picture sign |
| 9 | NOT RUN |  |

## US3 The post arrives once, despite a bad connection

| # | Result | How |
|---|---|---|
| 1 | PASS |  |
| 2 | PASS | Sent about 5 seconds after the connection returned |
| 3 | PASS | 3 forced stops offline and 5 during the transfer: one post each, no unused upload |
| 4 | PASS | 10 taps |
| 5 | PASS | Answer dropped by the proxy |
| 6 | PASS | Refusal (422) made by the proxy: reason, "Try again" and "Do not send"; one post after the retry |
| 7 | PASS |  |
| 8 | PASS | Asked for 20 seconds, waited 20 |
| 9 | NOT RUN | Needs 24 hours |
| 10 | PASS | Draft and picture gone, never sent |
| 11 | NOT RUN |  |
| 12 | NOT RUN | Needs 30 days |
| 13 | PASS | Same person: sent once. Other person: deleted first |

## US4 Change or delete a post

| # | Result | How |
|---|---|---|
| 1 | PASS |  |
| 2 | PASS | API: post and picture 404 for both friends |
| 3 | PASS | Caption empty on the server, picture stays |
| 4 | PASS |  |
| 5 | PASS | 404 at once; file and caption gone after about 40 seconds |
| 6 | PASS | API: 403 |
| 7 | PASS | Text kept, post still there |
| 8 | PASS | 4 quick taps |

## US5 Take a picture

| # | Result | How |
|---|---|---|
| 1 | PASS | Emulator camera, no permission question |
| 2 | PASS |  |
| 3 | NOT RUN | Needs a phone without a camera app |
| 4 | PASS | No original left in the app folder |

## Audiences

| Post | Author An | Close friend Binh | Friend Dũng | Stranger Chi |
|---|---|---|---|---|
| Only me | seen | 404 | 404 | 404 |
| Close friends | seen | seen | 404 | 404 |
| Friends | seen | seen | seen | 404 |

The app offers these three audiences. A selected group is not part of Phase 1, and the API refuses it.

## End-to-end scenarios

| # | Result | How |
|---|---|---|
| E4 Publish a private photo | PASS | US1, from the picker and from the camera |
| E5 An authorized friend sees it | PASS | Binh in the app |
| E6 An unrelated user cannot reach it | PASS | API as Chi: post, picture, feed and profile page |
| E13 Remove or block a friend | PASS | See `../003-friend-system/validation.md` |
| E14 Log out, caches cleared | PASS | See `../002-authentication/validation.md` |

## Defects

1. Open, small: the broken-picture sign in US2 scenario 8 during the first 7 seconds.
2. Corrected in 002: Back after the app was left and opened again.

## Logs

The full Android log (no crash, no "not responding") and the log of the API copy were searched for tokens, email addresses, names, usernames, birth dates, captions, comments, signed links and positions. The only finds were in lines of `adbd`, which records the typing commands of this test. The search does not prove that nothing else was logged.

## Not run

TalkBack, a real phone and everything marked above. Screens were looked at in English and Vietnamese, light and dark, and at 320 dp with 200% text: no sideways scrolling and no cut text was seen. Fewer than 20 forced stops were counted.
