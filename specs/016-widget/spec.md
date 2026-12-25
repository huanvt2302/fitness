# Feature Specification: Home Screen Widget

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `006-phase-6-social-groups`, shared by all Phase 6 features

**Created**: 2026-12-25

**Feature ID**: F17 (Android Home Screen Widgets)

**Input**: "hãy implement các phase còn lại", and the [shared Phase 6 design](../phase-6-design.md). The design takes precedence over this file.

## Objective

Show the current week or the next workout on the home screen, only if the person chose it.

## User Scenarios & Testing *(mandatory)*

An is the signed-in person.

### User Story 1 - A widget that says nothing private (Priority: P1)

**Why this priority**: Anyone who sees the phone can read the home screen.

**Independent Test**: Add the widget without choosing anything.

**Acceptance Scenarios**:

1. **Given** no choice was made, **When** An adds the widget, **Then** it shows the name of the app and "Open the app".
2. **Given** the widget, **When** An taps it, **Then** the app opens.
3. **Given** the list of widgets on the phone, **When** An looks at the preview, **Then** it shows neutral text and no record.
4. **Given** a phone with Android 16 or later, **When** An looks for widgets on the lock screen, **Then** this one is not offered, where the phone follows the setting.

### User Story 2 - Choose what it shows (Priority: P1)

**Why this priority**: The reason to have a widget.

**Independent Test**: Turn on both lines and record a workout in airplane mode.

**Acceptance Scenarios**:

1. **Given** "Show this week" is on and a goal of 4 workouts, **When** An finishes the 3rd workout, **Then** the widget says 3 workouts, the minutes, and "3 of 4".
2. **Given** "Show the next workout" is on, **When** a workout is planned for tomorrow at 18:00, **Then** the widget shows its title, weekday, date and time.
3. **Given** both lines are on, **When** An turns one off, **Then** it disappears from the widget at once.
4. **Given** a planned workout is skipped from its reminder, **When** the app is not open, **Then** the widget shows the next one.

### User Story 3 - Sign out and errors (Priority: P1)

**Why this priority**: Old private text must not stay visible.

**Independent Test**: Sign out while both lines are on.

**Acceptance Scenarios**:

1. **Given** both lines are on, **When** An signs out, **Then** the widget becomes neutral at once.
2. **Given** Binh signs in on the same phone, **When** the widget is read, **Then** it is neutral, because Binh made no choice.
3. **Given** the data cannot be read, **When** the widget is renewed, **Then** it becomes neutral and does not keep the old text.

### User Story 4 - Add it from the app (Priority: P2)

**Why this priority**: Helpful, but every home screen has its own way.

**Independent Test**: Use the button on an emulator.

**Acceptance Scenarios**:

1. **Given** a home screen that allows it, **When** An taps "Add to home screen", **Then** Android asks to add the widget.
2. **Given** a home screen that does not, **When** An opens the screen, **Then** it explains how to add it by hand.

### Edge Cases

- Several widgets are placed: all show the same.
- The phone restarts, the clock or the zone changes: the widget is renewed.
- Monday begins while the phone saves battery: the text can be from last week until the next renewal. The screen says that it can be old.
- Text at 200% or a very long title: lines are cut with "…" and never overlap.
- No widget is placed: nothing is read.
- The language of the app is changed: the widget uses the new one after the next renewal.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The widget MUST be neutral until the person turns on a line, for each account separately.
- **FR-002**: "This week" MUST show workouts, minutes and the weekly goal with the numbers of Progress.
- **FR-003**: "Next workout" MUST show the first planned one within 7 days, with title, weekday, date and time.
- **FR-004**: The text MUST be calculated in Rust from local data. The widget MUST NOT use the network.
- **FR-005**: The widget MUST be renewed after every change named in the design, after a restart and after a change of clock or zone, and otherwise about every hour.
- **FR-006**: Signing out, an error or a missing choice MUST lead to the neutral version.
- **FR-007**: The widget MUST NOT show a photo, another person, a place, heart rate, or anything of a group.
- **FR-008**: It MUST NOT be offered for the lock screen on Android versions where an app can say so.
- **FR-009**: A tap MUST open the app. The widget MUST NOT start or finish a workout.

### Non-Functional Requirements

- **NFR-001**: No new dependency and no new permission.
- **NFR-002**: Renewing with 2,000 workouts takes less than 1 second on the reference emulator.
- **NFR-003**: TalkBack reads one sentence for the whole widget. Text and background have a contrast of at least 4.5 to 1 in light and dark.
- **NFR-004**: All of it works at 320 dp, with 200% text, by keyboard and with TalkBack, in English and Vietnamese, light and dark.

## Success Criteria *(mandatory)*

- **SC-001**: After each of the changes named in the design, the widget is right within 5 seconds on an emulator.
- **SC-002**: In a search of the widget's views after sign-out, none of the test values is found.

## Assumptions

- Phases 2 and 4 are built.
- Times are up to an hour old, because Android limits how often a widget is renewed. No exact alarm is used for it.

## Out of Scope

- Photos of friends (J15, a question for the owner), several kinds of widget, buttons for starting a workout, and a widget for the lock screen.
