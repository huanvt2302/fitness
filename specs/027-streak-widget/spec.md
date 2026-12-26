# Feature Specification: Companion on the Home Screen, and Colors of a Streak

**Status**: approved for building by the owner's request of 2026-12-26; not reviewed by the owner.

**Feature Branch**: `027-streak-widget` | **Created**: 2026-12-26 | **Feature ID**: F29, builds on F17 and F26

**Input**: "Hình ảnh khi thêm vào màn hình chính của điện thoại phải có pet, và đổi màu nếu giữ streak lâu để user nhìn vào có động lực."

It changes [016-widget](../016-widget/spec.md): the widget shows the companion until it is turned off. Week and next workout still appear only after they were turned on.

## User Scenarios & Testing

### User Story 1 - The companion on the home screen (P1)

1. **Given** the widget is added, **Then** it shows the animal of now, the weeks in a row, and how many training days this week still needs.
2. **Given** a small widget, **Then** it shows the animal above the streak. **Given** a low one, **Then** the animal and two lines.
3. **Given** the companion is turned off, or the person signs out, or the data cannot be read, **Then** the animal and the color are gone.

### User Story 2 - A longer streak has another color (P1)

1. **Given** 1, 2, 4, 8 or 12 good weeks in a row, **Then** the background is green, blue, violet, crimson or gold, on the widget and behind the animal in the app. Without a streak it is plain.
2. **Given** this week does not count yet, **Then** the streak of the weeks before stays until the week is over.
3. **Given** a week that ended with fewer than two training days, **Then** the streak begins again. Level and animal stay.
4. **Given** the screen of the companion, **Then** it shows all colors, from which week on, and which one is on now.

## Requirements

- **FR-001**: A good week is the one of F26: workouts on two different days. More days MUST NOT earn more, and the app MUST NOT ask for a daily streak.
- **FR-002**: Streak and color MUST be calculated in Rust from the records on the phone, also for past activities that are added or deleted later.
- **FR-003**: Text on each color MUST have a contrast of at least 4.5 to 1. The number of weeks is always written too, so that nobody has to tell colors apart.
- **FR-004**: No text on the widget says that the person failed.

## Success Criteria

- **SC-001**: All earlier tests pass.
- **SC-002**: On an emulator, the widget changes its color within seconds after a workout completes the needed week.

## Out of scope

The animal as the icon of the app, choosing a color, movement on the widget, and a notification before a streak ends.
