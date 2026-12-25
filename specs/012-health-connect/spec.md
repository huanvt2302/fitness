# Feature Specification: Health Connect and Watch Data

**Created**: 2026-12-25

**Status**: Approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed line by line.

**Feature ID**: F10, F11

**Input**: The owner's instruction, the [shared Phase 3 design](../phase-3-design.md) and F10 and F11 in the [feature catalog](../../docs/FEATURE_CATALOG.md).

## Objective

Let a person see workouts and steps from a watch or another app beside their own records, counted once, with a clear source, and removable at any time. Everything stays on the phone.

The design is authoritative for types, rules, numbers, texts and decisions H1 to H16. This document says what a person must be able to do and how to check it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Connect and choose what is read (Priority: P1)

**Why this priority**: Nothing is read without it, and it is where trust is won or lost.

**Independent Test**: On an Android 14 or later emulator, connect with all, some and no permissions.

**Acceptance Scenarios**:

1. **Given** no connection, **When** the screen opens, **Then** it names each type with its purpose before Android asks anything.
2. **Given** all types are allowed, **When** Android's sheet closes, **Then** the screen says connected and an import starts.
3. **Given** only Exercise is allowed, **When** a workout is imported, **Then** its distance and heart rate show "not available", never 0, and "Allow more" is offered.
4. **Given** only Steps is allowed, **When** an import runs, **Then** steps appear and no workout does.
5. **Given** nothing is allowed, **When** the sheet closes, **Then** the app stays usable and offers to open Health Connect.
6. **Given** Heart rate is allowed later, **When** the next import runs, **Then** workouts of the last 30 days get their average.
7. **Given** Android's sheet closes and the app comes to the front at the same moment, **Then** one import runs with the new permissions, and no error is shown.

### User Story 2 - Import without duplicates (Priority: P1)

**Why this priority**: It is the exit condition of Phase 3.

**Independent Test**: Import synthetic records three times and compare the list and the totals.

**Acceptance Scenarios**:

1. **Given** five workouts in 30 days, **When** three imports run, **Then** there are five workouts, and the second and third add 0.
2. **Given** an import that stops after the first page, **When** it runs again, **Then** the result is the same as without the stop.
3. **Given** a token that has expired, **When** an import runs, **Then** 30 days are read again without duplicates, and older imports stay.
4. **Given** a workout imported without heart rate, **When** the watch app writes it two days later, **Then** the next import shows it, although the workout itself did not change.
5. **Given** a workout deleted in the other app, **When** the next import runs, **Then** it is gone here. With the person's notes it stays and says why.
6. **Given** an imported workout that the person deleted here, **When** 30 days are read again, **Then** it does not come back.
7. **Given** an invalid record, **When** an import runs, **Then** the others are imported and the number of skipped ones is shown.
8. **Given** airplane mode, **When** any of this is done, **Then** it works the same.

### User Story 3 - Count one workout once (Priority: P1)

**Why this priority**: A run recorded by phone and watch would otherwise double the totals.

**Independent Test**: Create overlapping sessions in both orders and read the weekly total.

**Acceptance Scenarios**:

1. **Given** a run recorded here and the same run from a watch, **When** both exist, **Then** the total counts the one recorded here, whichever came first.
2. **Given** two imports of one workout, **When** one has more values, **Then** that one counts.
3. **Given** a shared time of exactly 50% of the shorter workout, **Then** they are one. At 49% they are two.
4. **Given** a merged pair, **When** the person taps "Count separately", **Then** both count, and stay so after three more imports and a full reading.
5. **Given** a separated pair, **When** the person taps "Count as one", **Then** one counts again.
6. **Given** two overlapping workouts recorded here, **Then** both count.
7. **Given** the counted workout is deleted, **When** two others were linked to it and match each other, **Then** exactly one of them counts.
8. **Given** a run recorded here and two imports of it, **When** the person separates one import and the other import or the run changes later, **Then** the other import is still not counted.

### User Story 4 - See where data comes from (Priority: P2)

**Why this priority**: The person must be able to judge a value and find the app that sent it.

**Independent Test**: Import records with and without app name and device, and open their details.

**Acceptance Scenarios**:

1. **Given** a workout from a watch, **When** its details open, **Then** app, device, "Watch" and time of import are shown.
2. **Given** no device or app name, **Then** the package name is shown and no device is invented. A workout whose import row was removed by an earlier version is shown as from "Health Connect" and deleted there.
3. **Given** imports from two apps, **When** the Health Connect screen opens, **Then** both are listed with their number of workouts.
4. **Given** no workout was found, **Then** the screen says to check the watch's app.

### User Story 5 - Stop and remove (Priority: P1)

**Why this priority**: Phase 3 ends only when permissions can be withdrawn safely.

**Independent Test**: Withdraw permissions in Health Connect, disconnect with both choices, and search the database file.

