# Feature Specification: Year Recap and Training Details

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `020-recap-and-training`

**Created**: 2026-12-25

**Feature ID**: F21, the two parts that are built. The other nine ideas are decided in the [shared design](../phase-7-design.md#decision-for-each-idea).

**Input**: "hãy implement các phase còn lại", and the [shared Phase 7 design](../phase-7-design.md). The design takes precedence over this file.

## Objective

Let a person look back at a year, and see more of their own gym and running records, without a judgment and without a connection.

## User Scenarios & Testing *(mandatory)*

An is the signed-in person. All scenarios run in airplane mode.

### User Story 1 - Look back at a year (Priority: P1)

**Why this priority**: The main reason to keep records for a long time.

**Independent Test**: Add invented records in two years and compare every number by hand.

**Acceptance Scenarios**:

1. **Given** records in 2025 and 2026, **When** An opens "Your year" in June 2026, **Then** it shows "2026 so far" with workouts, time, days, weeks in a row, months until June, types and records of 2026 only.
2. **Given** the same records, **When** An chooses 2025, **Then** every number is of 2025, all months until December are shown, and "so far" is gone.
3. **Given** a first workout ever in September 2025, **When** An opens 2025, **Then** the months begin in September, and October without a workout shows 0.
4. **Given** a workout on Wednesday 31 December 2025 and one on Friday 2 January 2026, **When** An opens each year, **Then** each workout counts in its own year, and each row of weeks is 1.
5. **Given** a recorded run and its imported copy, **When** An opens the year, **Then** the run counts once.
6. **Given** a swim without a distance, **When** An reads "By type", **Then** swimming says "Not available", not 0, and the note counts 1 activity.
7. **Given** gym sets of 10 × 60 kg and 8 without a weight, **When** An reads "Gym", **Then** it says 2 sets, 600 kg, and that 1 set is not in the sum.
8. **Given** no workout, **When** An opens "Your year", **Then** a sentence explains what will appear.
9. **Given** the only workout of 2025 was deleted meanwhile, **When** An comes back to the open recap of 2025, **Then** the newest remaining year is shown.

### User Story 2 - See gym work by week (Priority: P2)

**Why this priority**: Gym users compare weeks, but Progress shows only single exercises.

**Independent Test**: Record sets of three muscle groups in five weeks.

**Acceptance Scenarios**:

1. **Given** sets in this week and 5 weeks ago, **When** An opens "Training details", **Then** the muscle list counts only the sets of this week, and all seven groups are named.
2. **Given** a week with body-weight sets only, **When** An reads the chart table, **Then** that week says "Not available", and a week without any set says 0.
3. **Given** an archived exercise with sets, **When** An looks, **Then** its sets still count.
4. **Given** no set in 12 weeks, **When** An looks, **Then** each gym section has its sentence, and the running sections still work.

### User Story 3 - See running pace and best times (Priority: P2)

**Why this priority**: Runners ask for pace over time and for times over known distances.

**Independent Test**: Use invented runs with known splits.

**Acceptance Scenarios**:

1. **Given** in one week 5 km in 25:00 and 10 km in 60:00, **When** An reads the pace table, **Then** the week says 2 runs, 15 km and 5:40 /km.
2. **Given** a run of 6.4 km whose kilometres 2 to 6 are the fastest, **When** An reads the best 5 km, **Then** it is the sum of these five.
3. **Given** a faster run with a gap in kilometre 3 of 5, **When** the best 5 km is chosen, **Then** that run is not used for 5 km, but its other kilometres can be the best 1 km.
4. **Given** the route of the best run was deleted, **When** An looks, **Then** the time is still there.
5. **Given** only imported or manual runs, **When** An looks, **Then** the pace table has them, and best times say that a run must be recorded with GPS.
6. **Given** a wrong manual run of 10 km in 1 minute, **When** the pace is made, **Then** that run is left out.

### Edge Cases

- A workout has a date after today because of a time zone: it counts in its year, and its month is shown.
- Two months, exercises or runs are equal: the ties of the design decide, so the answer is the same each time.
- A record is changed, imported or deleted: the screens show it at the next look.
- 29 February and the week of New Year follow the calendar.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Both screens MUST count only completed records that no other record replaces, by their local date.
- **FR-002**: People MUST be able to open every year that has a workout. The present year MUST be marked as not finished.
- **FR-003**: The recap MUST follow rules Y1 to Y7 of the design.
- **FR-004**: Training details MUST follow rules A1 to A6 of the design.
- **FR-005**: A missing value MUST be shown as not available and MUST NOT count as 0.
- **FR-006**: Each number that leaves something out MUST say so beside it: missing distances, sets without a weight, pauses, and runs without GPS splits.
- **FR-007**: Texts MUST NOT call a change good or bad, compare with other people, judge rest or a body, or give medical advice.
- **FR-008**: The recap MUST NOT offer sharing and MUST NOT appear by itself or in a notification.
- **FR-009**: Charts MUST have a text summary and a table. Meaning MUST NOT depend on color or touch.

### Non-Functional Requirements

- **NFR-001**: Everything MUST work in airplane mode. Nothing of this feature MUST be sent to a server, stored a second time or written to a log.
- **NFR-002**: All texts MUST exist in English and simple Vietnamese, in light and dark themes.
- **NFR-003**: Screens MUST work at 320 dp width, 200% text and with TalkBack, with touch targets of at least 48 dp.
- **NFR-004**: Tests MUST use invented records.

## Success Criteria *(mandatory)*

- **SC-001**: For 500 invented records over three years, every number of both screens equals a separate, simple calculation in the test.
- **SC-002**: Each screen opens in under 1 second with 5,000 records, 50,000 sets and 20,000 splits on an emulator, optimized build.
- **SC-003**: Every value can be read with TalkBack only, in both languages and themes.

## Assumptions

- Phases 2 to 4 are built as designed: gym sets, splits, the overlap rule and the chart component exist.
- The person is signed in. A connection is needed only for the first sign-in.

## Out of Scope

Sharing or saving the recap as a picture, comparing years, steps, heart rate, fitness level, training load, recovery, calories, predictions, estimated maximum weights, and all other ideas of F21.
