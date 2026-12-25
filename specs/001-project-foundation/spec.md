# Feature Specification: Project Foundation and Technical Validation

**Feature Branch**: `001-project-foundation`

**Created**: 2026-12-25

**Status**: Draft, awaiting product-owner approval

**Feature ID**: Phase 0 (enables F01 to F15)

**Input**: Section 13, Phase 0, and section 21 of the FitnessCircle master specification.

## Objective

Prove that the riskiest parts of FitnessCircle work on Android before building the product, and leave a small, tested starting point. The people served by this phase are the product owner, who decides whether to continue, and the developers who build on the result.

Written by hand from the Spec Kit v1.5.1 template, because Spec Kit is not installed yet.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Open a working app (Priority: P1)

The product owner installs a development build on an Android phone or emulator, opens it and sees a screen whose content comes from the app's core.

**Why this priority**: Everything else depends on the app building and starting.

**Independent Test**: Install the build on a clean emulator and open it.

**Acceptance Scenarios**:

1. **Given** a clean emulator, **When** the build is installed and opened, **Then** the first screen shows the app version reported by the core.
2. **Given** the open app, **When** an invalid request is sent to the core, **Then** the screen shows a translated, recoverable error and the app stays open.
3. **Given** a developer computer prepared with the written steps, **When** the documented command is run, **Then** it produces an installable build.

---

### User Story 2 - Keep records on the phone (Priority: P1)

A test record saved on the phone is still there after the app is closed, restarted or updated, without internet.

**Why this priority**: Offline records are the base of all fitness features.

**Independent Test**: Save a record in airplane mode, force-stop the app and open it again.

**Acceptance Scenarios**:

1. **Given** airplane mode, **When** a record is saved and the app is force-stopped, **Then** the record is present at the next start.
2. **Given** a database from the previous version, **When** the new version starts, **Then** the data is migrated and kept.
3. **Given** two accounts, **When** the second is active, **Then** the first account's records cannot be read through the app.

---

### User Story 3 - Read permitted health data (Priority: P2)

A tester grants or refuses individual health permissions and sees synthetic exercise records imported once only.

**Why this priority**: Health and watch data are P0 and depend on other companies' apps.

**Independent Test**: Insert synthetic records in Health Connect on an emulator and import twice.

**Acceptance Scenarios**:

1. **Given** synthetic records and permission, **When** import runs twice, **Then** each record exists once with its source.
2. **Given** permission for exercise but not heart rate, **When** import runs, **Then** the session is imported and heart rate is shown as unavailable.
3. **Given** a phone without Health Connect, **When** the screen opens, **Then** the app explains this and continues to work.

---

### User Story 4 - Keep recording with the screen off (Priority: P2)

A tester starts a recording, turns the screen off and moves. The recording continues, and can be recovered after an interruption.

**Why this priority**: This is the highest technical risk and may change the architecture.

**Independent Test**: Replay a synthetic route on an emulator, then complete one outdoor recording on a physical phone.

**Acceptance Scenarios**:

1. **Given** an active recording, **When** the screen is off for 30 minutes, **Then** samples continue to be saved and the notification stays visible.
2. **Given** an active recording, **When** the interface is destroyed and reopened, **Then** the same recording is shown with no lost samples.
3. **Given** an active recording, **When** the process is killed, **Then** the next start offers recovery, and the missing time is marked as a gap.
4. **Given** a finished recording, **When** it is saved, **Then** location updates and the notification stop.

---

### User Story 5 - Receive a reminder offline (Priority: P3)

A tester schedules a reminder and receives it without internet, including after a restart.

**Why this priority**: The function is needed in Phase 2 and has a known fallback.

**Independent Test**: Schedule reminders in airplane mode, restart the device and record arrival times.

**Acceptance Scenarios**:

1. **Given** airplane mode, **When** the scheduled time arrives, **Then** one reminder appears.
2. **Given** a scheduled reminder, **When** its time is edited, **Then** only the new reminder appears.
3. **Given** a scheduled reminder, **When** the phone restarts or changes time zone, **Then** the reminder follows the correct local time.

---

### User Story 6 - Keep a photo private (Priority: P2)

A synthetic image is uploaded and can be retrieved by a permitted person, and not by anyone else.

**Why this priority**: The first product phase depends on private media.

**Independent Test**: Run the upload and access test locally with three test accounts.

