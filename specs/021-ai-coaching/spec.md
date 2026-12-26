# Feature Specification: AI Coaching

**Status**: approved for building by the owner's request of 2026-12-26; not reviewed by the owner.

**Feature Branch**: built on `003-phases-2-to-7`

**Created**: 2026-12-26

**Feature ID**: F22

**Input**: the owner's words are quoted in the [shared design](../phase-8-design.md), which takes precedence over this file.

## Objective

Let a person get a gym plan that fits height, weight, goal and time, and have each workout looked at afterwards. Let the owner choose and pay the AI service.

## User Scenarios & Testing *(mandatory)*

An is a signed-in person. Huan is an administrator. Tests use an invented AI service on this computer.

### User Story 1 - Get a training plan (Priority: P1)

**Why this priority**: It is the request.

**Independent Test**: Fill in the form, save the plan, and compare it with the calendar.

1. **Given** the AI is on, **When** An opens "AI coach" for the first time, **Then** the screen names the service, says what is sent and not sent, and nothing was sent yet.
2. **Given** An agreed, **When** An enters 170 cm, 65 kg, a goal, Monday and Thursday and asks, **Then** a plan with two days appears and nothing is saved yet.
3. **Given** the proposal, **When** An saves it for 4 weeks, **Then** 8 workouts are in the calendar, each with its routine.
4. **Given** an old coach plan, **When** An saves a new one, **Then** the old one ends and finished workouts stay.
5. **Given** the answer has unknown exercises, 50 sets or too few days, **When** it arrives, **Then** it is corrected or refused by the rules K2 to K5.
6. **Given** no connection, **When** An opens the coach, **Then** the saved plan and reviews are there, and asking says that a connection is needed.

### User Story 2 - Have each workout checked (Priority: P1)

**Independent Test**: Finish a workout from the plan with fewer sets than planned.

1. **Given** An switched on "after each workout", **When** An finishes a gym workout, **Then** its page asks once and shows the review.
2. **Given** the switch is off, **When** An finishes, **Then** nothing is sent until An taps the button.
3. **Given** a review with new targets, **When** An taps "Use these targets", **Then** the routine changes, and the next weight is on the coach screen.
4. **Given** the AI proposes 200 kg after 60 kg, **Then** at most 63 kg is shown.
5. **Given** an exercise of the plan was left out, **Then** the review is told that it has no sets.
6. **Given** a custom exercise with a private name, **Then** the name is not sent.

### User Story 3 - Set up the AI (Priority: P1)

Moved from the app to the [administration website](../023-admin-website/spec.md) on 2026-12-26.

**Independent Test**: Use an administrator and another person against an invented service.

1. **Given** Huan is an administrator, **When** Huan opens Settings, **Then** "AI administration" is there. An does not see it, and the server answers 404 to An.
2. **Given** a new key, **When** Huan loads the models, chooses one, saves and tests, **Then** the test says that it works, or why not.
3. **Given** a saved key, **When** Huan opens the screen again, **Then** only its last four characters are shown.
4. **Given** Huan changes the provider or address without a new key, **Then** the server refuses.
5. **Given** Huan switches the AI off, **Then** nobody can send a request, and saved plans stay.

### Edge Cases

- The service changes between agreeing and asking: nothing is sent to it, and the phone asks again for the agreement.
- The daily limit is reached: a text says so, and a failed request does not count.
- The answer comes after 75 seconds: it is refused, and the text advises to try again.
- `AI_SECRET` is missing or changed: the admin screen says what to do.
- The workout was deleted or is still open: no review.

## Requirements *(mandatory)*

- **FR-001**: Nothing MUST be sent before the agreement, and nothing outside C8 ever. A test MUST compare the exact fields.
- **FR-002**: The server MUST NOT store or log values, answers or the key.
- **FR-003**: Every answer MUST pass K2 to K7 before it is shown, and again before it is saved.
- **FR-004**: Only an administrator MUST be able to read or change the settings. Everyone else gets the answer of a missing page.
- **FR-005**: The key MUST be stored encrypted and MUST NOT leave the server except to its own provider and address.
- **FR-006**: Withdrawing the agreement MUST stop all requests at once and keep saved plans.
- **FR-007**: The screens MUST say that this is not medical advice, and MUST NOT judge a body or missed workouts.
- **FR-008**: The height, weight, plan and reviews MUST be in the export and MUST be deleted with the fitness records.
- **FR-009**: All texts in English and Vietnamese. All controls with labels, 48 dp, usable with TalkBack.
- **NFR-001**: The app MUST work as before without a connection and when the AI is off.

## Success Criteria

- **SC-001**: A plan can be made and saved in less than 3 minutes of typing and tapping.
- **SC-002**: The access matrix has no mistake for the new routes.
- **SC-003**: No value and no key is found in the logs or in the database.

## Out of scope

A chat, runs, diet, pictures, a coach that writes by itself, payments, and a separate admin website.
