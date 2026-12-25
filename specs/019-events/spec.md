# Feature Specification: Group Events

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `006-phase-6-social-groups`, shared by all Phase 6 features

**Created**: 2026-12-25

**Feature ID**: F20 (Community Events), private and inside a group

**Input**: "hãy implement các phase còn lại", and the [shared Phase 6 design](../phase-6-design.md). The design takes precedence over this file.

## Objective

Let friends in a group agree on a time and place to train together.

## User Scenarios & Testing *(mandatory)*

An, Binh and Chi are in the group "Morning run". An made it.

### User Story 1 - Make an event and answer (Priority: P1)

**Why this priority**: This is the feature in its smallest form.

**Independent Test**: Make an event as An and answer as Binh.

**Acceptance Scenarios**:

1. **Given** the group, **When** An makes "Run by the lake" for Sunday at 6:00 with a place, **Then** all members see it with time, place and note.
2. **Given** the event, **When** Binh answers "Going", **Then** all members see Binh under "Going".
3. **Given** an answer, **When** Binh takes it back, **Then** Binh is in no list.
4. **Given** Chi does not answer, **When** the event begins, **Then** Chi gets no reminder, and is not named as missing.

### User Story 2 - Change or cancel (Priority: P1)

**Why this priority**: Plans change.

**Independent Test**: Move the event by an hour after Binh answered.

**Acceptance Scenarios**:

1. **Given** Binh is going, **When** An moves the event, **Then** Binh keeps the answer and finds a notice in the list.
2. **Given** Binh is going, **When** An cancels, **Then** the event is gone, and Binh finds a notice.
3. **Given** an event by Binh, **When** An, the owner of the group, opens it, **Then** An can delete it but not change it.
4. **Given** an event that has begun, **When** An tries to change it or Binh to answer, **Then** the app says that it has already begun.

### User Story 3 - Add it to one's own plan (Priority: P2)

**Why this priority**: Uses the reminders that exist, and works offline.

**Independent Test**: Add the event, use airplane mode, and wait for the reminder.

**Acceptance Scenarios**:

1. **Given** the event, **When** Binh taps "Add to my plan", **Then** the form of the planner opens with title, date, time and a reminder of 60 minutes before, which can be changed, and nothing is saved until Binh saves.
2. **Given** it was saved, **When** the phone is in airplane mode at that time, **Then** the reminder of the planner arrives.
3. **Given** it was saved, **When** An moves the event, **Then** Binh's plan stays, and the form had said so.

### User Story 4 - Read it without a connection (Priority: P2)

**Why this priority**: People look up a place on the way.

**Independent Test**: Open the group, then use airplane mode.

**Acceptance Scenarios**:

1. **Given** the group was opened before, **When** Binh opens the event in airplane mode, **Then** time, place, note and answers are there with their time.
2. **Given** no connection, **When** Binh wants to answer, **Then** the app says "This needs a connection."

### Edge Cases

- Members are in different time zones: each sees the time of their own phone.
- Clocks go back an hour at that time: the event is one moment and stays the same for all.
- The creator leaves the group: the event is deleted, and those who were going or answered "Maybe" find a notice.
- A block between Binh and Chi: neither sees the other's answer, and an event of one does not exist for the other.
- The place holds a web address: it is shown as text and is not a link.
- Two answers at the same time from two phones: the last one counts.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Any member MUST be able to make an event with title and time, and optionally place and note.
- **FR-002**: Only the creator MUST change an event. The creator and the owner of the group MUST be able to delete it.
- **FR-003**: Members MUST be able to answer "Going", "Maybe" or "Not going", change it and take it back until the event begins. No answer MUST be needed.
- **FR-004**: Only joined members who are not in a block with the creator MUST see an event, and an answer only if they are also not in a block with its person.
- **FR-005**: A new time or place, and cancelling, MUST lead to a notification in the app for those who answered "Going" or "Maybe".
- **FR-006**: "Add to my plan" MUST only fill in the form of the planner. The plan MUST NOT be linked to the event or sent to the server.
- **FR-007**: The place MUST be plain text. The app MUST NOT read the position, look the place up or open a map.
- **FR-008**: Events MUST be deleted with all answers 30 days after they began.
- **FR-009**: Title, place and note MUST be reportable, and removable by the operator.

### Non-Functional Requirements

- **NFR-001**: The three answers are radio buttons with a common label, and can be reached with TalkBack.
- **NFR-002**: Date and time follow the language and the 24-hour setting of the phone, as in the planner.
- **NFR-003**: All of it works at 320 dp, with 200% text, by keyboard and with TalkBack, in English and Vietnamese, light and dark.

## Success Criteria *(mandatory)*

- **SC-001**: 100% of the new routes have an entry in the access matrix with all viewers of the design, and all pass.
- **SC-002**: The reminder of an added event arrives in airplane mode on an emulator.
- **SC-003**: In a recording of all requests, nothing tells the server that an event was added to a plan.

## Assumptions

- Groups (017) and the planner with reminders (Phase 2) are built first.
- The catalog calls this feature "Community Events". It is built only inside private groups, as this phase demands.

## Out of Scope

- Public events, events for people outside the group, repeating events, a limit of places, maps, live location, and calendar apps.
