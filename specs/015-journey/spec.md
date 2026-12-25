# Feature Specification: Fitness Journey

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `006-phase-6-social-groups`, shared by all Phase 6 features

**Created**: 2026-12-25

**Feature ID**: F16 (Personal Fitness Journey)

**Input**: "hãy implement các phase còn lại", and the [shared Phase 6 design](../phase-6-design.md). The design takes precedence over this file.

## Objective

Let a person look back on their own workouts and photos month by month, on this phone, without any judgment.

## User Scenarios & Testing *(mandatory)*

An is the signed-in person.

### User Story 1 - Look back month by month (Priority: P1)

**Why this priority**: This is the feature: a quiet place for what is already recorded.

**Independent Test**: Record workouts in three months, leave one month empty, and compare the totals by hand.

**Acceptance Scenarios**:

1. **Given** workouts in October and December and none in November, **When** An opens Journey, **Then** December and October appear with workouts, time and distance, and November is not mentioned.
2. **Given** more than 6 months with something in them, **When** An chooses "Show earlier months", **Then** the next 6 follow without a gap or a repeated month.
3. **Given** nothing recorded and no photo, **When** An opens Journey, **Then** it says "Your first workout or photo will appear here."
4. **Given** a run imported from Health Connect, **When** An opens Journey, **Then** it is part of the totals, because the page stays on the phone.

### User Story 2 - Milestones (Priority: P2)

**Why this priority**: They make the long view worth opening, but the months work without them.

**Independent Test**: Record 10 workouts and a run of 10.2 km.

**Acceptance Scenarios**:

1. **Given** 9 workouts, **When** An records the 10th, **Then** its month says "10 workouts so far", with the date.
2. **Given** a first run of 10.2 km, **When** An opens Journey, **Then** only "First run of 10 km" appears for it, and not 5 km too.
3. **Given** a milestone, **When** An deletes the workout that reached it, **Then** the milestone moves to the workout that now reaches it, or disappears.
4. **Given** a milestone, **When** An taps it, **Then** the record opens.

### User Story 3 - Own photos (Priority: P2)

**Why this priority**: Photos make it a journey, but need the server once.

**Independent Test**: Publish two photos, open Journey, then use airplane mode.

**Acceptance Scenarios**:

1. **Given** two own photos in December, **When** An opens Journey with a connection, **Then** both appear in December.
2. **Given** the list was read before, **When** An opens Journey in airplane mode, **Then** the months and saved pictures appear with "Photos as of" and the time.
3. **Given** a photo, **When** An deletes the post, **Then** it disappears from Journey at once.
4. **Given** photos on the phone, **When** An signs out, **Then** the list of photos is deleted from the phone.

### Edge Cases

- A record is moved to another date: months and milestones are calculated again when the page opens.
- The connection breaks after page 3 of the photos: the earlier list stays complete.
- The person has more than 1,000 posts: the newest 1,000 appear.
- The time zone changes: workouts keep their local date. Photos keep the date of the last reading until the next one.
- Two workouts have the same start: the order by ID decides, so the result is always the same.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Months with a workout or a photo MUST be shown newest first, 6 at a time. Empty months MUST be left out without a comment.
- **FR-002**: Totals MUST follow the counting rule of Progress, imported workouts included.
- **FR-003**: Milestones MUST be calculated in Rust from the records with the values of rule W2, and MUST NOT be stored.
- **FR-004**: Of several distances reached by one run, only the longest MUST be shown.
- **FR-005**: Own photos MUST come from a local list that is replaced only after every page was read.
- **FR-006**: Everything except new photos MUST work in airplane mode, and the page MUST say how old the list of photos is.
- **FR-007**: The page MUST NOT offer sharing, compare pictures or months, or comment on gaps, weight or looks.
- **FR-008**: The local list of photos MUST be deleted at sign-out and when the session ends.
- **FR-009**: Nothing of this feature MUST reach the server, a notification or a log.

### Non-Functional Requirements

- **NFR-001**: The first 6 months appear within 500 ms with 2,000 workouts and 500 photos on the reference emulator. A figure for the phone needs a measurement.
- **NFR-002**: Each photo has a label with its date, and each milestone is a full sentence for TalkBack.
- **NFR-003**: All of it works at 320 dp, with 200% text, by keyboard and with TalkBack, in English and Vietnamese, light and dark.

## Success Criteria *(mandatory)*

- **SC-001**: Totals of 200 invented records match a second, simple calculation for every month.
- **SC-002**: 100% of the milestone values of rule W2 have a test just below and just at the value.
- **SC-003**: In airplane mode, 100% of the months appear.

## Assumptions

- Phases 2, 4 and 5 are built. F04 (photos) and F08 (activities) exist.
- Own posts of every audience are shown, because only the author sees the page.

## Out of Scope

- Sharing the journey, a yearly recap (Phase 7), before-and-after pictures, body measurements, and writing on this page.
