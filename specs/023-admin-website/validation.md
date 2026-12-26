# Validation: Administration Website

2026-12-26, on the development Mac, version 0.8.1.

| Check | Result |
|---|---|
| All checks of `scripts/check-all.sh` | Passed: 552 Rust tests, 479 interface tests |
| Access matrix | The three files answer 200 to everyone, the `/admin/ai` routes 404 to everyone but administrators, as before |
| Page in a browser with Google's real script | The button shows. The first policy blocked its styles and logo, which was corrected |
| Whole flow in a browser, with invented people, an invented AI service and a stand-in for Google's script | Not an administrator: refused. Wrong key: named. Models, saving, testing, signing out: work |
| 320 px wide, dark | Nothing wider than the screen, no control below 48 px |
| Log of the API | No key |

Not tried: signing in with a real Google account, which needs the address of the server in Google Cloud; a screen reader; Firefox and Safari; the app on a phone or emulator after the removal, beyond its automated tests.
