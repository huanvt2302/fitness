# Validation: For Women and Men, and Simpler Screens

Run on 2026-12-26 with version 0.11.0.

| Check | Result |
|---|---|
| Rust: formatting, domain check, clippy, cargo deny | Passed |
| Rust tests | 571 passed, 0 failed, 5 ignored |
| Interface: types, lint, build, audit | Passed. The build notes that one file is large |
| Interface tests | 509 passed. Tests that open a moved screen now go to its new place |
| Pictures | All 40 of the woman looked at for body, technique and the same person. None had to be redone |
| Emulator, Android 17 | Choosing female and male changes the pictures. Plan, progress, settings, privacy and account open. Light and dark |
| Emulator, 320 px with text at 200 % | 11 changed screens: nothing cut off, no target under 48 dp |

Found on the way: the choice first appeared in the list of values for the AI, although it is never sent. It is left out now, and a test covers it.

Not tried: a phone, TalkBack. Not reviewed: the pictures by a trainer.
