# Feature Specification: Running GPS Tracker

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed line by line.

**Created**: 2026-12-25

**Feature ID**: F12

**Input**: F12 in the [feature catalog](../../docs/FEATURE_CATALOG.md) and the [shared Phase 4 design](../phase-4-design.md), which takes precedence over this file. T1 to T16 are its decisions, G1 to G21 its rules, K1 to K10 and S1 to S2 its rules for Android and the shell.

## Objective

Let a person record a run with the phone in a pocket and the screen off, keep what was recorded whatever happens to the phone, and look back at it privately. What the phone did not measure is shown as missing, never guessed.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Start a run, or learn why it cannot start (Priority: P1)

**Why this priority**: Most failures of a run tracker begin with a permission or a switch that nobody mentioned.

**Independent Test**: On a phone with airplane mode on, go through each state of permission and location switch and start a run.

**Acceptance Scenarios**:

1. **Given** the location was never allowed, **When** the run screen opens, **Then** it says why the precise location is needed before Android asks, and nothing is asked until "Start run" is tapped.
2. **Given** the person allows the precise location, **When** they tap "Start run", **Then** a run is recorded, also in airplane mode.
3. **Given** the person allows only the approximate location, **When** they start, **Then** no run exists, and the app says that the precise location is needed and offers the app settings.
4. **Given** the person refuses, **When** they return, **Then** no run exists, adding a run by hand is offered, and the rest of the app works.
5. **Given** Android does not ask again, **When** they start, **Then** the app says where to allow it and opens the app settings.
6. **Given** location is switched off, **When** the run screen opens, **Then** it says so before the start and opens the location settings. **When** the person comes back with location on, **Then** the start button is there without another tap.
7. **Given** a phone without a GPS receiver, **When** the run screen opens, **Then** there is no start button, and adding a run by hand is offered.
8. **Given** notifications are refused, **When** a run starts, **Then** it is recorded, and the app has said that the run will not be visible outside the app.
9. **Given** battery saver would stop GPS with the screen off, or Android restricts the app in the background, **When** the run screen opens, **Then** a warning says so, and starting is still possible.
10. **Given** another activity is being recorded, **When** the person starts a run, **Then** nothing starts, and the app says why.

---

### User Story 2 - Follow, pause and finish a run (Priority: P1)

**Why this priority**: It is the feature.

**Independent Test**: Replay a known route on an emulator with pauses, and compare time, distance and splits.

**Acceptance Scenarios**:

1. **Given** a run, **When** positions arrive, **Then** time, distance, current pace, average pace and the last full kilometre are shown and change without a tap.
2. **Given** no position yet, **Then** the distance reads as not available and not as 0, and the screen says that it waits for GPS.
3. **Given** a paused run, **When** the person moves and resumes, **Then** neither time nor distance of the pause counts, and the two parts are not joined.
4. **Given** a steady route of 3 m a second for 400 s, **Then** distance is 1,200 m within 1 m, average pace 5:33 /km, and the first split 1,000 m in 333 s within 1 s.
5. **Given** standing still with a position that moves by less than the smallest step, **Then** no distance is added and current pace is not shown.
6. **Given** single positions that are wrong by hundreds of metres, **Then** they add no distance. **Given** the first position was wrong, **Then** recording goes on after at most 5 later positions. The jump is not counted if the error is 100 m or more; a smaller one adds at most its own length, once.
7. **Given** a signal gap of 2 minutes, **Then** time goes on, no distance is added, average pace leaves the gap out, and the kilometre is marked.
8. **Given** a run, **When** "Finish" is tapped, **Then** the app asks to save or discard. Saving opens the run. No post, audience or share choice appears.
9. **Given** the person discards after a second question, **Then** nothing of the run remains in the database, including its route.
10. **Given** a run is open, **When** the person uses any tab, **Then** a bar shows it and leads back. The back gesture never ends a run.
11. **Given** quick repeated taps on any button, **Then** one action happens.
12. **Given** the session ends by itself during a run, **Then** recording goes on, and the run can be finished from the welcome screen.
13. **Given** 24 hours of active time, **Then** the run is paused and can be saved or discarded.
14. **Given** a run paused for 20 minutes, or for 3 days, **When** it is finished, **Then** it ends at the moment of the pause and shows no time as not recorded.

---

### User Story 3 - Record with the screen off (Priority: P1)

**Independent Test**: On an emulator, replay a 30-minute route with the screen off. On a phone, the [field protocol](./field-protocol.md).

**Acceptance Scenarios**:

