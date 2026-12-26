# Validation: AI Coaching

Meaning: **PASS** was run and seen to work. **PARTLY** names what is missing. **NOT RUN** gives the reason. "Emulator" is Android 17 (API 37) with invented data, the local development services and an **invented AI service on this computer**. No request was ever sent to Google, Anthropic or OpenAI, because that needs a key of the owner. How good real plans and reviews are is therefore unknown.

## Automated checks, 2026-12-26

551 Rust tests and 476 interface tests passed, with formatting, Clippy without warnings, `cargo deny`, ESLint, the type check, the interface build and `pnpm audit`. No Kotlin changed, so the plugin tests were not repeated.

The first full run found a fault from Phase 1 that has nothing to do with the coach: the hour before a sign-in user is erased could end up to half a second early, because the age of the job was rounded. The age is now rounded down, and the test always covers this case.

## On the emulator

| Scenario | Result |
|---|---|
| An existing database opens after migration 0009 | PASS |
| `grant-admin` shows "AI administration"; without it the row is missing | PASS |
| A wrong key says so; the list of models loads; saving; the test answers | PASS with the forms of Google and Anthropic. OpenAI and compatible services: automated tests only |
| Changing the service without a key is refused | PASS |
| After a change of the service the phone asks for a new agreement and sends nothing before | PASS. The screen still said that the old service gets every workout. This is corrected and tested |
| Form with 66,5 kg and 171 cm, proposal, saving for 4 and 8 weeks, plan in the calendar | PASS. The request held only the values of the form, the language and the list of exercises |
| An answer with 99 repetitions and an unknown exercise | PASS: 30 repetitions, the exercise left out |
| A workout of the plan is finished, and the review comes by itself, once | PASS. The private note of the workout was not in the request |
| "Use these targets", and a proposal of 500 kg | PASS: limited to 5% more. The trial showed 65.625 kg, which nobody can load, so the limit is now rounded down to 0.5 kg |
| No connection: a text says so, the form keeps what was typed, and asking again works | PASS |
| End the plan, stop sending | PASS. Workouts and reviews stay |
| Vietnamese and English | PASS. The Vietnamese wording was not reviewed by the owner |
| Text at 200% | PASS for the coach and the form: nothing is cut off at the side. The administration was not looked at this way |
| Search of the server's and the phone's log for values and key | PASS: nothing found |
| Export and restore with a plan and reviews | PARTLY: automated tests only |

## Not run

| What | Why |
|---|---|
| A real AI service: quality, time and cost of answers | Needs the owner's key |
| A real phone | Needs the owner's approval to install |
| TalkBack | Not done for any phase. T005 and T006 stay open for this reason |
| Production server with `AI_SECRET` | Not deployed |
| How long a person needs for a plan (SC-001) | The trial was driven by a script. The form has nine entries, and a real service may take up to 75 seconds |
