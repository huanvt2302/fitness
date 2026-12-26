# Feature Specification: Gym Tracker

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `003-phase-2-personal-fitness`, shared by all Phase 2 features

**Created**: 2026-12-25

**Feature ID**: F09 (Gym Workout Tracker)

**Changed**: 2026-12-26 by [F32](../030-guided-workout/spec.md). The guided workout is the usual way to train, and a quick log writes one down afterwards. What this file describes is the detailed workout, which stays as a choice. FR-004 and FR-005 changed, and FR-011 was added.

**Input**: "hãy implement các phase còn lại", and the [shared Phase 2 design](../phase-2-design.md). The design takes precedence over this file.

## Objective

Let a person record sets quickly during a gym workout, without a connection, and see what they did last time.

## User Scenarios & Testing *(mandatory)*

An is the signed-in person.

### User Story 1 - Record sets (Priority: P1)

**Why this priority**: This is the reason to use the tracker.

**Independent Test**: Record two exercises with three sets each in airplane mode.

**Acceptance Scenarios**:

1. **Given** nothing is open, **When** An starts an empty workout, adds "Barbell squat" and saves 8 repetitions with 60 kg, **Then** the set is in the list and the next row suggests the same values.
2. **Given** a last workout with 60, 65 and 70 kg, **When** An has done one set today, **Then** the next row suggests the values of the second set of last time.
3. **Given** the weight field, **When** An types `62,5` or `62.5`, **Then** 62.5 kg is saved. **When** it stays empty, **Then** the set has no weight, not 0.
4. **Given** a wrong set, **When** An taps it, **Then** it can be changed or deleted, also after the workout is finished.
5. **Given** 0 or 1,001 repetitions, or more than 1,000 kg, **When** An saves, **Then** the field explains the range and nothing is saved.

### User Story 2 - Go on after an interruption (Priority: P1)

**Why this priority**: Phones end apps during a workout.

**Independent Test**: Stop the app by force after a set and open it again.

**Acceptance Scenarios**:

1. **Given** an open workout with sets, **When** the process ends or the phone restarts, **Then** all sets are there, the workout is still open and its time went on.
2. **Given** an open workout, **When** An opens the Activity tab, **Then** it is at the top with "Continue".
3. **Given** an exercise without sets, **When** An finishes, **Then** it is left out of the record.
4. **Given** an open workout, **When** An taps "Pause" and later "Resume", **Then** the time between does not count, and sets can still be saved.

### User Story 3 - Rest timer (Priority: P2)

**Why this priority**: Helpful, but sets can be recorded without it.

**Independent Test**: Save a set, lock the phone, and wait.

**Acceptance Scenarios**:

1. **Given** an exercise with 90 seconds rest, **When** An saves a new set, **Then** a countdown starts on the screen and in the notification.
2. **Given** a running rest, **When** An taps "+30 s" or "End rest", **Then** screen and notification follow. "+30 s" never goes above 15 minutes.
3. **Given** the screen is off with the app in front, **When** the rest ends, **Then** the phone signals it.
4. **Given** notifications are refused, **When** An saves a set, **Then** the countdown is on the screen and nothing else changes.
5. **Given** a rest time of 0, **When** An saves a set, **Then** no rest starts.

### User Story 4 - Exercises and routines (Priority: P2)

**Why this priority**: A routine saves time, but an empty workout works too.

**Independent Test**: Make a routine, start it, then change it and look at the old workout.

**Acceptance Scenarios**:

1. **Given** 40 built-in exercises, **When** An searches `day nguc` in Vietnamese, **Then** the chest presses are found, with or without accents.
2. **Given** a missing exercise, **When** An adds an own one with name and group, **Then** it can be used like the others.
3. **Given** a routine, **When** An starts it, **Then** its exercises, targets and rest times are there in the same order.
4. **Given** a finished workout from a routine, **When** An changes or archives the routine or an own exercise, **Then** the finished workout stays the same.

### Edge Cases

- "Set done" is tapped quickly several times: one set is saved.
- The page is loaded again while a set is being saved: the list from Rust is shown.
- The same exercise appears twice in a workout: each has its own sets.
- A long exercise name and 200% text do not push the fields off a 320 dp screen.
- The rest ends while the app is in the background and Android dropped the exact alarm: the signal can come up to 10 minutes later or, after that, not at all. Android allows itself up to an hour. The countdown was right.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The app MUST contain the 40 exercises of the design in English and Vietnamese, with its own plain names and no third-party pictures or text.
- **FR-002**: People MUST be able to add, rename, group and archive own exercises. Built-in ones MUST NOT change.
- **FR-003**: People MUST be able to make, change, order, start and archive routines with targets and rest times.
- **FR-004**: Each set MUST be saved when it is marked as done. Repetitions (1 to 1,000) and weight (up to 1,000 kg, only together with repetitions) are optional in the data. The detailed workout asks for repetitions, the guided one for nothing.
- **FR-005**: The next set MUST be suggested by the rule of the design. The rule MUST be in Rust and look only at sets with repetitions.
- **FR-006**: Sets MUST be changeable and deletable during and after the workout.
- **FR-007**: A workout MUST survive the end of the process and a restart without a question.
- **FR-008**: A rest MUST start after a new set, and MUST be changeable and stoppable. Its notification MUST NOT name an exercise or a weight.
- **FR-009**: Changing or archiving a routine or exercise MUST NOT change finished workouts.
- **FR-010**: Refusing notifications MUST NOT limit recording.
- **FR-011**: Workouts recorded before F32 MUST stay as they were, also an open one.

### Non-Functional Requirements

- **NFR-001**: Everything MUST work in airplane mode, and nothing of this feature MUST be sent to a server.
- **NFR-002**: All texts MUST exist in English and simple Vietnamese, in light and dark themes.
- **NFR-003**: Screens MUST work at 320 dp width, 200% text and with TalkBack, with touch targets of at least 48 dp. Days of the month view may be narrower.
- **NFR-004**: Titles, notes, names and values MUST NOT appear in logs. Tests MUST use invented records.

## Success Criteria *(mandatory)*

- **SC-001**: A set with the suggested values needs one tap.
- **SC-002**: In 20 forced stops during a workout, no saved set is lost.
- **SC-003**: All scenarios pass in airplane mode, in both languages.
- **SC-004**: On a phone with the app in front and the screen off, 10 of 10 rests of 90 s are signalled within 5 s. This needs a real phone.

## Assumptions

- The person is signed in. A connection is needed only for the first sign-in.
- Numbers, limits and tables are those of the design.

## Out of Scope

Timed exercises, supersets, pounds, pictures (came with F26), instructions, advice on weights, estimated maximums.