**Acceptance Scenarios**:

1. **Given** an uploaded image, **When** a permitted account requests it, **Then** it is displayed.
2. **Given** the same image, **When** an unrelated or signed-out caller requests it, **Then** the answer does not reveal that it exists.
3. **Given** a previously issued link, **When** more than 60 seconds pass, **Then** the link no longer works.
4. **Given** an image with location metadata, **When** it is stored, **Then** the metadata is gone.

---

### User Story 7 - Trust each change (Priority: P1)

A developer proposes a change and learns whether formatting, tests, contracts and the Android build are healthy.

**Why this priority**: Later phases rely on these gates.

**Independent Test**: Run the checks on a correct change and on one with a deliberate fault of each kind.

**Acceptance Scenarios**:

1. **Given** a correct change, **When** the checks run, **Then** all pass.
2. **Given** a formatting fault, failing test or outdated contract type, **When** the checks run, **Then** the matching check fails.

### Edge Cases

- The user refuses a permission permanently.
- Location is turned off, or no good signal arrives, during a recording.
- The clock or time zone changes during a recording.
- Storage is full while saving.
- The health change marker has expired.
- An upload stops halfway and is repeated.
- The device uses 16 KB memory pages.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The project MUST produce an installable Android build from documented steps.
- **FR-002**: The interface MUST exchange typed requests, results and errors with the core.
- **FR-003**: The app MUST save and migrate local records without internet.
- **FR-004**: Local records MUST be separated by account.
- **FR-005**: The app MUST report whether health data is available and which permissions are granted.
- **FR-006**: Health import MUST be repeatable without duplicates and MUST keep the source of each record.
- **FR-007**: Recording MUST continue independently of the interface after an explicit start.
- **FR-008**: Recording MUST save samples as it runs, and MUST support pause, resume, finish and recovery.
- **FR-009**: Reminders MUST work offline and MUST be replaced, not added, when edited.
- **FR-010**: Private media MUST be returned only after a permission check on each request.
- **FR-011**: Stored images MUST contain no location metadata.
- **FR-012**: Automated checks MUST cover formatting, code quality, tests, contract drift, dependency security and the Android build.
- **FR-013**: Each validation MUST record its environment, method, result, limits and resulting decision.

### Non-Functional Requirements

- **NFR-001**: No secret, health value or precise location appears in logs or the repository.
- **NFR-002**: Startup time, memory, build size, build time and recording battery use are measured and recorded. They have no target in this phase.
- **NFR-003**: Native libraries work on devices with 16 KB memory pages.
- **NFR-004**: Interface text used in this phase exists in English and Vietnamese.

### Business Rules

- **BR-001**: Only synthetic health records, routes and images are used in automated tests.
- **BR-002**: Recording never begins without a user action.
- **BR-003**: An emulator result is never reported as proof for a physical phone.
- **BR-004**: No paid service is created.

### Key Entities

- **Test record**: a minimal activity saved to prove storage.
- **Recording**: an active session with its state, samples and gaps.
- **Imported record**: an external record with its identifier and source.
- **Validation result**: the evidence and decision for one risk.

## Dependencies

- Approval of decisions D1, D2 and D3 in the [roadmap](../../docs/ROADMAP.md#open-decisions).
- D4, a physical Android phone, for part of User Story 4.

## Out of Scope

- Sign-in screens, profiles, friends, feed and any other product feature.
- Final visual design.
- Watch compatibility claims.
- Production hosting, publishing and release signing.

## Success Criteria *(mandatory)*

- **SC-001**: All eight planned validations have a recorded result and a decision.
- **SC-002**: A person following only the written steps can produce and open the app.
- **SC-003**: A saved record survives 20 consecutive forced restarts.
- **SC-004**: Importing the same synthetic set three times leaves the record count unchanged after the first.
- **SC-005**: A 30-minute recording with the screen off completes on at least one physical phone, with battery use recorded.
- **SC-006**: All unauthorized image requests in the access test are refused.
- **SC-007**: Every check fails on its deliberate fault and passes after correction.

## Assumptions

- Development happens on the inspected Mac with an Apple processor.
- An emulator is enough for User Stories 1, 2, 3 and 5 in this phase.
- If no physical phone is available, SC-005 stays open and Phase 4 cannot start. Phases 1 and 2 can.
