# Validation: UI Redesign

**PASS** was run and seen to work. **NOT RUN** gives the reason. "Emulator" is Android 17 (API 37), WebView 145, with invented data and the local development services, 2026-12-26.

## Automated checks

551 Rust tests and 476 interface tests passed, with formatting, Clippy, `cargo deny`, ESLint, the type check, the build and `pnpm audit`. The only changes in tests are the setup, which now ends animations at once because jsdom has none, and more color pairs. No Rust, API, command or dependency changed. Of the Android plugin only the colors of the widget did; the widget itself was not looked at again.

## On the emulator

| Scenario | Result |
|---|---|
| Tabs, progress, goals, plan, gym, run, feed, post, compose, friends, group, coach, settings in the light theme | PASS |
| Training tab, sheet, gym, feed and compose in the dark theme | PASS. The other screens use the same tokens but were not looked at |
| 320 dp with 200% text: 51 screens in Vietnamese and 33 in English, measured by a script | PASS: nothing wider than the display, no control below 48 dp. Not reached by the script: finishing forms, a stranger's profile, events, challenges, the coach's proposal and review |
| Photo chosen, post published, notice above the navigation | PASS |
| Run recorded with invented positions, run bar on another tab, saved | PASS |
| Sheet: small pull stays, long pull closes, back closes | PASS |
| "Remove animations" | PASS when the app starts afterwards. An app that is already open keeps moving until its next start |
| TalkBack | NOT RUN by ear. The automated test of names, roles and focus passes on every route |
| Real phone | NOT RUN, because installing needs the owner's yes |

## Found and corrected

- Shadows with a blur of 16 px or more left old parts of the picture on the training tab. The shadow is smaller now. Whether real phones have this fault is unknown.
- A notice on a screen without navigation lay under the gesture bar.
- With an open workout two highlighted cards stood on one screen.
