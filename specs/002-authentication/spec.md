# Feature Specification: Authentication and Onboarding

**Status**: approved for building by the owner's instruction of 2026-12-25, "implement phase 1"; not reviewed line by line.

**Feature Branch**: `002-phase-1-private-social`, shared by all Phase 1 features

**Created**: 2026-12-25

**Feature ID**: F01

**Input**: "implement phase 1", the owner's decision of the same day to sign in with Google only, and the [shared Phase 1 design](../phase-1-design.md), which takes precedence over this file. R1 to R31 are its [settled rules](../phase-1-design.md#rules-settled-by-the-specification-review).

## Objective

Let an adult sign in with their Google account, make a profile and stay signed in. Keep each account's fitness records apart on a shared phone. Every other Phase 1 feature needs this one.

Rules for text and age are in `crates/domain/src/social.rs`. Addresses, error names and storage rules are in the shared design. This document says what a person must experience, and does not repeat them.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Sign in with Google (Priority: P1)

A person taps one button, chooses a Google account in Android's own sheet and is signed in. A new person and a returning person do the same thing.

**Why this priority**: Nothing social works without an account.

**Independent Test**: In a debug build with the local services running, sign in with a token from `services/dev/id-token.py`. The app shows the new-profile screen. On a phone with Google Play services and a Google client ID, do the same with a Google test account.

**Acceptance Scenarios**:

1. **Given** the welcome screen, **When** it opens, **Then** it offers one action, "Continue with Google", and no field for an email address, password or code.
2. **Given** the welcome screen, **When** a new person chooses a Google account, **Then** they are signed in and the new-profile screen opens.
3. **Given** a person with a profile, **When** they choose their Google account, **Then** the signed-in screens open.
4. **Given** Google's sheet, **When** the person closes it, **Then** the welcome screen is unchanged and no error is shown.
5. **Given** a phone without a Google account or without Google Play services, **When** the button is tapped, **Then** the app says that Google sign-in is not available on this phone and what to do about it.
6. **Given** no connection, **When** the button is tapped, **Then** the app says that it is offline and offers another try.
7. **Given** a sign-in in progress, **When** the button is tapped again, **Then** no second sign-in starts.
8. **Given** an identity token that the sign-in service refuses, **When** the answer arrives, **Then** nobody is signed in, and the app says that signing in did not work and can be tried again.
9. **Given** too many attempts, **When** the service refuses another, **Then** the app asks the person to wait.
10. **Given** a build without a sign-in address or Google client ID, **When** the button is tapped, **Then** the app says that sign-in is not available, and stays open.
11. **Given** an account that is being deleted, **When** the person signs in, **Then** the app says "This account is being deleted" and returns to the welcome screen.

---

### User Story 2 - Stay signed in (Priority: P1)

A person signs in once and does not have to do so again each time the app opens.

**Why this priority**: A person who must sign in often will stop using the app, and offline use depends on a kept session.

**Independent Test**: Sign in, force-stop the app, turn on airplane mode and open it. The person is still signed in.

**Acceptance Scenarios**:

1. **Given** a signed-in person, **When** the app is force-stopped and opened again, **Then** they are still signed in.
2. **Given** a signed-in person without a connection, **When** the app opens, **Then** they are signed in and local fitness records can be read and written.
3. **Given** a session that is about to expire, **When** several requests start together, **Then** the session is renewed once and all of them succeed.
4. **Given** a session that the sign-in service has ended, **When** the app tries to renew it, **Then** the welcome screen opens and says that the person must sign in again. Saved social data and pictures are gone. Fitness records and unsent posts remain.
5. **Given** a sign-in service that is unreachable, failing, or answers with something other than a known refusal, **When** the app tries to renew the session, **Then** the person stays signed in.
6. **Given** a session that ended by itself during a run, **When** the run continues, **Then** the recording goes on and is saved to the same account.
7. **Given** that same unfinished run, **When** a different account tries to sign in, **Then** the app refuses and says to finish or discard the run first. The first account may sign in again.
8. **Given** a session that ended by itself while posts were waiting, **When** the same account signs in again, **Then** the posts are still waiting. **When** a different account signs in instead, **Then** they are deleted before that account opens.

---

### User Story 3 - Create a profile as an adult (Priority: P1)

