# Feature Specification: For Women and Men, and Simpler Screens

**Status**: approved for building by the owner's request of 2026-12-26; not reviewed by the owner.

**Feature Branch**: `026-everyone-and-simpler` | **Created**: 2026-12-26 | **Feature IDs**: F28

**Input**: "Hãy cá nhân hóa cho cả nam và nữ, hiện tại chỉ có nam. Và rà soát lại xem những tính năng nào không cần thiết thì ẩn bớt, vì nhìn UI sẽ rất nhiều thứ khó dùng."

## User Scenarios & Testing

### User Story 1 - Pictures for women and men (P1)

1. **Given** someone chose female or male, **Then** every picture of a built-in exercise shows a woman or a man.
2. **Given** no choice, **Then** women and men appear in turn, always the same for one exercise.
3. **Given** the choice is changed or removed, **Then** the pictures follow at once.

### User Story 2 - One clear next step (P1)

1. **Given** the training screen, **Then** it begins with today, offers one large way to start, and has three links: plan, exercises, progress.
2. **Given** another way to train is wanted, **Then** it is behind "Other ways to train".
3. **Given** nothing was recorded yet, **Then** there is no empty list.

### User Story 3 - Short settings (P1)

1. **Given** the settings, **Then** they are a list of rows. Privacy and account have their own screens.

## Requirements

- **FR-001**: The choice MUST be optional, stay on the phone, be part of the export and be deleted with the other personal values.
- **FR-002**: The choice MUST NOT change plans, the BMI, the level or the animal, and MUST NOT be sent to the AI. The app says what it is used for.
- **FR-003**: No function may be removed. Each has one place.
- **FR-004**: The new pictures follow FR-005 of [F27](../025-companion/spec.md).

## Success Criteria

- **SC-001**: All earlier tests pass, changed only where a screen has a new place.
- **SC-002**: The changed screens work at 320 px and with text at 200 %.
