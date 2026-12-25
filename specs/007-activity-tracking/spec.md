# Feature Specification: Activity Tracking

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `003-phase-2-personal-fitness`, shared by all Phase 2 features

**Created**: 2026-12-25

**Feature ID**: F08 (Manual Activity Tracking)

**Input**: "hãy implement các phase còn lại", and the [shared Phase 2 design](../phase-2-design.md). The design takes precedence over this file.

## Objective

Let a person record any workout on the phone, by a timer or afterwards, and correct or delete it. The other Phase 2 features read these records.

## User Scenarios & Testing *(mandatory)*

An is the signed-in person.

### User Story 1 - Add a past activity (Priority: P1)

**Why this priority**: The simplest record, and the base of every total.

**Independent Test**: Add a walk in airplane mode, stop the app by force and open it again.

**Acceptance Scenarios**:

1. **Given** the Activity tab, **When** An adds a walk with date, time, minutes and no distance, **Then** it is in the list, and its distance reads "Not available", not 0.
2. **Given** the form, **When** An enters 0 minutes or a start tomorrow, **Then** the field explains the problem, the text stays, and nothing is saved.
3. **Given** a planned workout of today without a record, **When** An chooses "Add a record" in its "More" menu and saves, **Then** the plan shows it as done.

### User Story 2 - Record with a timer (Priority: P1)

**Why this priority**: Most workouts are recorded while they happen.

**Independent Test**: Start, pause, resume and finish, and compare with a clock.

**Acceptance Scenarios**:

1. **Given** nothing is open, **When** An starts a timer, pauses it for 5 minutes and finishes, **Then** the pause is not in the active time but is in the time from start to end.
2. **Given** a running timer, **When** the app is stopped by force for 10 minutes, **Then** the timer shows these 10 minutes when the app opens again.
3. **Given** a running timer, **When** the phone restarts, **Then** the timer goes on by the clock of the phone, and the app asks An to check the time before saving. This also holds when the timer began 5 minutes after one start of the phone and the app opens 10 minutes after the next.
4. **Given** a running timer, **When** the clock of the phone is set forward by 2 hours, **Then** the measured time does not jump, and the app asks An to check it.
5. **Given** an open timer, gym workout or run, **When** An starts another, **Then** the app refuses and says what to do.
6. **Given** a timer that was forgotten for 3 days, **When** An finishes it, **Then** the app asks for the real time and saves with it.

### User Story 3 - Look at, change and delete a record (Priority: P2)

**Why this priority**: Mistakes would make every total wrong.

**Independent Test**: Change the minutes of a record and compare the week.

**Acceptance Scenarios**:

1. **Given** a manual or timer record, **When** An changes any value, **Then** list and totals follow.
2. **Given** a GPS run, **When** An opens it for changing, **Then** only title and notes can be changed.
3. **Given** an imported activity, **When** An opens it, **Then** only notes can be changed, and the app says where to delete it. From Phase 3 on it can be deleted here ([012](../012-health-connect/spec.md), US2 scenario 6).
4. **Given** a manual record that replaced an imported one, **When** An deletes it, **Then** the imported one counts again.
5. **Given** more than 50 records, **When** An scrolls to the end, **Then** older ones follow without gaps or repeats.
6. **Given** a record made in another time zone, or on the other side of a change to summer time, **When** An changes only its title, **Then** its date and time stay the same. **When** An adds a record for a date before that change, **Then** it is on that date.
7. **Given** a run whose end is more than 48 hours after its start, **When** An changes its title, **Then** it is saved.
8. **Given** two overlapping records made in FitnessCircle, **Then** both count.

### Edge Cases

- The app ends between saving and its answer: after opening, the record exists once or not at all.
- The timer runs past midnight or a change to summer time: the record belongs to the day it began.
- Storage is full: the app says so, keeps the typed text, and the timer goes on.
- "Discard" asks first. The back gesture never ends a timer.
- The person signs out: the timer stays and goes on at the next sign-in of the same account.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: People MUST be able to add an activity with type, date, time and active time, and optionally title, distance and notes.
- **FR-002**: People MUST be able to start, pause, resume, finish and discard a timer. Its state MUST be saved at each step.
- **FR-003**: A timer MUST survive the end of the process and a restart of the phone, by the stopwatch rules of the design. An uncertain time MUST be shown as such.
- **FR-004**: At most one run, timer or gym workout MUST be open.
- **FR-005**: A missing value MUST be shown as not available and never as zero.
- **FR-006**: What can be changed MUST follow `EditScope`. Measured and imported values MUST NOT be changed.
- **FR-007**: Deleting MUST ask first and MUST NOT be offered for imported activities. From Phase 3 on it is offered for these too (012 FR-008).
- **FR-008**: A record that overlaps an imported copy MUST be counted once.
- **FR-009**: Nothing in this feature MUST need a connection, a photo or a place, and finishing MUST NOT offer publishing.
- **FR-010**: The Activity tab MUST follow the design and MUST NOT contain test records or the invalid-record button.

### Non-Functional Requirements

- **NFR-001**: Everything MUST work in airplane mode, and nothing of this feature MUST be sent to a server.
- **NFR-002**: All texts MUST exist in English and simple Vietnamese, in light and dark themes.
- **NFR-003**: Screens MUST work at 320 dp width, 200% text and with TalkBack, with touch targets of at least 48 dp. Days of the month view may be narrower.
- **NFR-004**: Titles, notes, names and values MUST NOT appear in logs. Tests MUST use invented records.

## Success Criteria *(mandatory)*

- **SC-001**: All scenarios pass in airplane mode.
- **SC-002**: In 20 forced stops at random moments no saved record or timer is lost.
- **SC-003**: Pausing and restarting never changes the active time by more than 1 second while the clocks agree.

## Assumptions

- The person is signed in. A connection is needed only for the first sign-in.
- Numbers, limits and tables are those of the design.

## Out of Scope

Matching a record with a plan by itself, GPS recording (F12), sharing a summary, Health Connect controls (F10).