1. **Given** a run, **When** the screen is off or the app is swiped away, **Then** points are saved as before.
2. **Given** a running recording, **Then** the notification offers "Pause". **Given** a paused one, **Then** it offers "Resume" and "Finish", and both work without opening the app.
3. **Given** a locked screen that hides private content, **Then** the notification shows no time, distance, pace or number.
4. **Given** a paused or finished run, **Then** the app asks for no position, holds no wake lock, and after finishing has no service.
5. **Given** the database cannot be written, **Then** the notification says that the run is not being saved, and removes this when saving works again.
6. **Given** the service was stopped while the process lives, **When** the app is opened, **Then** recording starts again by itself, and the time in between is shown as not recorded. The same happens within about 75 s when the service ends while the app is open. If it cannot be started, the run is paused.

---

### User Story 4 - Keep the run after an interruption (Priority: P1)

**Independent Test**: Kill the process, restart the emulator, and replace the app during runs. Compare the saved points.

**Acceptance Scenarios**:

1. **Given** Android ended the process, **When** it lets the service start again, **Then** a notification says that the run was interrupted, and nothing is recorded until the app is opened.
2. **Given** the phone restarted or its battery ran empty, **When** it is unlocked, **Then** the same notification appears without opening the app.
3. **Given** an interrupted run, **When** the app opens, **Then** the bar leads to three choices: continue, save what was recorded, discard. The battery help for this phone is beside them.
4. **Given** "Continue run", **Then** the time in between is shown as not recorded, adds neither active time nor distance, and the two parts are not joined.
5. **Given** "Save what was recorded", **Then** the run ends at the last saved moment.
6. **Given** any interruption, **Then** every point that was saved before is still there.
7. **Given** a permission was withdrawn during the run, **When** "Continue run" is tapped, **Then** the checks of User Story 1 run first, and a refusal leaves the run as it is.
8. **Given** a run left open by the earlier version of the app, **When** the new version opens, **Then** it can be continued, saved or discarded. It shows no kilometres, because they were not measured from its beginning.

---

### User Story 5 - Look back at runs (Priority: P2)

**Independent Test**: With invented runs, open the history and each kind of run in airplane mode.

**Acceptance Scenarios**:

1. **Given** finished runs, **When** the history opens, **Then** it lists them newest first and loads more when needed. Without runs, a sentence says so.
2. **Given** a run, **When** it opens, **Then** it shows time, distance, average pace, each kilometre, and in words how long GPS or recording was missing.
3. **Given** a route, **Then** its shape is drawn without a map, and parts separated by a pause or gap are not connected.
4. **Given** a run without distance, **Then** distance and pace read as not available, and no kilometres are listed.
5. **Given** a finished run, **When** weekly totals and goals open, **Then** the run counts once, on the day it started, with its active time and distance.
6. **Given** a watch recorded the same run and it is imported before or after, **Then** only one of the two counts, by default the one recorded here, and the run says when it is not counted.
7. **Given** a planned run, **When** the person taps "Start" in the plan and starts the run, **Then** the plan says "In progress" and no reminder comes, then "Done" after saving. **When** the run is discarded, **Then** the workout is planned again.

---

### User Story 6 - Keep the route private (Priority: P1)

**Independent Test**: Open a run that starts and ends at the same invented place and passes it in the middle.

**Acceptance Scenarios**:

1. **Given** a run opens, **Then** no point within 200 m of its start or end is drawn, also where the run passes there again, and a sentence says so.
2. **Given** that view, **When** the person asks for the whole route, **Then** both ends are marked and a sentence warns about screenshots. **When** the run is opened again, **Then** the ends are hidden again.
3. **Given** any view, **When** "Hide route" is tapped, **Then** no drawing is on the screen.
4. **Given** a run within 200 m, **Then** the first view draws nothing and says why.
5. **Given** the person deletes the route, **When** they confirm, **Then** all its points are gone from the database, also from the saved state of the recorder, while time, distance, pace, kilometres and totals are unchanged.
6. **Given** a run is deleted, **Then** its points and kilometres are deleted with it, and totals change.
7. **Given** any command or event sent to the interface, any request to the server and any log line, **Then** it holds no latitude or longitude.

### Edge Cases

- The clock of the phone is changed during a run. Active time and distance do not change. The end is never before the start.
- A position arrives after a pause but was measured before it. It is refused.
- Two positions have the same time. The second is refused.
- The run crosses midnight or a time zone. It belongs to the day and offset of its start.
- The run crosses the 180th meridian. The drawing stays in one piece.
- A person runs hundreds of laps. The drawing has at most about 3,000 points.
- A person runs on the spot. The drawing does not blow the noise up to a route.
- Location is switched off during a run. The screen says so, and recording goes on when it is on again.
- The app is updated during a run. The run is interrupted, not lost.
- The app is force-stopped. Android shows nothing, and the bar appears at the next opening.
- Sign-out or account deletion is refused while a run is unfinished (R5 of the Phase 1 design).
- Texts are at 200% on a screen of 320 dp. Everything can be reached by scrolling, and numbers wrap.

