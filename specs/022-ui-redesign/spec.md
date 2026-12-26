# Feature Specification: UI Redesign

**Status**: the owner asked on 2026-12-26 to define, plan and implement it; this text was not reviewed by the owner.

**Feature Branch**: `022-ui-redesign`

**Created**: 2026-12-26

**Input**: "Redesign the FitnessCircle Android app using a premium Modern Minimalist and Soft UI design system, inspired by the attached reference images. [...] Create an original fitness-oriented visual identity rather than copying the reference UI exactly. Preserve all existing functionality, business logic, Rust backend, Tauri integrations, and API contracts. Use GitHub Spec Kit to define, plan, and implement the UI redesign incrementally."

**Not received**: the reference images did not arrive with the message. The design follows the written requirements only.

## Objective

The same app, calmer and easier to read at a glance: one visual language on every screen, with the numbers of a workout as the largest thing on it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See the week at a glance (Priority: P1)

**Independent Test**: Open the Activity tab with records of this week.

1. **Given** workouts this week, **When** the tab opens, **Then** their number and time stand in one large card at the top, with a ring when there is a weekly goal.
2. **Given** nothing is being recorded, **When** a person wants to start, **Then** gym, run and timer are tiles in one grid, the gym largest.
3. **Given** something is being recorded, **Then** its running time comes first and nothing else can be started, as before.

### User Story 2 - Recognize the same app on every screen (Priority: P1)

**Independent Test**: Go through every route in both themes.

1. **Given** any screen, **Then** ground, cards, buttons, fields, lists and headings come from the same tokens and components.
2. **Given** a tab, **Then** the navigation floats as a rounded bar above the content, and the last entry can still be scrolled clear of it.
3. **Given** a question or a menu, **Then** it slides up as a sheet and closes by the cancel button, the back gesture, a tap beside it, or pulling it down.

### User Story 3 - Use it with large text, TalkBack or reduced motion (Priority: P1)

**Independent Test**: 320 dp with text at 200%; the setting "remove animations".

1. **Given** the largest text, **Then** grids become one column and nothing is cut off.
2. **Given** animations are switched off in Android, **Then** nothing moves.
3. **Given** TalkBack, **Then** names, roles and order of reading are as good as before.

### Edge Cases

- Dark theme: shadows are not visible there, so cards differ by brightness.
- An uneven number of tiles: the last one takes the whole row.
- A person taps during an animation: the tap counts, and closing twice does nothing.
- A phone with a gesture bar, with three buttons, or with a cut-out: nothing lies under them.

## Requirements *(mandatory)*

- **FR-001**: Color, radius, shadow and motion MUST be tokens in `app.css`. Screens MUST NOT contain their own colors, apart from Google's sign-in button, whose look Google prescribes.
- **FR-002**: Light: light-gray ground, white cards, charcoal pill-shaped main buttons, mint and teal as accents with subtle gradients. Dark: the same roles.
- **FR-003**: Cards MUST have corners of 16 to 24 px and a soft shadow instead of a border.
- **FR-004**: Every route MUST use the shared components.
- **FR-005**: Text MUST reach 4.5:1 and the edges of fields and switches 3:1 in both themes, checked by a test.
- **FR-006**: Every control MUST be at least 48 dp high.
- **FR-007**: Movement MUST be short (at most 300 ms) and MUST stop with "remove animations".
- **FR-008**: No command, type, text key with a changed meaning, Rust, Kotlin or API route may change. Android's color resources may follow the new tokens.
- **FR-009**: No new dependency and no loaded font.

## Success Criteria

- **SC-001**: All interface tests pass. Tests change only where they describe the look itself.
- **SC-002**: `git diff` shows no change in `crates/`, `services/` or IPC bindings.
- **SC-003**: At 320 dp and 200% text no main screen is wider than the display.

## Out of scope

New functions, other texts, the app icon, pictures or illustrations, and a tablet layout.