**Acceptance Scenarios**:

1. **Given** Heart rate is withdrawn, **When** an import runs, **Then** stored averages stay, new workouts have none, and the rest is imported.
2. **Given** all permissions are withdrawn, **When** the app opens, **Then** it does not crash, imported data stays, and the screen says that permission is off.
3. **Given** a connection, **When** the person disconnects and keeps the data, **Then** nothing more is read, also with the Android permission still on.
4. **Given** a connection, **When** the person deletes imported data and confirms, **Then** imported workouts, their notes and steps are gone, own records stay, and nothing returns by itself.
5. **Given** a running import, **When** the person disconnects, **Then** no later page is saved.
6. **Given** deleted imported data, **When** the person connects again, **Then** the last 30 days are imported again.
7. **Given** a second account on the same phone, **When** it signs in, **Then** it is not connected and imports nothing.

### User Story 6 - Phones without a ready Health Connect (Priority: P2)

**Why this priority**: Android 9 to 13 are supported and lack it at first.

**Independent Test**: Show each state with an invented core; check an Android 9 emulator without the app.

**Acceptance Scenarios**:

1. **Given** Health Connect is missing or outdated, **When** the screen opens, **Then** it offers the store page and nothing else is blocked.
2. **Given** no store on the phone, **When** the button is tapped, **Then** a text says what to do.
3. **Given** the person returns after installing it, **Then** the screen shows the new state without a restart.

### Edge Cases

- The app leaves the front during an import: saved parts stay, permission is not reported as withdrawn, and the next opening tries again.
- The clock is set back: an automatic import is due, not blocked.
- A full reading returns nothing although workouts are known: nothing is deleted.
- An answer without any step day: stored days stay.
- A workout near the 30-day edge is missing: it is not treated as deleted.
- An empty next-page mark ends the reading.
- A day without steps shows "not available", not 0. A real 0 shows 0.
- An imported workout crosses midnight: it belongs to the local day of its start.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The app MUST explain each type before asking, and ask only for exercise, distance, heart rate and steps, read only.
- **FR-002**: Each refused type MUST disable only what needs it.
- **FR-003**: An import MUST read only while the app is open: automatically at most every 15 minutes, or on a tap.
- **FR-004**: Repeating or interrupting an import MUST NOT create duplicates or lose data.
- **FR-005**: The first import, an expired token and a newly allowed type MUST read the last 30 days.
- **FR-006**: Every import MUST read the workouts of the last 7 days again.
- **FR-007**: Deletions at the source MUST be followed, except for workouts with the person's notes.
- **FR-008**: People MUST be able to delete an imported workout here. It MUST NOT return until imported data is deleted.
- **FR-009**: Overlapping workouts MUST be counted once by the rule in the design, in either order of arrival.
- **FR-010**: The person MUST be able to separate and merge a pair, and later imports MUST respect it.
- **FR-011**: Imported workouts MUST show their source. Missing facts MUST be shown as missing.
- **FR-012**: Imported workouts MUST allow only notes to be changed here, with the error `source`/`locked` of Phase 2 for anything else.
- **FR-013**: Steps MUST be Health Connect's daily totals for at most the last 30 days, and earlier imported days MUST stay.
- **FR-014**: Disconnecting MUST stop imports for this account at once, and offer to keep or delete imported data.
- **FR-015**: Deleting imported data MUST be possible in every state, and MUST be confirmed in words.
- **FR-016**: Missing or outdated Health Connect MUST be explained with the next step.

### Non-Functional Requirements

- **NFR-001**: No health value, app name or device MUST appear in a log or leave the phone.
- **NFR-002**: Every state MUST have English and Vietnamese texts, work at 320 dp and 200% text, and have names for TalkBack.
- **NFR-003**: All rules MUST be tested without a device. Kotlin MUST only read and forward.

### Key Entities

- **Connection**: whether this account reads from Health Connect, and up to where.
- **Imported record**: which app and device a workout came from.
- **Daily steps**: one total for a local day.
- **Link**: two sessions of the same activity, of which one counts.

## Success Criteria *(mandatory)*

- **SC-001**: Three imports of the same data give the same list and totals as one.
- **SC-002**: Withdrawing any combination of the four permissions causes no crash and no lost record.
- **SC-003**: After deletion, no imported value is found in the database file or its journal.
- **SC-004**: Every scenario above passes with synthetic records. None is reported as proof for a real watch.

## Assumptions and exclusions

- Out: writing to Health Connect, routes, background and older data, sleep, weight and other types, direct connections to a watch, sharing imported values.
- "All activity history" can be deleted with the local data deletion of Phase 5; here only imported data.
- The [unproven points](../phase-3-design.md#what-stays-unproven) stay open until a person tests with a watch and with Android 9 to 13.