## Requirements *(mandatory)*

### Functional Requirements

Start:

- **FR-001**: The app MUST check receiver, precise location, location switch, notifications and battery restrictions before a start, and MUST name the first thing that prevents it, with the way to change it.
- **FR-002**: The app MUST explain the use of the location before Android asks, and MUST ask only after a tap on start, resume or continue. It MUST NOT request background location.
- **FR-003**: A failed start MUST leave no run behind. At most one activity can be open.

Recording:

- **FR-004**: Active time MUST use the monotonic clock. Pauses, and time in which nothing was recorded, MUST NOT count.
- **FR-005**: Distance MUST be the sum between accepted neighbouring points of one segment. A pause, signal gap, lost time or jump MUST start a new segment. Nothing MUST be estimated for a gap (G1 to G6).
- **FR-006**: Average and current pace MUST follow G9 and G10, and MUST be not available when they cannot be measured.
- **FR-007**: Each full kilometre and the rest MUST be saved while recording. They MUST add up to the run (G11 to G14), except for a run that an earlier version began.
- **FR-008**: Points, totals, kilometres and the recorder's state MUST be saved together with every batch.
- **FR-009**: A run MUST NOT pause by itself, except after 24 hours of active time.

Android:

- **FR-010**: Recording MUST continue with the screen off and without the interface. The foreground service MUST start only while the app is visible and MUST end with the run.
- **FR-011**: The notification MUST follow K7 and K8 and offer pause while recording, and resume and finish while paused.
- **FR-012**: Position updates and the wake lock MUST stop while paused and after the end.
- **FR-013**: After a lost process, a restart or an update, the app MUST notify about an unfinished run, and MUST offer to continue, save or discard it.
- **FR-014**: The app MUST show battery guidance for the maker of the phone, and MUST say that names can differ.

Looking back:

- **FR-015**: The app MUST list finished runs and show for each the totals, kilometres, missing time and route shape, without a network.
- **FR-016**: A finished run MUST fulfil the planned workout it was started from, and MUST count in totals and goals exactly once, under the statistics rule and the overlap rule.

Privacy:

- **FR-017**: Positions MUST NOT leave the phone, and MUST NOT appear in logs, notifications, server requests or data given to the interface.
- **FR-018**: The first view of a route MUST leave out everything within 200 m of start and end. Showing the whole route MUST be a choice for this one view, and hiding the route MUST always be possible.
- **FR-019**: A person MUST be able to delete a route and keep the run, and to delete the run with its route.
- **FR-020**: Finishing a run MUST NOT open, prepare or suggest a post.

Everywhere:

- **FR-021**: All texts MUST exist in English and Vietnamese. Controls MUST have names for TalkBack, targets of at least 48 dp, and states that are not shown by color alone.

### Key Entities

- **Run**: an activity with source GPS, its missing time and the state of the recorder.
- **Route point**: time, position and accuracy, in a segment. Exists only on the phone.
- **Kilometre (split)**: position in the run, distance, time, pace, and whether something was missing.

## Success Criteria *(mandatory)*

- **SC-001**: On an emulator, a replayed 30-minute route with the screen off is saved with a distance within 2% of the replay and no lost time.
- **SC-002**: In 10 forced stops and 3 restarts during runs, no saved point is missing, and every run can be continued, saved or discarded.
- **SC-003**: In 1,000 generated runs with random gaps, pauses and wrong positions, distance never exceeds what the speed limit allows, never falls, and always equals the sum of the kilometres.
- **SC-004**: A search for coordinates in the generated types, logs of a recorded run and requests finds none.
- **SC-005**: Every state of the run screen has a test in both languages.
- **SC-006**: On each phone to be listed as verified, F1, F2, F3 and F7 of the field protocol are good. **Only the owner can measure this.**

## Known limits

- Outdoor accuracy, battery use and the behavior of phone makers are not measured yet.
- Recording cannot restart by itself after the process ended, because Android does not allow it. After a forced stop there is not even a notification.
- Without the wake lock's effect on real phones being known, a maker's battery manager may still stop recording. The time is then shown as missing.
- The circle that hides start and end can be guessed by someone who recognises the streets from the shape.
- A phone that is lost takes its runs with it. Export comes in Phase 5.
- The battery guidance was not checked on real phones.

## Out of scope

Auto-pause, walking and cycling modes, changing the type of a recorded run, maps, sound, intervals, elevation, heart rate during a run, miles, sharing a run, export of the route, background location.
