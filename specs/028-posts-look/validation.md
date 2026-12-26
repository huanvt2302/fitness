# Validation: A Calmer Look for Posts

2026-12-26, version 0.12.0, this Mac (Apple silicon).

| Check | Result |
|---|---|
| Rust: formatting, domain check, clippy, cargo deny, generated types | Passed |
| Rust tests | 573 passed, 0 failed |
| Interface: types, lint, build, audit | Passed |
| Interface tests | 512 passed, 0 failed |

Eleven tests used the old list of audiences. They now use the sheet and check the same rules: the narrowest start, one request, the right group.

## Emulator, Android 17, with two invented people on the local server

- A photo was chosen, removed and chosen again; the words stayed. Two posts for friends were published, and the friend saw them, reacted and commented.
- Composer, sheet, feed, post with comments and editing were looked at in light and dark; feed and composer also at 320 px with text at 200 %, without sideways scrolling.
- Found and fixed: a new post showed its full date, because the clock of the server was a little ahead; the bar with "Publish" lay on the line for gestures.

## Not tried

- TalkBack, the camera in the new layout, a group in the sheet on the emulator (covered by tests).

## Installation

2026-12-26, at the owner's request: version 0.12.0 (12000), with the features of 027 and 028, over 0.11.0 on the owner's phone at 18:20 (UTC+7). The server needed no update. The app was not opened or tested there by the developer.
