# Feature Specification: Private Challenges

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `006-phase-6-social-groups`, shared by all Phase 6 features

**Created**: 2026-12-25

**Feature ID**: F19 (Private Challenges)

**Input**: "hãy implement các phase còn lại", and the [shared Phase 6 design](../phase-6-design.md). The design takes precedence over this file.

## Objective

Let a group follow a common goal, where each person decides each time whether to share one number.

## User Scenarios & Testing *(mandatory)*

An, Binh and Chi are in the group "Morning run". An made it.

### User Story 1 - Make a challenge (Priority: P1)

**Why this priority**: Without one there is nothing to share.

**Independent Test**: Make "10 workouts in January" and look with all accounts.

**Acceptance Scenarios**:

1. **Given** the group, **When** Binh makes a challenge with a goal and two dates, **Then** all members see it, with "Nobody has shared a number."
2. **Given** a challenge, **When** Binh wants to change the goal, **Then** the app says that it can only be deleted and made again.
3. **Given** 5 challenges that have not ended, **When** An makes another, **Then** the app says that there are already 5.
4. **Given** a challenge by Binh, **When** An, the owner of the group, deletes it, **Then** it is gone with all numbers.

### User Story 2 - Share one number after a preview (Priority: P1)

**Why this priority**: This is the only way for a value about activity to leave the phone.

**Independent Test**: Record 3 workouts, share, record a 4th, and read the request on the wire.

**Acceptance Scenarios**:

1. **Given** 3 workouts in the time of the challenge, **When** Binh opens it, **Then** a preview shows "3 workouts" exactly as others will see it, and says who will see it.
2. **Given** the preview, **When** Binh taps "Share this number", **Then** the request holds the value 3 and nothing else about activity.
3. **Given** 3 was shared, **When** Binh records a 4th workout, **Then** the group still sees 3, until Binh shares again.
4. **Given** the preview shows 3, **When** a workout is deleted before the tap, **Then** nothing is sent, and the new preview is shown.
5. **Given** no connection, **When** Binh opens the challenge, **Then** the preview is there, and the button is replaced by "This needs a connection."

### User Story 3 - Take it back, or never share (Priority: P1)

**Why this priority**: A choice is only free if it can be undone or left out.

**Independent Test**: Take back a number after the end.

**Acceptance Scenarios**:

1. **Given** a shared number, **When** Binh takes it back, **Then** it is gone for everyone at the next look, and deleted on the server.
2. **Given** Chi never shares, **When** the challenge runs and ends, **Then** Chi gets no reminder, and nobody is shown a list of who is missing.
3. **Given** the challenge ended 4 days ago, **When** Binh opens it, **Then** sharing is closed, and taking back is possible.

### User Story 4 - Imported workouts stay out (Priority: P1)

**Why this priority**: The privacy model promises that health records are never shared.

**Independent Test**: Import 2 workouts, record 3, and preview.

**Acceptance Scenarios**:

1. **Given** 3 recorded and 2 imported workouts, **When** Binh sees the preview, **Then** it says 3, and that 2 from Health Connect are not counted and stay on the phone.
2. **Given** a recorded run and its imported copy, **When** Binh sees the preview, **Then** the run counts once, and the copy is not named as left out.

### Edge Cases

- Two members are in different time zones: each phone uses its own dates, and the server accepts the time in which it can be an open day anywhere.
- The phone's clock is wrong by days: the server refuses with `challenge`/`closed`.
- A run without a distance: it is not in the metres, and the preview says so.
- The value is 0: it can be shared, and is shown as 0. Not sharing is shown as nothing.
- Binh leaves the group: the number and Binh's challenges are deleted.
- A block between Binh and Chi: neither sees the other's number, and the challenge of one does not exist for the other.
- The value is higher than the target: the bar is full and the number is shown as it is.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Any member MUST be able to make a challenge with title, kind (workouts, active minutes, running distance), target, first and last day.
- **FR-002**: A challenge MUST NOT be changed after it is made. Its creator and the owner of the group MUST be able to delete it.
- **FR-003**: A number MUST be sent only after a preview of exactly that number and a separate tap. It MUST NOT be sent or renewed by itself.
- **FR-004**: The number MUST be counted in Rust from local records and compared with the preview again before sending.
- **FR-005**: The API MUST accept nothing about an activity except one whole number, and MUST refuse a request with any other field.
- **FR-006**: Workouts from Health Connect MUST NOT be counted, and the app MUST say so when there are any.
- **FR-007**: A person MUST be able to take back a number at any time, also after the end.
- **FR-008**: Numbers MUST be listed by name, without places, medals, comparison, or a list of people who did not share.
- **FR-009**: The app MUST NOT remind anyone to share, demand a check-in, or show a missed day.
- **FR-010**: Only joined members who are not in a block with the creator MUST see a challenge, and a number only if they are also not in a block with its person.
- **FR-011**: Challenges and numbers MUST be deleted 30 days after the last day.

### Non-Functional Requirements

- **NFR-001**: The preview appears within 300 ms with 2,000 workouts on the reference emulator.
- **NFR-002**: The bar has a text with number and target, and does not depend on color.
- **NFR-003**: All of it works at 320 dp, with 200% text, by keyboard and with TalkBack, in English and Vietnamese, light and dark.

## Success Criteria *(mandatory)*

- **SC-001**: In a recording of all requests during the scenarios, the only values about activity are the shared numbers.
- **SC-002**: 100 invented sets of records give the same value as a second, simple calculation.
- **SC-003**: A shared number that was taken back is found in no table.

## Assumptions

- Groups (017) are built first.
- A number is an honest statement by a person and is not checked by the server.

## Out of Scope

- Rankings, teams, prizes, automatic sharing, challenges for weight, calories or pace, and challenges outside a group.
