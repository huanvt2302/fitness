# Feature Specification: Guided Workout and Quick Log

**Status**: approved for building by the owner's request of 2026-12-26; not reviewed by the owner.

**Feature Branch**: `030-guided-workout` | **Created**: 2026-12-26 | **Feature ID**: F32, changes F09, builds on F10 (Health Connect), F11 (history) and F31

**Input**: "Redesign the existing FitnessCircle Gym Workout feature to minimize smartphone interaction during exercise. Support two independent workout modes: Guided Workout (…) and Quick Workout Log (…). Weight, repetitions, and exercise details must be optional rather than mandatory. Do not fabricate unrecorded fitness metrics."

## Objective

Someone who trains should look at the phone as little as possible. Either it leads through the exercises with one tap for each set, or it stays in the bag and the workout is written down afterwards in a few seconds.

## User Scenarios & Testing

### User Story 1 - Guided workout (P1)

**Independent Test**: In airplane mode, start a workout with two exercises, complete every set with one tap, lock the phone during a rest, and finish.

1. **Given** a workout with exercises that is ready, **When** An taps "Start workout", **Then** one exercise fills the screen: name, picture, muscle group, "Set 1 of 3", planned repetitions, and how far the workout is. Nothing asks for a weight or repetitions.
2. **Given** set 1 of 3 with 90 seconds rest, **When** An taps "Complete set", **Then** the set is saved without repetitions and weight, and a large countdown of 90 seconds begins by itself.
3. **Given** a running rest, **When** An taps "+30 s" or "Skip rest", **Then** screen and notification follow. "+30 s" never goes above 15 minutes.
4. **Given** a running rest, **When** it ends, **Then** the phone vibrates or sounds, and the screen shows the next set. No set and no exercise is completed by it.
5. **Given** the last planned set, **When** An completes it, **Then** the exercise counts as completed and the next exercise that is not completed comes after the rest. After the last one, "Finish workout" is the main button. The workout never ends by itself.
6. **Given** any exercise, **When** An taps "Next exercise" or "Previous exercise", **Then** only the shown exercise changes. An exercise that was passed over is not completed.
7. **Given** a tap by mistake, **When** An taps "Undo set", **Then** the last set of this exercise is gone, and its rest too.
8. **Given** an open workout, **When** An taps "Pause", **Then** the time and the rest stop, and "Resume" is the main button.
9. **Given** an open workout, **When** the app is minimized, the screen is locked, the process ends or the phone restarts, **Then** the shown exercise, all sets, the workout time and the end of the rest are right afterwards.
10. **Given** some sets were done, **When** An finishes, **Then** a summary shows the length, the completed exercises and the number of sets. Exercises without a set are not saved. One with fewer sets than planned is shown as "2 of 3 sets", not as completed.
11. **Given** nothing was done, **When** An taps "Finish workout", **Then** the app says that no set was completed, and offers to save only the time, to go on or to discard.
12. **Given** the switch "Keep screen on", **When** it is on, **Then** the screen stays on while the guided workout is in front, and only then. It is off until An turns it on, and the phone remembers it.

### User Story 2 - Quick workout log (P1)

**Independent Test**: In airplane mode, enter a workout of yesterday with date, start and end, and save.

1. **Given** a workout without the phone, **When** An enters date, start and end, **Then** the length is shown at once, and one tap on "Save workout" saves it.
2. **Then** trained muscle groups, a note and one photo can be added, and none is asked for. Exercises, sets, repetitions and weights do not appear.
3. **Given** an end before the start, **Then** it is the next day, and the screen says so. More than 12 hours, an end in the future, or less than a minute are refused with a text at the field.
4. **Given** a saved quick log, **Then** An can change everything in it, remove or exchange the photo, and delete it.
5. **Given** a workout from Health Connect at the same time, **When** An saves, **Then** both are shown as the same one, it counts once, and An can separate them. **When** the import comes later, **Then** the same happens.
6. **Given** a planned gym workout, **When** An chooses "Add a record", **Then** the quick log opens and the plan shows the workout as done after saving.