After the first sign-in, the person chooses a username and display name, gives a birth date and accepts the terms.

**Why this priority**: Friends find each other by username, and the beta is for adults only.

**Independent Test**: With an account that has no profile, complete the form. A second account that asks for the same username is refused.

**Acceptance Scenarios**:

1. **Given** an account without a profile, **When** valid details are sent, **Then** the profile is created and the signed-in screens open.
2. **Given** a username in use, **When** the form is sent, **Then** the username field says it is taken and all other values stay.
3. **Given** a birth date that makes the person younger than 18 today, **When** the form is sent, **Then** no profile is created, nothing is sent to the API, and the app explains that the beta is for adults.
4. **Given** a person whose 18th birthday is today, **When** the form is sent, **Then** the birth date is accepted.
5. **Given** a completed form, **When** it is sent, **Then** the request contains a confirmation of adulthood and not the birth date.
6. **Given** terms that are not accepted, **When** the form is sent, **Then** no profile is created and the terms choice is marked.
7. **Given** a request whose answer was lost, **When** the same form is sent again, **Then** the existing profile is returned and no error is shown.
8. **Given** an account without a profile, **When** the app is killed and opened with a connection, **Then** the new-profile screen opens again.
9. **Given** a person without a profile, **When** they do not want to continue, **Then** they can sign out from the new-profile screen.
10. **Given** a stored session and an API that cannot be reached, **When** the app opens, **Then** the new-profile screen does not open, because the app does not know that a profile is missing.

---

### User Story 4 - Keep each account's records apart (Priority: P1)

Two people use the same phone. Neither can see the other's fitness records. The first account to sign in receives the records made before accounts existed.

**Why this priority**: Fitness and health records are sensitive, and the owner may already have test runs.

**Independent Test**: Save records in the Phase 0 app, update, and sign in with account A. The records are there. Sign out and sign in with account B. The list is empty. Sign in with A again. The records are back.

**Acceptance Scenarios**:

1. **Given** records from before sign-in existed, **When** the first account signs in, **Then** that account has all of them, once each.
2. **Given** records moved to account A, **When** account B signs in later, **Then** B starts without any of them.
3. **Given** account A with records, **When** A signs out and B signs in, **Then** no screen, command or Android service gives A's records to B.
4. **Given** account A signs in again, **When** the records open, **Then** all of A's records are there.
5. **Given** the move is in progress, **When** the app is killed, **Then** the next start completes it without losing or repeating a record.
6. **Given** a signed-in person who records a run, **When** the interface is closed, **Then** the recording service saves to the same account's records.
7. **Given** nobody is signed in and no run is unfinished, **When** an Android service asks for the current run, **Then** it gets none, and no records are opened.

---

### User Story 5 - Sign out (Priority: P2)

A person ends their session on this phone, for example before lending it.

**Why this priority**: Required for shared phones. It is second because it is needed less often than signing in.

**Independent Test**: Sign out, inspect the app's private folder, and confirm that session data and social copies are gone and the account's fitness file remains.

**Acceptance Scenarios**:

1. **Given** Settings or the new-profile screen, **When** the person chooses to sign out, **Then** the app asks first, says what is deleted and what stays, and names the number of unsent posts.
2. **Given** a connection, **When** the person confirms, **Then** the session is ended at the sign-in service, session data and social copies on the phone are deleted, and the welcome screen opens.
3. **Given** no connection, **When** the person confirms, **Then** everything on the phone is deleted as above and the welcome screen opens.
4. **Given** an unfinished run, **When** the person signs out, **Then** the app refuses, says to finish or discard the run first, and changes nothing.
5. **Given** a person who has signed out, **When** they press back or reopen the app, **Then** no signed-in screen appears.
6. **Given** sign-out was interrupted by the app being killed, **When** the app opens again, **Then** the person is either fully signed in or fully signed out, and a second sign-out works.
7. **Given** a person who has signed out, **When** "Continue with Google" is tapped, **Then** Google asks which account to use instead of taking the last one.
8. **Given** planned reminders of this account, **When** the person signs out, **Then** they no longer appear on the phone.

### Edge Cases

