# Feature Specification: Goals and Analytics

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `003-phase-2-personal-fitness`, shared by all Phase 2 features

**Created**: 2026-12-25

**Feature ID**: F13 (Fitness Analytics) and F14 (Goals and Habit Tracking)

**Input**: "hãy implement các phase còn lại", and the [shared Phase 2 design](../phase-2-design.md). The design takes precedence over this file.

## Objective

Show a person their own activity over time and against goals they chose, without judging rest.

## User Scenarios & Testing *(mandatory)*

An is the signed-in person.

### User Story 1 - See weeks and months (Priority: P1)

**Why this priority**: The reason to keep records.

**Independent Test**: Add known records and compare every sum by hand.

**Acceptance Scenarios**:

1. **Given** records in several weeks, **When** An opens Progress, **Then** 12 weeks show workouts, time and distance, and "Months" shows 12 months.
2. **Given** a run without a distance, **When** An looks at the distance, **Then** the sum leaves it out and says so.
3. **Given** a week without any distance, **When** An reads the table, **Then** it says "Not available" and not 0.
4. **Given** an imported copy of a recorded run, **When** sums are made, **Then** the run counts once.

### User Story 2 - Set a weekly goal (Priority: P1)

**Why this priority**: F14 in its smallest form.

**Independent Test**: Set 3 workouts a week and record them.

**Acceptance Scenarios**:

1. **Given** no goal, **When** An sets 3 workouts a week, **Then** this week shows "1 of 3" after one workout.
2. **Given** a goal since last month, **When** An raises it on Wednesday, **Then** this week uses the new target, and earlier weeks keep the old one.
3. **Given** a goal, **When** An pauses it, **Then** the week says "Paused" and earlier weeks stay.
4. **Given** a goal, **When** An ends it and confirms, **Then** it leaves the list, and no record is deleted.

### User Story 3 - Streak and records (Priority: P2)

**Why this priority**: Motivating, but not needed for sums.

**Independent Test**: Leave one week empty and compare.

**Acceptance Scenarios**:

1. **Given** workouts in the last 3 weeks and none yet in this one, **When** An looks, **Then** it says 3 weeks in a row.
2. **Given** an empty past week, **When** An looks, **Then** the count begins after it, without a comment on the loss.
3. **Given** two sets with the same highest weight, **When** An opens the exercise, **Then** the one with more repetitions is the record, then the earlier one.
4. **Given** a wrong run of 10 km in 1 minute, **When** records are made, **Then** it is not the fastest run.

### User Story 4 - Habits (Priority: P2)

**Why this priority**: Small habits help, but are separate from workouts.

**Independent Test**: Tick a habit on three days and clear one.

**Acceptance Scenarios**:

1. **Given** a habit for 4 days a week, **When** An ticks today, **Then** it says "1 of 4 days this week".
2. **Given** a forgotten tick, **When** An ticks 6 days back, **Then** it is saved. Older days cannot be changed.

### User Story 5 - Read charts without seeing them (Priority: P1)

**Why this priority**: Accessibility is part of acceptance.

**Independent Test**: Use Progress with TalkBack only.

**Acceptance Scenarios**:

1. **Given** TalkBack, **When** An reaches a chart, **Then** it reads the title, the last and the highest value, and a table has every value.
2. **Given** 200% text at 320 dp, **When** An opens a chart, **Then** no text overlaps or is cut off.

### Edge Cases

- No records: a sentence instead of empty charts.
- All values are zero or missing: the chart has a base line and no wrong scale.
- A workout over midnight or in another time zone: it belongs to the local day it began.
- The week that contains New Year is one week.
- A record is changed or deleted: all sums, streaks and records follow at the next look.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Sums MUST include only completed records that no other record replaces.
- **FR-002**: Weeks MUST begin on Monday, and records MUST belong to their local date.
- **FR-003**: Missing distances MUST be shown and counted, never treated as zero.
- **FR-004**: The streak MUST count weeks, and an empty current week MUST NOT end it. The app MUST NOT require or suggest daily activity.
- **FR-005**: Records MUST follow the rules and ties of the design.
- **FR-006**: People MUST be able to set, change, pause and end each of the three goals. Earlier weeks MUST keep their target.
- **FR-007**: People MUST be able to make, change and archive habits and tick the last 7 days.
- **FR-008**: Each chart MUST have a text summary and a table. Its meaning MUST NOT depend on color or touch.
- **FR-009**: Texts MUST NOT judge the body, a missed week or a rest day, and MUST NOT give medical advice.
- **FR-010**: No value of this feature MUST leave the phone or appear in a log.

### Non-Functional Requirements

- **NFR-001**: Everything MUST work in airplane mode, and nothing of this feature MUST be sent to a server.
- **NFR-002**: All texts MUST exist in English and simple Vietnamese, in light and dark themes.
- **NFR-003**: Screens MUST work at 320 dp width, 200% text and with TalkBack, with touch targets of at least 48 dp. Days of the month view may be narrower.
- **NFR-004**: Titles, notes, names and values MUST NOT appear in logs. Tests MUST use invented records.

## Success Criteria *(mandatory)*

- **SC-001**: For 200 invented records, every sum equals a separate calculation in the test.
- **SC-002**: Progress opens in under 1 second with 5,000 records on an emulator, optimized build.
- **SC-003**: Every value can be read with TalkBack only, in both languages and themes.

## Assumptions

- The person is signed in. A connection is needed only for the first sign-in.
- Numbers, limits and tables are those of the design.

## Out of Scope

Heart rate and steps (F10), pace charts (F12), comparing with other people, calories, advice, export.
