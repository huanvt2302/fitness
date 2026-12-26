# Feature Specification: Workouts That Are Ready

**Status**: approved for building by the owner's request of 2026-12-26; not reviewed by the owner.

**Feature Branch**: `029-ready-workouts` | **Created**: 2026-12-26 | **Feature ID**: F31, builds on F09 and F25

**Input**: "Hiện tại khi tập gym không có lên bài tập, gợi ý bài mà phải tự thêm. Vì ứng dụng mình là coaching nên mong muốn sẽ setup bài sẵn theo chỉ số của user. User có thể tự tùy chỉnh, chứ không phải đợi user tự thêm bài vào."

## User Scenarios & Testing

### User Story 1 - A gym workout has its exercises before it starts (P1)

1. **Given** a person without a plan, **When** they tap "Gym workout", **Then** they see a whole workout with sets, repetitions and rest, chosen by BMI, age, goal, experience, equipment, minutes and target muscles. The clock starts only when they tap "Start".
2. **Given** a last workout with the exercises of day A, **Then** day B comes first.
3. **Given** a plan with a workout for today, **Then** that workout is shown, and starting it counts for the plan. **Given** a plan and a day without a workout, **Then** the day of the plan that was done longest ago is shown.
4. **Given** a planned gym workout without exercises, **Then** it gets suggested ones.
5. **Given** nothing is planned today, **Then** the training screen shows the suggested workout.
6. **Given** values are missing, **Then** careful ones are used (beginner, own body weight, 45 minutes), and the screen says what is missing and leads there.

### User Story 2 - Change it (P1)

1. **Given** the suggested workout, **Then** the person can change sets, repetitions and rest, exchange, remove, add and move exercises, or choose another suggested workout.
2. **Given** a change of a workout from a plan, **Then** it counts for this workout only, and the screen says so.
3. **Given** someone who wants to begin with nothing, **Then** that is still possible. An open workout without exercises offers the suggested ones.

## Requirements

- **FR-001**: The choice MUST be made in Rust by the rules of F25, on the phone, offline and without AI.
- **FR-002**: Only exercises that fit the equipment MUST be suggested.
- **FR-003**: A weight MUST be suggested only from what the person lifted before or from the coach. For a first time the app says how to find one, and never guesses it from the body.
- **FR-004**: Nothing is saved before the person starts.
- **FR-005**: Texts are suggestions. A day without training is not called a failure.
- **FR-006**: The order of exercises MUST be changed by dragging three lines in front of them. A tap on the lines and the arrow keys do the same, for people who cannot drag.

## Success Criteria

- **SC-001**: All earlier tests pass, those that started a gym workout with one tap adapted to the new screen.
- **SC-002**: On an emulator, a person without a plan reaches the first set of a suggested workout with two taps.

## Out of scope

Warm-up, cardio exercises, first weights from a strength test, and saving a changed workout back into the plan.
