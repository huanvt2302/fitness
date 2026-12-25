# Feature Specification: Reminders

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `003-phase-2-personal-fitness`, shared by all Phase 2 features

**Created**: 2026-12-25

**Feature ID**: F07 (Smart Reminders and Notifications), local part

**Input**: "hãy implement các phase còn lại", and the [shared Phase 2 design](../phase-2-design.md). The design takes precedence over this file.

## Objective

Remind a person of planned workouts without a server, and let them answer from the notification.

## User Scenarios & Testing *(mandatory)*

An is the signed-in person.

### User Story 1 - Receive a reminder (Priority: P1)

**Why this priority**: Without it, the plan is only seen by those who look.

**Independent Test**: Plan a workout in 20 minutes with a reminder 15 minutes before, and lock the phone.

**Acceptance Scenarios**:

1. **Given** a plan with a reminder and permission, **When** its time comes, **Then** one notification appears, within about 10 minutes, also in airplane mode.
2. **Given** a locked screen that hides private content, **When** it appears, **Then** only "Time for your workout" can be read. Unlocked, title and time are shown.
3. **Given** the workout is already done, skipped or a rest day, **When** its time comes, **Then** nothing appears.
4. **Given** the phone restarts, or its time or zone changes, **When** a reminder is due, **Then** it comes once at the right local time.
5. **Given** a plan that begins in 3 weeks, **When** the app is not opened until then, **Then** its reminder still comes.

### User Story 2 - Answer it (Priority: P1)

**Why this priority**: Asked for in F07, and quicker than opening the app.

**Independent Test**: Use each button once, with the app closed.

**Acceptance Scenarios**:

1. **Given** a reminder, **When** An taps "In 15 minutes", **Then** it goes away and comes again after about 15 to 25 minutes.
2. **Given** a reminder, **When** An taps "Skip" or "Done", **Then** the plan shows it, also when it is open on the screen.
3. **Given** a reminder of an ended plan, **When** An taps a button, **Then** it goes away and nothing else changes.
4. **Given** a reminder on the screen or a snoozed one, **When** An changes the plan and the day still occurs, **Then** its buttons act on the changed plan, and the snoozed one still comes.

### User Story 3 - Permission and battery help (Priority: P1)

**Why this priority**: Many phones stop reminders silently.

**Independent Test**: Refuse the permission, then follow the help.

**Acceptance Scenarios**:

1. **Given** Android 13 or later, **When** An saves the first plan with a reminder, **Then** the app explains and then asks Android.
2. **Given** the permission is refused, **When** An saves, **Then** the plan is saved, and a note with a button to the phone settings appears.
3. **Given** Android restricts the app in the background, **When** An opens "Reminders", **Then** the app says so and opens the right page.

### User Story 4 - Turn off and quiet hours (Priority: P2)

**Why this priority**: Reminders work without it.

**Independent Test**: Set 22:00 to 07:00 and a reminder at 06:00.

**Acceptance Scenarios**:

1. **Given** quiet hours until 07:00, **When** a reminder falls at 06:00, **Then** it comes at 07:00.
2. **Given** the switch is off, **When** a time comes, **Then** nothing appears, and the plans keep their settings.
3. **Given** quiet hours from 22:00 to 07:00 and a workout at 23:00 with a reminder at 22:30, **Then** no reminder comes, not at night and not the next morning, whether or not the phone restarted in between.

### Edge Cases

- Both alarms of a reminder arrive: one notification.
- The records cannot be opened when an alarm arrives: the neutral notification appears, without buttons.
- Two reminders at the same time: two notifications, each with its own buttons.
- 50 daily plans: at most 200 alarms are set, and later ones follow each day.
- Signing out or deleting the account cancels all alarms.
- An old notification is answered after more than 7 days: it only goes away.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Reminders MUST work without a connection and MUST be calculated in Rust.
- **FR-002**: Each reminder MUST appear at most once, except after a snooze.
- **FR-003**: A reminder MUST NOT appear for a workout that is in progress, done, skipped or on a rest day.
- **FR-004**: People MUST be able to snooze by 15 minutes, skip and mark as done from the notification, with the app closed.
- **FR-005**: A locked screen that hides private content MUST NOT show the title of a plan.
- **FR-006**: The list MUST follow a restart, an update, a change of time or zone, and each change of a plan.
- **FR-007**: At most 100 reminders MUST be given to Android, and the list MUST be extended daily.
- **FR-008**: The permission MUST be asked only when a reminder, a rest countdown or a run first needs it. A refusal MUST NOT block planning.
- **FR-009**: The app MUST tell when notifications are off or background use is restricted, and MUST open the matching phone page.
- **FR-010**: The app MUST say that reminders can be about 10 minutes late, and MUST NOT ask for exact alarms or an exemption from battery optimization.

### Non-Functional Requirements

- **NFR-001**: Everything MUST work in airplane mode, and nothing of this feature MUST be sent to a server.
- **NFR-002**: All texts MUST exist in English and simple Vietnamese, in light and dark themes.
- **NFR-003**: Screens MUST work at 320 dp width, 200% text and with TalkBack, with touch targets of at least 48 dp. Days of the month view may be narrower.
- **NFR-004**: Titles, notes, names and values MUST NOT appear in logs. Tests MUST use invented records.

## Success Criteria *(mandatory)*

- **SC-001**: On an emulator, 20 of 20 reminders come once, with a restart, a zone change and deep sleep in between.
- **SC-002**: Each button works 5 of 5 times with the app closed.
- **SC-003**: On the OPPO phone, the delay of 10 reminders is recorded. This needs the owner.

## Assumptions

- The person is signed in. A connection is needed only for the first sign-in.
- Numbers, limits and tables are those of the design.

## Out of Scope

Notifications about friends and posts. They need Firebase from the owner. Also reminders for habits, own sounds, exact alarms.
