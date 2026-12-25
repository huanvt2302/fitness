# Feature Specification: Beta Readiness

**Created**: 2026-12-25

**Status**: Approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed line by line.

**Feature ID**: F15 (completion) and the exit of Phase 5

**Input**: The owner's instruction, the [shared Phase 5 design](../phase-5-design.md) and F15 in the [feature catalog](../../docs/FEATURE_CATALOG.md).

## Objective

A person can take all their data with them, bring it back, and delete it. The app is usable for more people and on more phones, fails without surprises, and has everything prepared that a private beta through Google Play needs from the code and the documents.

The design is authoritative for types, rules, numbers, texts and decisions B1 to B20, D8 and D9.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Save everything as a file (Priority: P1)

**Why this priority**: There is no backup. Without this, a lost phone means a lost history.

**Independent Test**: Fill an account with invented records of every kind, save a file in airplane mode, and open it on a computer.

**Acceptance Scenarios**:

1. **Given** records of every kind and airplane mode, **When** a file is saved without the social part, **Then** it holds every activity, set, route, plan, goal, habit and step day, and other programs open the CSV and GPX files.
2. **Given** a connection and the social part chosen, **When** the file is saved, **Then** it holds the profile, people, own posts with pictures, own comments, reactions, hidden posts and reports, and no words by other people.
3. **Given** the connection ends in the middle, **When** the preparation ends, **Then** no social data is in the file, and the screen says so before saving.
4. **Given** Android's save dialog, **When** the person closes it, **Then** nothing is saved, no error appears, and they can choose again.
5. **Given** too little space at the chosen place, **When** saving fails, **Then** no broken file stays there, and another place can be chosen.
6. **Given** an open run, **When** a file is saved, **Then** the run goes on, and the screen says that it is not in the file.
7. **Given** any screen of the export, **Then** it says that the file is not protected, before the file is saved.

### User Story 2 - Restore on this or another phone (Priority: P1)

**Independent Test**: Save, delete all records, restore, save again, and compare both files.

**Acceptance Scenarios**:

1. **Given** an empty phone, **When** a file is restored, **Then** lists, totals, records, streaks, goals and routes are the same as before.
2. **Given** the same file again, **Then** the preview says that everything is there already.
3. **Given** a phone with other records, **When** a file is restored, **Then** none of them changes, and an activity recorded twice counts once if one of the two is imported.
4. **Given** a damaged, changed, foreign or newer file, **Then** nothing is written, and the text names the reason.
5. **Given** the app is stopped in the middle of restoring, **Then** at the next start either all or nothing is there.
6. **Given** an open activity, **Then** restoring is refused with the reason, and nothing is lost.
7. **Given** a file from another account, **Then** the person is warned before anything is added.
8. **Given** restored plans with reminders, **Then** the next reminder is planned without opening the plan.
9. **Given** restored workouts from Health Connect on a new phone, **When** Health Connect is connected again and does not know them, **Then** they stay.

### User Story 3 - See and delete (Priority: P1)

**Acceptance Scenarios**:

1. **Given** any state of the connection, **When** "Your data" opens, **Then** every kind of data is listed with its place, and every number that is on the phone.
2. **Given** all records are deleted after confirming, **Then** lists are empty, no reminder comes, Health Connect does not import again by itself, and posts and friends are unchanged.
3. **Given** a person has never saved a file, **Then** the screen says what would be lost.

### User Story 4 - Use the app with other abilities (Priority: P1)

**Acceptance Scenarios**:

1. **Given** TalkBack, **When** the 8 journeys of the [device protocol](device-protocol.md) are done, **Then** each can be finished without looking.
2. **Given** text at 200% and a width of 320 dp, **Then** every control on every screen can be read and reached without scrolling sideways, in both languages.
3. **Given** either theme, **Then** all text and controls reach the contrast in the design.

### User Story 5 - Problems without surprises (Priority: P2)

**Acceptance Scenarios**:

1. **Given** the app stopped by a fault, **When** it starts again, **Then** it says so once, and the person can read what was written down.
2. **Given** a fault while a message with private words was handled, **Then** none of these words is in the entry.
3. **Given** one screen fails, **Then** the others can still be opened, and a run goes on.
4. **Given** any error that Rust or the server can name, **Then** a text exists in both languages.
5. **Given** an old WebView, **Then** a text says which app to update.

### User Story 6 - Delete an account without the app (Priority: P1)

**Why this priority**: Google Play demands it.

**Acceptance Scenarios**:

1. **Given** no sign-in, **When** the page opens in any browser without scripts, **Then** it says in both languages how to ask, what is deleted, what is kept and for how long.
2. **Given** a request by email and a confirmed reply, **When** the operator runs the two commands, **Then** the result is the same as deleting in the app.
3. **Given** a visit, **Then** the API stores and logs nothing about the visitor.
4. **Given** the policy is still a draft, **Then** its address answers 404.

### Edge Cases

- Two taps on "Prepare the file". The second is refused, and the first goes on.
- Sign-out while a file is being prepared. The work stops and its files are deleted.
- A person without a profile or without any record. A file can still be saved.
- A name with emoji, a note with quotes and line breaks, a title that begins with `=`.
- A run whose route was deleted. It is restored without a route and still says "deleted".
- An own exercise that is archived, and used by old workouts.
- The clock of the phone was wrong when a record was made, or is wrong while restoring. The record is saved and restored with the time it has.
- A title from another app holds a tab. It becomes a space in the file, and the file can be restored.
- The language is changed on the export screen while the file is being prepared.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: People MUST be able to save all their data as open files through Android's own dialog, without a permission.
- **FR-002**: The part with fitness data MUST work without a connection. The state of the social part MUST be shown before saving.
- **FR-003**: Saving MUST count as done only after the written file was read again without a fault.
- **FR-019**: Before a file is called ready, it MUST pass the same check as a restore. A record that fails MUST be left out and counted on the screen.
- **FR-020**: Restored workouts from Health Connect MUST NOT be deleted because Health Connect does not know them.
- **FR-004**: The app MUST NOT offer to send the file, and MUST offer only places on or connected to the phone (B3).
- **FR-005**: A restore MUST show what will be added before writing, and MUST write everything or nothing.
- **FR-006**: A restore MUST NOT change or replace a record on the phone, and repeating it MUST add nothing.
- **FR-007**: A file MUST be treated as untrusted: no name in it becomes a path, and sizes, numbers, texts and references are checked first.
- **FR-008**: Social data MUST NOT be sent back to the server by a restore.
- **FR-009**: One screen MUST list every kind of data with its place and its controls, also offline.
- **FR-010**: People MUST be able to delete all fitness records of their account on this phone after a confirmation in words.
- **FR-011**: The API MUST give a person their own comments, reactions, hidden posts, reports and account times, and nothing about others that they cannot see.
- **FR-012**: The API MUST serve a page for deleting an account and one for the policy, without form, script or cookie.
- **FR-018**: Settings MUST link to the policy in a build that was given its address, and MUST NOT show the link otherwise.
- **FR-013**: The operator MUST be able to delete an account after a request by email, with the same effect as in the app.
- **FR-014**: Faults MUST be written down on the phone only, without message texts, and be readable and deletable by the person.
- **FR-015**: Every pair of field and reason MUST have a text in English and Vietnamese, checked by a test.
- **FR-016**: The build for release MUST fail when its permissions, exported parts or known vulnerabilities differ from what is written down.
- **FR-017**: Every change of the API MUST keep the installed Phase 1 app working.

### Non-Functional Requirements

- **NFR-001**: No dependency, permission, account or cost is added.
- **NFR-002**: No fitness value, name, text or file name appears in a log.
- **NFR-003**: The accessibility rules in the design hold on every screen.
- **NFR-004**: Start, memory, size and background use are measured and compared with the proposed limits.
- **NFR-005**: A version of Android or a phone is called supported only after a test on it.

### Key Entities

- **Saved file**: a ZIP with a manifest, fitness data and, if chosen, social data.
- **Preview**: what a file holds and what of it is missing on the phone.
- **Problem**: time, version, source and place in the code of a fault.

## Success Criteria *(mandatory)*

- **SC-001**: Saving, deleting and restoring gives the same data for one record of every kind and for the large history of the design.
- **SC-002**: None of the damaged files in the design (Q3) changes the database.
- **SC-003**: No permission, and no request to another service, was added to the app.
- **SC-004**: Every route of the interface passes the accessibility test, and the hand tests have a result or are named as open.
- **SC-005**: Every item that Google Play asks for has a prepared answer that agrees with PRIVACY_MODEL and with the code.
- **SC-006**: The rehearsals for phone and server were run with invented data, with their results written down.

## Assumptions and exclusions

- Out: automatic or encrypted backup, scheduled saving, import from other apps, a web version, remote crash reports, a form for deletion on the web, publishing.
- The rest of F15 exists since Phases 1 and 3.
- Phase 5 as built does not mean that a beta may begin. That needs the points under ["Only the owner can do"](../phase-5-design.md#only-the-owner-can-do).
