# Tasks: Beta Readiness

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [design](../phase-5-design.md)

Tests come before the code they cover and must fail first. `[P]` can run beside others whose dependencies are met. A task is ticked only after its tests have run and passed.

## Fixed first

- [ ] T001 Add types, commands, `FIELD_ERRORS`, REST types and migration 0007; generate `bindings.ts`
  - Accepted when: `export-types --check` passes, the workspace compiles with commands that answer `CAPABILITY_UNAVAILABLE`, and a database from 0006 with data opens.

## Core

- [ ] T002 [US1] Test, then build `archive/{format,write}.rs`: data, CSV, GPX, manifest, README
  - Depends on: T001. Covers: FR-001, FR-002, FR-019.
  - Accepted when: The files of an account with one record of every kind equal the kept example, titles that begin with `=` are safe, and an open activity is left out. Q11 is finished with T003.
- [ ] T003 [US2] Test, then build `archive/read.rs` and restoring
  - Depends on: T002. Covers: FR-005 to FR-007, FR-019, FR-020.
  - Accepted when: Q1 to Q3, Q11 and Q12 of the design pass, and a stop at each step leaves all or nothing.
- [ ] T004 [US1] Test, then build `archive/social.rs` against a stand-in for the API
  - Depends on: T001. Covers: FR-002, FR-008.
  - Accepted when: Pages, waiting after 429, a lost connection, an older server and cancelling behave as X5 and X6 say.
- [ ] T005 [US3] Test, then build overview, deletion and the one transfer at a time
  - Depends on: T001. Covers: FR-009, FR-010.
  - Accepted when: Q6 passes, every table is named, and sign-out during a preparation leaves no file.
- [ ] T006 [US5] Test, then build `problems.rs`, the panic hook and the check of error pairs
  - Depends on: T001. Covers: FR-014, FR-015.
  - Accepted when: Q7 holds for Rust, limits and age are kept, and an unknown pair stops a debug build.

## API

- [ ] T007 [P] [US1] Test, then build `GET /me/export`
  - Depends on: T001. Covers: FR-011, FR-017.
  - Accepted when: Q5 and Q9 pass and the matrix holds the route.
- [ ] T008 [P] [US6] Test, then build the pages and `CONTACT_EMAIL`
  - Depends on: T001. Covers: FR-012.
  - Accepted when: Headers, both languages, 404 without address and for the draft, and the search in the log pass.
- [ ] T009 [P] [US6] Test, then build `find-account` and `erase-account`
  - Depends on: T001. Covers: FR-013.
  - Accepted when: With `services/dev`, an invented account is found by its address in other upper and lower case, and erased like through the app; the log holds neither address nor name.

## Kotlin and shell

- [ ] T010 [P] [US1] Build `Transfer.kt`, `lastExit` and the handler for exceptions
  - Depends on: T001. Covers: FR-001, FR-003, FR-004, FR-007, FR-014.
  - Accepted when: `TransferTest` and `ProblemTest` pass on both emulators, and Lint passes.
- [ ] T011 Connect all commands in `apps/mobile/src-tauri`, with permission entries
  - Depends on: T003 to T006, T010.
  - Accepted when: Every command answers in the app and reminders are rebuilt after restoring and deleting.

## Screens

- [ ] T012 [P] [US1] [US2] [US3] Build the screens in `features/data`, texts, routes and the entry in Settings
  - Depends on: T001. Covers: FR-005, FR-009, FR-010, FR-018.
  - Accepted when: Tests cover every state in the design in both languages.
- [ ] T013 [P] [US5] Build the boundary for a failing screen, the listeners for errors, and the test for all error texts
  - Depends on: T001. Covers: FR-014, FR-015.
  - Accepted when: Q8 passes, and 6 errors in one start give 5 entries.
- [ ] T014 [US4] Write the accessibility test for every route and repair what it finds
  - Depends on: T012. Covers: NFR-003.
  - Accepted when: Every `Route` has an entry and passes, and the contrast test has all pairs.

## Release and checks

- [ ] T015 [P] Extend `build-android.sh`; add `check-android-libraries.sh`, the permission list and the CI step; raise Jackson; narrow `file_paths.xml`
  - Depends on: T001. Covers: FR-016.
  - Accepted when: An added permission, a debuggable build and an old Jackson each make it fail, and all instrumented tests pass with the new Jackson.
- [ ] T016 [P] Add `measure-app.sh` and the invented large history
  - Depends on: T011. Covers: NFR-004.
  - Accepted when: Two runs in a row differ by less than 20% in the median.
- [ ] T017 Run the checks on both emulators: text at 200%, 320 dp, touch size, old WebView, airplane mode, measurements
  - Depends on: T011 to T016. Covers: SC-003, SC-004, NFR-004.
  - Accepted when: Every point has a result in `validation.md`.
- [ ] T018 Run parts A and C of the [rehearsal](restore-rehearsal.md)
  - Depends on: T017. Covers: SC-001, SC-006.
- [ ] T019 Read SECURITY_MODEL row by row, compare the Play documents with the code, and update the documents named in the design
  - Depends on: T017. Covers: SC-005.

## Owner

- [ ] T020 **Owner**: contact address, countries, lawyer, answers to B3, D10 to D13
- [ ] T021 **Owner**: key, fingerprints and first signed release, with part B of the rehearsal
- [ ] T022 **Owner**: device protocol on real phones; Android 9 to 13
- [ ] T023 **Owner**: deploy the API; part D of the rehearsal on the server
- [ ] T024 **Owner**: Google Play account, declarations, video, closed test
