# Feature Specification: Workout Planner

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `003-phase-2-personal-fitness`, shared by all Phase 2 features

**Created**: 2026-12-25

**Feature ID**: F06 (Workout Planner)

**Input**: "hãy implement các phase còn lại", and the [shared Phase 2 design](../phase-2-design.md). The design takes precedence over this file.

## Objective

Let a person plan a realistic week with workouts and rest days, and adapt it when life changes.

## User Scenarios & Testing *(mandatory)*

An is the signed-in person.

### User Story 1 - Plan a week (Priority: P1)

**Why this priority**: Reminders and the "Today" list need a plan.

**Independent Test**: Plan Monday, Wednesday and Friday, then look at this and next week.

**Acceptance Scenarios**:

1. **Given** no plan, **When** An plans a gym workout on Monday, Wednesday and Friday at 18:00, **Then** each week shows these three.
2. **Given** the form, **When** An chooses "Once" with a date, **Then** the workout appears on that day only.
3. **Given** a plan with a routine, **When** An taps "Start" on its day, **Then** the routine starts and the plan says "In progress", then "Done".

### User Story 2 - Change one day (Priority: P1)

**Why this priority**: A plan that cannot bend is given up.

**Independent Test**: Move one workout, skip another, then undo both.

**Acceptance Scenarios**:

1. **Given** a workout on Wednesday, **When** An moves it to Thursday 07:00, **Then** it is only on Thursday, and later weeks do not change.
2. **Given** a workout today, **When** An skips it, **Then** it says "Skipped" and no reminder comes. **When** An undoes it, **Then** it is planned again.
3. **Given** a workout without a record, **When** An marks it as done, **Then** the plan says "Done", and totals do not change.
4. **Given** a workout that is done, **When** An tries to move it, **Then** the app explains why not.
5. **Given** a workout that is done because of a record, **When** An opens "More", **Then** "Undo" is not there, and "Open the record" is. Deleting the record makes the workout planned again.

### User Story 3 - Rest days (Priority: P1)

**Why this priority**: Rest is part of a plan, not a failure.

**Independent Test**: Set Sunday as rest and add a rest day on a planned day.

**Acceptance Scenarios**:

1. **Given** a planned Thursday, **When** An adds a rest day there, **Then** the day says "Rest day", the workout is not called missed, and no reminder comes.
2. **Given** rest every Sunday, **When** An removes one Sunday, **Then** only that Sunday changes.
3. **Given** a rest day, **When** An moves a workout to it, **Then** the workout is planned with its reminder.

### User Story 4 - Change or end a plan (Priority: P2)

**Why this priority**: Needed after some weeks.

**Independent Test**: Change the weekdays of an old plan and look at last month.

**Acceptance Scenarios**:

1. **Given** a plan of some weeks, **When** An changes days or time, **Then** today and later follow, and the past stays the same.
2. **Given** a moved workout next week, **When** the plan changes but that day still occurs, **Then** the move stays.
3. **Given** a plan, **When** An ends it and confirms, **Then** later workouts disappear and past ones stay.
4. **Given** today's workout is done or in progress, or a later one was moved to today and done, **When** An ends the plan or chooses days without today, **Then** that workout stays with its state, also if the plan began today.
5. **Given** a plan of some weeks, **When** An enters an end before yesterday, **Then** the field explains it and nothing is lost.
6. **Given** a plan of some weeks, **When** An changes it to "Once" next Friday or to begin next month, **Then** nothing is planned from today until then.

### User Story 5 - See week and month (Priority: P2)

**Why this priority**: The week is enough to begin.

**Independent Test**: Compare a month in the app with a calendar.

**Acceptance Scenarios**:

1. **Given** the plan, **When** An chooses "Month", **Then** the grid begins on Monday, with marks for planned, done and rest.
2. **Given** TalkBack, **When** An touches a day, **Then** it reads the date and its state in words.

### Edge Cases

- The phone changes its time zone: workouts keep their local time, and "today" follows the new zone.
- A time that does not exist when summer time begins moves forward by the missing hour.
- The app stays open over midnight: "Today" is right after it comes to the front.
- A plan on the 50-plan limit is refused with a reason.
- Two workouts are on one day, or one is moved to a day that has one: both are shown.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: People MUST be able to plan workouts once or on chosen weekdays, with time, and optionally end, minutes, routine and reminder.
- **FR-002**: People MUST be able to plan rest days once or on chosen weekdays.
- **FR-003**: People MUST be able to skip, move, mark as done and undo a single workout. Undo MUST be offered only for a skip, a move or a mark, not for a linked record.
- **FR-004**: The status of each workout MUST follow the order in the design. A past workout without a record MUST be called "No record" and not missed or failed.
- **FR-005**: On a rest day, planned workouts MUST be silent, except one moved there.
- **FR-006**: Changing or ending a repeating plan MUST NOT change days before today, and MUST NOT remove a workout that is done or in progress.
- **FR-007**: Starting or adding a workout from the plan MUST link both. Deleting the record MUST undo the link.
- **FR-008**: Week and month views MUST show the same workouts, with weeks from Monday.
- **FR-009**: All dates and repetitions MUST be calculated in Rust.

### Non-Functional Requirements

- **NFR-001**: Everything MUST work in airplane mode, and nothing of this feature MUST be sent to a server.
- **NFR-002**: All texts MUST exist in English and simple Vietnamese, in light and dark themes.
- **NFR-003**: Screens MUST work at 320 dp width, 200% text and with TalkBack, with touch targets of at least 48 dp. Days of the month view may be narrower.
- **NFR-004**: Titles, notes, names and values MUST NOT appear in logs. Tests MUST use invented records.

## Success Criteria *(mandatory)*

- **SC-001**: All scenarios pass in airplane mode.
- **SC-002**: For 1,000 random plans, the plan and the reminders name the same dates.
- **SC-003**: Every day of the month view can be reached and understood with TalkBack at 320 dp and 200% text.

## Assumptions

- The person is signed in. A connection is needed only for the first sign-in.
- Numbers, limits and tables are those of the design.

## Out of Scope

Monthly rules such as "first Monday", every second week, planning by coaches or friends, calendar apps.