- The connection is lost after the service accepts a sign-in or profile, but before the answer arrives.
- Google's sheet is open while the phone rotates or Android ends the app. The welcome screen opens again, and signing in can be repeated.
- The app is killed while a renewed session is being saved.
- The person was born on 29 February. They become an adult on 1 March.
- The phone's date is wrong. The age check uses the phone's date.
- The birth date is in the future, impossible, or more than 120 years ago.
- Two phones ask for the same username at the same moment.
- A profile exists, and a different new-profile form arrives, for example from a second phone. The server refuses it, and the app loads the existing profile.
- The terms changed since the app was built. The server refuses the older version, and the app says that it must be updated.
- The Android key that protects the session is lost. The person signs in again and keeps their records.
- Storage is full when the session or the account's records are saved.
- The keyboard covers the active field or its button on a small screen.
- The phone rotates, or the language or text size changes, while the form is filled in.

## Requirements *(mandatory)*

### Functional Requirements

**Signing in**

- **FR-001**: A person MUST be able to sign in with a Google account, and in no other way. The app MUST NOT show a field for an email address, a password or an emailed code.
- **FR-002**: New and returning people MUST use the same action. What opens next depends only on whether a profile exists.
- **FR-003**: Closing Google's sheet MUST change nothing and MUST NOT count as an error (R1).
- **FR-004**: When the phone has no Google account or no Google Play services, the app MUST say so and say what to do (R1).
- **FR-005**: Each sign-in MUST use a new random value that the sign-in service checks, so that a token from another attempt is refused.
- **FR-006**: Offline, a refused identity token, too many attempts and missing build settings MUST each give their own message.

**Staying signed in**

- **FR-007**: A session MUST survive app restarts, phone restarts and loss of connection.
- **FR-008**: A session MUST be renewed without the person's action, by one renewal at a time. A renewed session MUST be saved before it is used.
- **FR-009**: Only the refusals listed in R2 MUST end a session. Lost connections, server failures, "too many requests" and unknown answers MUST NOT.
- **FR-010**: When a session ends by itself, the app MUST delete the tokens, the social cache and saved pictures at once, keep the fitness records and unsent posts, open the welcome screen and explain why (R4).
- **FR-011**: While a run is unfinished, the account's records MUST stay open to the recording service, and no other account may sign in. Before another account opens, the first one's unsent posts and drafts MUST be deleted (R4).

**Profile**

- **FR-012**: The app MUST show the new-profile screen only after the server has answered that the account has no profile (R6).
- **FR-013**: A profile MUST have a unique username, a display name, a confirmation of adulthood and the accepted version of the terms.
- **FR-014**: The app MUST refuse anyone younger than 18 on the phone's current date. The birth date MUST stay on the phone, MUST NOT be stored, and MUST NOT appear in a request or log.
- **FR-015**: The server MUST refuse a profile without a confirmation of adulthood, or with a terms version other than the current one (R15).
- **FR-016**: Repeating the same profile request MUST return the first result. A username in use MUST be reported at its field.
- **FR-017**: The terms MUST be readable before they are accepted, in both languages, and marked as a draft.
- **FR-018**: A new profile MUST start with the audience "only me". The screen MUST say that the username cannot be changed later in this version.

**Records on the phone**

- **FR-019**: Each account MUST have its own records, and at most one account's records MUST be open.
- **FR-020**: Records from before sign-in MUST move, complete and only once, to the first account that signs in. Stopping or repeating the move MUST be safe (R7).
- **FR-021**: Android services MUST use the open account's records without a window, and MUST find nothing when no account is open.

**Signing out**

- **FR-022**: Signing out MUST delete session data, drafts, posts waiting to be sent, saved pictures and social copies, forget the active account and cancel its alarms, with or without a connection. Fitness records MUST stay (R5).
- **FR-023**: Signing out MUST end the session at the sign-in service when there is a connection.
- **FR-024**: Signing out MUST be refused while a run is unfinished, with a message that names the reason (R5).
- **FR-025**: The app MUST ask for confirmation before signing out, say what is deleted and what stays, and name the number of unsent posts (R5).
- **FR-026**: After signing out, the next sign-in MUST show Google's account chooser again (R3).

**Access**

- **FR-027**: The server MUST take the account from the token and never from the request. A signed-out caller MUST be refused.
- **FR-028**: The server MUST answer an account that is being deleted with that reason, and the app MUST then sign the person out with the text "This account is being deleted" (R8, R9).

