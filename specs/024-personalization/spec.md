# Feature Specification: Personalization

**Status**: approved for building by the owner's request of 2026-12-26; not reviewed by the owner.

**Feature Branch**: `024-personalization`

**Created**: 2026-12-26

**Feature ID**: F25

**Input**: "Phần lên bài tập thì làm sẵn 1 số loại theo chỉ số cơ thể BMI, và trang setup của AI coaching thì nên làm theo kiểu Onboarding Flow. [...] Allow users to configure their age, height, weight, fitness experience, workout goals, target muscle groups, preferred activities, weekly workout frequency, reminder schedules, and optional Health Connect integration. [...] Make sensitive information optional, support skipping steps, persist onboarding progress, and allow users to update their preferences later in Settings. [...] Phần AI coaching để qua 1 phần riêng, không để chung trong tập luyện. App nên vào phần tập luyện hơn thay vì bảng tin, vì app không phải kiểu mạng xã hội."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Tell the app about yourself, step by step (Priority: P1)

1. **Given** a person who never saw the steps, **When** the app opens signed in, **Then** the first step opens once by itself. Leaving it is always possible.
2. **Given** any step, **When** the person taps "Skip", **Then** the next step opens and nothing of this step is changed.
3. **Given** step 5, **When** the app is closed, **Then** the training screen offers to go on at step 5 with everything entered before.
4. **Given** the drawing of the body, **When** the person taps the chest, **Then** the chest is chosen in the drawing and in the list below it, which works without the drawing.
5. **Given** the last step, **Then** it shows the BMI (when height and weight are known) and the suggested ready-made plan.

### User Story 2 - Ready-made plans (Priority: P1)

1. **Given** height and weight, **Then** five plans are listed, the one that fits BMI, age, experience and goal first and marked.
2. **Given** no height or weight, **Then** the plans are still there, and the suggestion uses goal and experience.
3. **Given** a plan, **When** the person uses it, **Then** its workouts are in the calendar on the chosen days, at the chosen time, with the chosen reminder. It works offline and without AI.

### User Story 3 - AI coaching has its own place (Priority: P1)

1. **Given** the navigation, **Then** training is first and opens with the app, and AI coaching is a place of its own.
2. **Given** missing values, **When** the person asks for a plan, **Then** the steps with missing values open. Otherwise the values are shown and nothing is typed again.

### User Story 4 - Change it later (Priority: P2)

1. **Given** the settings, **Then** every value can be read, changed and removed.

### Edge Cases

- A phone that used the coach before keeps its values. An older export with values of the coach can still be read.
- Large text, 320 px, TalkBack, dark theme and removed animations.
- No Health Connect on the phone: the step says so and can be left.

## Requirements *(mandatory)*

- **FR-001**: Every value MUST be optional and MUST stay on the phone, except those that the AI coach shows before sending. Age MUST NOT be sent.
- **FR-002**: Progress MUST be saved after every step.
- **FR-003**: Rules (BMI, suggestions, exercises, limits) MUST be in Rust.
- **FR-004**: The app MUST use the BMI limits 18.5, 23 and 25, name them as rough guidance for adults, and never judge.
- **FR-005**: Every ready-made plan MUST use only built-in exercises that fit the equipment and the minutes.
- **FR-006**: Only one plan is active. Using another one asks no less than before: it says that the earlier plan is replaced.
- **FR-007**: The values MUST be part of the export and of "delete all".
- **FR-008**: Target muscles are sent to the AI only when asking for a plan, never with a review.

## Success Criteria

- **SC-001**: All earlier tests pass after the change of the navigation.
- **SC-002**: The flow works on an emulator from the first step to a plan in the calendar.

## Out of scope

Reading height and weight from Health Connect, a history of the weight, and plans for people under 18.
