# Validation: friends and profiles

**Date**: 2026-12-25, 16:40 to 17:50 (+07). **Result**: 52 acceptance scenarios: 40 PASS, 4 PARTLY, 0 FAIL, 8 NOT RUN.

- App: debug build of the working tree, on the emulator with Android 17 (API 37), 1080 x 2400. English unless stated.
- Server: a local copy of the API with the sign-in service, database and storage of `services/dev`. Google was replaced by the debug stand-in, which reads an invented token from a file.
- People, all invented: An and Binh (both used in the app), Dũng (friend) and Chi (unrelated), who acted through the API.
- Offline means airplane mode with the connection to the local API cut. Lost answers and server errors came from a small proxy in front of the API.
- **API** in a row means that the scenario was checked with requests or the database, not on a screen.
- PASS means that it was run on this day. An empty "How" means on the app's screens, exactly as the scenario describes it. PARTLY names what is missing. Never run here: a real phone, real Google sign-in and TalkBack.

## US1 Find a person and ask to be friends

| # | Result | How |
|---|---|---|
| 1 | PASS | "@Bin" found Binh, own profile absent |
| 2 | PASS | Text about 3 characters |
| 3 | PASS | Search off, blocked and unknown give the same text. The person being deleted: API |
| 4 | PASS | "Request sent" and the other side's list |
| 5 | PASS | 10 quick taps, one request |
| 6 | PASS | Friends at once |
| 7 | PASS | Gone from both lists |

## US2 Answer requests and see friends

| # | Result | How |
|---|---|---|
| 1 | PASS | Both directions, one of them accepted in the app |
| 2 | PASS | Decline in the app; the sender still reads "Request sent" |
| 3 | PASS | Nothing new arrived |
| 4 | PASS | Friends at once |
| 5 | PASS | "This item is not available." and the list was read again |
| 6 | PASS | API: 404 |
| 7 | NOT RUN |  |
| 8 | PASS |  |
| 9 | NOT RUN | Needs 30 days |
| 10 | NOT RUN |  |

## US3 Remove or block someone

| # | Result | How |
|---|---|---|
| 1 | PASS | Asked first; Dũng lost profile details and posts at the next request |
| 2 | PASS | Friendship and close-friend mark gone |
| 3 | PASS | Search in the app as Binh. Profile, picture, posts and request: API, 404 |
| 4 | PASS | Listed with "Unblock". Binh's own list was empty (API) |
| 5 | PASS | No relationship, a new request was needed |
| 6 | PASS | Basic details only |
| 7 | NOT RUN | The API answers 404 when the blocked person blocks back, so this state was not reached |

## US4 View a person

| # | Result | How |
|---|---|---|
| 1 | PASS |  |
| 2 | PASS | Note that details and posts are only for friends |
| 3 | PASS |  |
| 4 | PASS | API: Binh's answer says `isCloseFriend: false` |
| 5 | PARTLY | API: 404, and absent from feed, list and search. Not looked at in the app |

## US5 Edit my profile

| # | Result | How |
|---|---|---|
| 1 | PASS |  |
| 2 | PASS | Bio is empty on the server |
| 3 | PASS | Empty name: marked, nothing changed. The two length limits were not tried |
| 4 | PASS | Saved copy with its time |
| 5 | PASS | Offline text, name kept |

## US6 Set my picture

| # | Result | How |
|---|---|---|
| 1 | PASS | 512 x 512, no metadata |
| 2 | PARTLY | New picture shown, deletion of the old file queued for one hour later and not awaited |
| 3 | PASS | First letter instead |
| 4 | PASS |  |
| 5 | PASS | Server error during saving: old picture stayed, second try worked |

## US7 Keep a close-friends list

| # | Result | How |
|---|---|---|
| 1 | PASS | List seen in the app |
| 2 | NOT RUN |  |
| 3 | PASS | API: 404 |
| 4 | PASS | Friends again after a block: mark is off |

## US8 Become friends with a code

| # | Result | How |
|---|---|---|
| 1 | PASS |  |
| 2 | PASS | Lower case and a space; the profile opened |
| 3 | PARTLY | Used, own and unknown codes give the same text. Expired, cancelled, blocked and deleted were not tried |
| 4 | NOT RUN |  |
| 5 | PASS | The 11th code was refused with the reason |
| 6 | NOT RUN |  |
| 7 | PASS | Asked first, no open code left in the database |
| 8 | NOT RUN |  |
| 9 | PARTLY | The same code opened the profile again. After the friendship ended: not tried |

## End-to-end scenarios

| # | Result | How |
|---|---|---|
| E2 Add a friend | PASS | US1 |
| E3 Accept the request | PASS | US2 |
| E13 Remove or block, and access ends | PASS | An blocked Binh while Binh looked at An's post. Binh's next tap answered "This post is not available", and after a new start nothing of An was shown, also offline. The API answered 404 for posts, profile and picture |

## Defects

1. Corrected: after accepting and then blocking someone, "You and ... are now friends." stayed on the screen. A new change now removes it. Test in `friends.test.ts`, checked in the app.
2. Open, small: other messages also stay until they are closed. "Your report was received" was still there, over the send button, while a second report failed offline.
3. Open, small: a chosen but unsaved profile picture is dropped without a word when the form's own "Save" is tapped.

## Logs

The full Android log (no crash, no "not responding") and the log of the API copy were searched for tokens, email addresses, names, usernames, birth dates, captions, comments, signed links and positions. The only finds were in lines of `adbd`, which records the typing commands of this test. The search does not prove that nothing else was logged.

## Not run

TalkBack, a real phone and everything marked above. Screens were looked at in English and Vietnamese, light and dark, and at 320 dp with 200% text: no sideways scrolling and no cut text was seen.