**All screens in this feature**

- **FR-029**: Checks on input MUST run in the core even when the form has already run them. The interface MUST NOT hold its own copy of a rule.
- **FR-030**: While a request runs, its button MUST show progress and MUST NOT start a second request.
- **FR-031**: A failed request MUST keep the typed values.
- **FR-032**: Every error MUST be translated, and MUST be placed at its field when it belongs to one.

### Non-Functional Requirements

- **NFR-001**: Identity tokens, session tokens, nonces, email addresses, names and birth dates MUST NOT appear in logs, addresses or error text. Tests MUST use invented people on `example.test`.
- **NFR-002**: The session MUST be stored encrypted with a key held by Android. The short-lived access token MUST exist only in memory. No token may reach the interface.
- **NFR-003**: All text MUST exist in English and Vietnamese.
- **NFR-004**: All screens MUST work at 320 dp width and 200% text size, by scrolling, without hidden or cut-off actions, also with the keyboard open.
- **NFR-005**: With TalkBack, each field MUST have a name, focus MUST move to the first wrong field or to the new screen's heading, and progress and errors MUST be spoken. Meaning MUST NOT depend on color alone.
- **NFR-006**: Touch targets MUST be at least 48 dp.
- **NFR-007**: Connections MUST be encrypted. Only a debug build may use an unencrypted connection, and only to `localhost`.
- **NFR-008**: The local stand-in for Google MUST exist only in debug builds. A release build MUST accept Google only.

### Key Entities

- **Account**: a Google account known to the sign-in service. FitnessCircle has no password and does not store the email address in its own database.
- **Session**: proof on this phone that a person is signed in. It is renewed over time and ends at sign-out.
- **Profile**: username, display name, confirmation of adulthood and accepted terms. One for each account.
- **Account records**: the fitness data of one account on this phone.
- **Records from before sign-in**: the Phase 0 data, which belongs to no account until the first sign-in.

## Success Criteria *(mandatory)*

- **SC-001**: All 44 acceptance scenarios pass, each with an automated test or a recorded manual result.
- **SC-002**: A signed-in person is still signed in after 20 consecutive forced restarts, 10 of them in airplane mode.
- **SC-003**: 20 requests that start together with an expired session cause exactly one renewal, and none fails.
- **SC-004**: In 100 repeated moves of records from before sign-in, stopped at different points, no record is lost or repeated.
- **SC-005**: After sign-out, a search of the app's private folder finds no token, waiting post, draft, saved picture or social copy, both online and offline.
- **SC-006**: A search of phone and server logs from the whole test run finds no token, nonce, email address, name or birth date.
- **SC-007**: Ten quick taps on any button in this feature start one action.
- **SC-008**: A person using only TalkBack can complete sign-in, profile, sign-out and a second sign-in, in each language.
- **SC-009**: Every screen shows all its text and actions at 320 dp width with 200% text size, in each language.
- **SC-010**: On a phone with Google Play services, a Google test account can sign in, sign out, and choose an account again.

## Assumptions

- The sign-in service is a self-run copy of Supabase Auth. For development it runs from `services/dev/`, with a local stand-in for Google.
- The owner provides the Google client ID. SC-010 cannot be checked without it, and is reported as not run until then.
- The person types a true birth date. The app cannot prove age.
- Language and theme follow the phone until changed in settings (006).
- The terms are a draft until a lawyer has reviewed them.

## Known limits

- A person who signs in and stops before finishing the profile, for example because they are too young, stays in the sign-in service unless they delete the account there (006).
- A person without a Google account, or a phone without Google Play services, cannot use the social part of the app.

## Dependencies

- Phase 0 storage, recording service and secret storage, from [001-project-foundation](../001-project-foundation/spec.md).
- The local services in `services/dev/`.

## Out of Scope

- Signing in with an email address and password, a phone number or a passkey, and any email sent by FitnessCircle. The owner may add them later.
- Changing the username.
- Seeing or ending sessions on other phones.
- Editing the profile, pictures, bio and searching for people (003-friend-system).
- Settings, deleting content and deleting the account (006-privacy-settings).
- Moving fitness records between phones, and supporting minors.
