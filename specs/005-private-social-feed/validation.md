# Validation: the private feed

**Date**: 2026-12-25, 16:40 to 17:50 (+07). **Result**: 50 acceptance scenarios: 37 PASS, 6 PARTLY, 0 FAIL, 7 NOT RUN.

- App: debug build of the working tree, on the emulator with Android 17 (API 37), 1080 x 2400. English unless stated.
- Server: a local copy of the API with the sign-in service, database and storage of `services/dev`. Google was replaced by the debug stand-in, which reads an invented token from a file.
- People, all invented: An and Binh (both used in the app), Dũng (friend) and Chi (unrelated), who acted through the API.
- Offline means airplane mode with the connection to the local API cut. Lost answers and server errors came from a small proxy in front of the API.
- **API** in a row means that the scenario was checked with requests or the database, not on a screen.
- PASS means that it was run on this day. An empty "How" means on the app's screens, exactly as the scenario describes it. PARTLY names what is missing. Never run here: a real phone, real Google sign-in and TalkBack.

## US1 Read the private feed

| # | Result | How |
|---|---|---|
| 1 | PASS | Binh in the app |
| 2 | PASS | API as Dũng |
| 3 | PASS |  |
| 4 | PASS | 45 posts written to the database, one new post between pages |
| 5 | PASS | Block, removed friendship and deletion: gone at the next tap or refresh. A tap on a reaction said "This post is not available." |
| 6 | PASS |  |
| 7 | NOT RUN |  |

## US2 Respond to a post

| # | Result | How |
|---|---|---|
| 1 | PASS | 10 quick taps, one request |
| 2 | PASS |  |
| 3 | PASS | 10 taps on "Send", one comment |
| 4 | PARTLY | Empty comment. Longer than 500 characters was not tried |
| 5 | PASS | Answer dropped, sent again, one comment |
| 6 | PASS | Both deleted in the app. Dũng 403, Chi 404 (API) |
| 7 | PASS | API: count and list without the blocked person |
| 8 | PASS | API: 404 |
| 9 | PASS | API: 204, comment gone |

## US3 Report a person, post or comment

| # | Result | How |
|---|---|---|
| 1 | PASS | All three kinds sent in the app |
| 2 | PASS | Same confirmation, one report |
| 3 | PASS |  |
| 4 | NOT RUN |  |
| 5 | NOT RUN |  |
| 6 | PASS | Reason and details kept |
| 7 | PASS | API: 204 for a blocking and for an unknown person |
| 8 | PARTLY | A dismissed report was open again (API) |
| 9 | PARTLY | Not offered in the app. The refusal by the server was not tried |

## US4 Handle reports on the server

| # | Result | How |
|---|---|---|
| 1 | PASS | Reporter is not named |
| 2 | PASS | Post and comment: 404 or absent for everyone. Only one report was open for each |
| 3 | PASS |  |
| 4 | PASS | Closed, unknown ID and unknown action: reason and exit status 1 |
| 5 | PARTLY | The list says "no longer available". Dismissing it was not tried |
| 6 | NOT RUN |  |
| 7 | PASS | Name is the username, picture and bio gone |
| 8 | PASS | 200 at once, 403 after 62 seconds |

## US5 Read the last feed without a connection

| # | Result | How |
|---|---|---|
| 1 | PASS |  |
| 2 | PASS | The sign for a missing picture appears after about 7 seconds |
| 3 | PASS |  |
| 4 | PASS | All four actions |
| 5 | PASS |  |
| 6 | NOT RUN |  |
| 7 | PASS |  |

## US6 Hide a post

| # | Result | How |
|---|---|---|
| 1 | PASS |  |
| 2 | PASS |  |
| 3 | PASS | API |
| 4 | PARTLY | Not offered. The refusal by the server was not tried |
| 5 | PASS |  |

## US7 Read one person's posts

| # | Result | How |
|---|---|---|
| 1 | PARTLY | List seen, pages not |
| 2 | NOT RUN |  |
| 3 | PASS | API: 404 for a blocking person and for one being deleted |
| 4 | NOT RUN |  |
| 5 | PASS |  |

## End-to-end scenarios

| # | Result | How |
|---|---|---|
| E5 An authorized friend sees it | PASS | US1 as Binh |
| E6 An unrelated user cannot reach it | PASS | API as Chi |
| E13 Remove or block a friend | PASS | US1 scenario 5 |
| E14 Log out, caches cleared (feed part) | PASS | No post text or picture left in the app folder |

## Defects

1. Open, small: a message about an earlier action stays while the next one fails, see `../003-friend-system/validation.md`.

## Logs

The full Android log (no crash, no "not responding") and the log of the API copy were searched for tokens, email addresses, names, usernames, birth dates, captions, comments, signed links and positions. The only finds were in lines of `adbd`, which records the typing commands of this test. The search does not prove that nothing else was logged.

## Not run

TalkBack, a real phone and everything marked above. Screens were looked at in English and Vietnamese, light and dark, and at 320 dp with 200% text: no sideways scrolling and no cut text was seen. A forced stop while a comment is sent was not run.