### User Story 3 - Nothing old is lost (P1)

1. **Given** workouts with repetitions and weights from an earlier version, **When** the app is updated, **Then** they are the same, also one that is still open.
2. **Given** someone who wants to write down weights and repetitions, **Then** "Record weights and repetitions" still starts the earlier screen. In a finished guided workout, they can be added to a set later.
3. **Given** a saved file of an earlier version, **Then** it can be restored. A new file with none of the new things can be read by an earlier version, too. One with them says there that the app is too old.

### Edge Cases

- "Complete set" is tapped twice quickly, or an answer was lost and the request is repeated: one set.
- An exercise without a planned number of sets is completed by its first set, and more can be added.
- An exercise without a rest time: 90 seconds, as in F09. A rest of 0 starts no countdown.
- The rest ended while the app was closed: the screen shows the next set, not a rest.
- Notifications are refused: the countdown is on the screen, and the phone vibrates while the app is open.
- An own exercise has no picture: the muscle group takes its place.
- The photo cannot be read or the phone is full: the form keeps what was entered.

## Requirements

- **FR-001**: A gym workout MUST have one of the types `GUIDED_WORKOUT` and `QUICK_LOG`, or none for a detailed one and for all earlier ones.
- **FR-002**: Repetitions, weight and exercises MUST be optional in the data. A weight without repetitions MUST NOT exist.
- **FR-003**: What was not recorded MUST stay missing. It MUST NOT be filled from the plan, become 0, count as a record, a lifted amount or a suggestion, or be sent to the coach.
- **FR-004**: Only a tap by the person MUST complete a set. An exercise is completed when all its planned sets are. A timer, a move to another exercise and the end of the workout complete nothing.
- **FR-005**: The rest MUST start by itself after a completed set, and MUST be skippable and extendable. Its end MUST be a moment in time, not a counter.
- **FR-006**: The end of a rest MUST be signalled with vibration or sound, also with the screen locked. The notification names no exercise.
- **FR-007**: "Complete set", "Next exercise", "Previous exercise", "Pause" and "Finish workout" MUST be reachable with the thumb and at least 56 dp high, "Complete set" at least 72 dp.
- **FR-008**: Keeping the screen on MUST be a choice, and MUST end with the screen of the workout.
- **FR-009**: The current exercise MUST be stored on the phone, so that a restart shows the same one.
- **FR-010**: A quick log MUST need only date, start and end. Its length MUST be calculated by Rust from them.
- **FR-011**: The photo MUST stay on the phone. It is never uploaded, has no place data, and leaves with its workout, with "Delete my records" and with the account. A saved file contains it.
- **FR-012**: A quick log MUST take part in the search for duplicates of F10 like every own record.
- **FR-013**: Everything MUST work offline. No server MUST change.
- **FR-014**: Notes, photo and times MUST NOT appear in logs.

## Success Criteria

- **SC-001**: One tap for each set. A workout of 6 exercises with 3 sets needs 18 taps and "Finish", with no text to type.
- **SC-002**: A quick log needs date, start and end, then one tap.
- **SC-003**: A database of version 0.13.0 with an open and a finished workout opens with every value unchanged.
- **SC-004**: After a forced stop during a rest, the countdown differs by less than a second from the clock.
- **SC-005**: Both modes work at 320 px width with text at 150 %, in light and dark, in both languages, without sideways scrolling.
- **SC-006**: All earlier tests pass. Those that started a detailed workout choose it by its new button.

## Assumptions

- "Animation" is the change between the two drawings of an exercise that F26 brought. Video is not planned.
- "Predefined routine" is the ready workout of F31, a routine or a planned workout. All can be changed before the start.
- One photo for each workout. It is not a check-in, and nothing asks for it.

## Out of scope

Voice, headphones buttons, a watch, supersets, timed exercises, several photos, and posting a workout photo to friends.
