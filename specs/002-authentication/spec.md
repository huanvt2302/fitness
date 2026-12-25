# Feature Specification: Authentication and Onboarding

Status: approved for building by the owner's instruction of 2026-12-25 to implement Phase 1; not reviewed line by line.

**Feature Branch**: `002-authentication`

**Created**: 2026-12-25

**Feature ID**: F01

**Input**: "implement phase 1", and the shared design in [phase-1-design.md](../phase-1-design.md).

## Objective

Let an adult create an account, prove that they own the email address, make a profile and stay signed in. Keep each account's fitness records apart on a shared phone. Every other Phase 1 feature needs this one.

Rules for text and age are in `crates/domain/src/social.rs`. Addresses, error names and storage rules are in the shared design. This document says what a person must experience, and does not repeat them.

Behaviour marked **(proposed, O...)** is not settled by the shared design. See [Open points](#open-points).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Create an account with an email code (Priority: P1)

A new person enters an email address and a password, receives a code by email and types it into the app.

**Why this priority**: Nothing social works without an account.

**Independent Test**: With the local services running, sign up with a new address, read the code in the local mailbox and enter it. The app shows the new-profile screen.

**Acceptance Scenarios**:

1. **Given** the welcome screen, **When** a new address and a valid password are sent, **Then** the code screen opens, names the address and says that a code was requested.
2. **Given** the code screen, **When** the correct code is entered, with or without spaces, **Then** the person is signed in and the new-profile screen opens.
3. **Given** the code screen, **When** a wrong or expired code is entered, **Then** the code field says that the code is wrong or has expired, and a new code can be requested.
4. **Given** an address that already has a confirmed account, **When** someone signs up with it, **Then** the app shows the same code screen as for a new address and does not reveal the account.
5. **Given** a password of 9 characters, or one over the size limit, **When** the form is sent, **Then** the password field explains the problem and nothing is sent to the sign-in service.
6. **Given** no connection, **When** the form is sent, **Then** the app says it is offline, keeps the typed values and offers another try.
7. **Given** a request in progress, **When** the button is tapped again, **Then** no second request is sent.
8. **Given** the code screen, **When** the app is killed and opened again, **Then** the welcome screen opens, and signing in with the same address and password leads back to the code screen.

---

### User Story 2 - Sign in and stay signed in (Priority: P1)

A person with an account signs in once and does not have to do so again each time the app opens.

**Why this priority**: A person who must sign in often will stop using the app, and offline use depends on a kept session.

**Independent Test**: Sign in, force-stop the app, turn on airplane mode and open it. The person is still signed in.

**Acceptance Scenarios**:

1. **Given** a confirmed account with a profile, **When** the correct address and password are sent, **Then** the signed-in screens open.
2. **Given** a wrong password or an unknown address, **When** the form is sent, **Then** both give the same message at the password field.
3. **Given** an account whose address is not confirmed, **When** the correct password is sent, **Then** the code screen opens with an option to send a new code.
4. **Given** a signed-in person, **When** the app is force-stopped and opened again, **Then** they are still signed in.
5. **Given** a signed-in person without a connection, **When** the app opens, **Then** they are signed in and local fitness records can be read and written.
6. **Given** a session that is about to expire, **When** several requests start together, **Then** the session is renewed once and all of them succeed.
7. **Given** a session that the sign-in service has ended, **When** the app tries to renew it, **Then** the sign-in screen opens and says that the person must sign in again. Fitness records remain.
8. **Given** a sign-in service that is unreachable or failing, **When** the app tries to renew the session, **Then** the person stays signed in.
9. **Given** too many attempts, **When** the form is sent, **Then** the app asks the person to wait, and keeps the address.
10. **Given** a build without a sign-in address, **When** sign-in is tried, **Then** the app says that sign-in is not available, and stays open.

---

### User Story 3 - Create a profile as an adult (Priority: P1)

After confirming the email, the person chooses a username and display name, gives a birth date and accepts the terms.

**Why this priority**: Friends find each other by username, and the beta is for adults only.

**Independent Test**: With a confirmed account that has no profile, complete the form. A second account that asks for the same username is refused.

**Acceptance Scenarios**:

1. **Given** a confirmed account without a profile, **When** valid details are sent, **Then** the profile is created and the signed-in screens open.
2. **Given** a username in use, **When** the form is sent, **Then** the username field says it is taken and all other values stay.
3. **Given** a birth date that makes the person younger than 18 today, **When** the form is sent, **Then** no profile is created, nothing is sent to the API, and the app explains that the beta is for adults.
4. **Given** a person whose 18th birthday is today, **When** the form is sent, **Then** the birth date is accepted.
5. **Given** a completed form, **When** it is sent, **Then** the request contains a confirmation of adulthood and not the birth date.
6. **Given** terms that are not accepted, **When** the form is sent, **Then** no profile is created and the terms choice is marked.
7. **Given** a request whose answer was lost, **When** the same form is sent again, **Then** the existing profile is returned and no error is shown.
8. **Given** a confirmed account without a profile, **When** the app is killed and opened with a connection, **Then** the new-profile screen opens again.
9. **Given** a person without a profile, **When** they do not want to continue, **Then** they can sign out from the new-profile screen.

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
7. **Given** nobody is signed in, **When** an Android service asks for the current run, **Then** it gets none, and no records are opened.

---

### User Story 5 - Sign out (Priority: P2)

A person ends their session on this phone, for example before lending it.

**Why this priority**: Required for shared phones. It is second because it is needed less often than signing in.

**Independent Test**: Sign out, inspect the app's private folder, and confirm that session data and social copies are gone and the account's fitness file remains.

**Acceptance Scenarios**:

1. **Given** a connection, **When** the person signs out, **Then** the session is ended at the sign-in service, session data and social copies on the phone are deleted, and the welcome screen opens.
2. **Given** no connection, **When** the person signs out, **Then** everything on the phone is deleted as above and the welcome screen opens.
3. **Given** an unfinished run, **When** the person signs out, **Then** the app refuses, says to finish or discard the run first, and changes nothing.
4. **Given** a person who has signed out, **When** they press back or reopen the app, **Then** no signed-in screen appears.
5. **Given** sign-out was interrupted by the app being killed, **When** the app opens again, **Then** the person is either fully signed in or fully signed out, and a second sign-out works.

---

### User Story 6 - Replace a forgotten password (Priority: P2)

A person who forgot their password requests a code, then enters it with a new password.

**Why this priority**: Without it, a forgotten password means a lost account.

**Independent Test**: Request a code for an existing account, read it in the local mailbox and set a new password. The old password no longer works.

**Acceptance Scenarios**:

1. **Given** the forgotten-password screen, **When** any well-formed address is sent, **Then** the app says that a code is sent if the address has an account. It does not say whether one exists.
2. **Given** a valid code and a valid new password, **When** they are sent, **Then** the password changes and the person is signed in.
3. **Given** a wrong or expired code, **When** the form is sent, **Then** the code field says so and the new password stays in the form.
4. **Given** a new password that the service calls weak or the same as before, **When** the form is sent, **Then** the password field gives the reason, and a better password can be sent without a new code **(proposed, O4)**.
5. **Given** the password has changed, **When** the old password is used, **Then** it is refused.

### Edge Cases

- The connection is lost after the service accepts a sign-up, code or profile, but before the answer arrives.
- The app is killed while a renewed session is being saved.
- The person asks for several codes and enters an older one.
- The code or password is pasted with spaces around it. Spaces are removed from a code and kept in a password.
- A password uses Vietnamese letters. The upper limit counts bytes, so fewer than 72 letters can be too long.
- The address contains capital letters or spaces around it.
- The person was born on 29 February.
- The phone's date is wrong. The age check uses the phone's date.
- The birth date is in the future, impossible, or more than 120 years ago.
- Two phones ask for the same username at the same moment.
- The Android key that protects the session is lost. The person signs in again and keeps their records.
- Storage is full when the session or the account's records are saved.
- The account is being deleted when the person signs in.
- The keyboard covers the active field or its button on a small screen.
- The phone rotates, or the language or text size changes, while a form is filled in.

## Requirements *(mandatory)*

### Functional Requirements

**Account and code**

- **FR-001**: A person MUST be able to create an account with an email address and a password.
- **FR-002**: The app MUST require the emailed code before the first session starts. Codes are typed; no link is used.
- **FR-003**: Sign-up, new-code and forgotten-password answers MUST NOT reveal whether an address has an account.
- **FR-004**: A person MUST be able to request another code. The app MUST show when a request is refused because of too many attempts.
- **FR-005**: The code screen MUST say what to do if no code arrives: check the address and spam folder, sign in, or reset the password **(proposed, O8)**.

**Signing in and staying signed in**

- **FR-006**: A person MUST be able to sign in with a confirmed address and password. A wrong password and an unknown address MUST give the same message.
- **FR-007**: Signing in with an unconfirmed address MUST open the code screen.
- **FR-008**: A session MUST survive app restarts, phone restarts and loss of connection.
- **FR-009**: A session MUST be renewed without the person's action, by one renewal at a time. A renewed session MUST be saved before it is used.
- **FR-010**: Only a refusal by the sign-in service MUST end a session. Lost connections, server failures and "too many requests" MUST NOT.
- **FR-011**: When a session ends by itself, the app MUST open sign-in, explain why, and keep the fitness records.
- **FR-012**: A person MUST be able to set a new password with an emailed code, and is signed in afterwards.

**Profile**

- **FR-013**: The app MUST show the new-profile screen only after the server has answered that the account has no profile **(proposed, O3)**.
- **FR-014**: A profile MUST have a unique username, a display name, a confirmation of adulthood and the accepted version of the terms.
- **FR-015**: The app MUST refuse anyone younger than 18 on the phone's current date. The birth date MUST stay on the phone, MUST NOT be stored, and MUST NOT appear in a request or log.
- **FR-016**: The server MUST refuse a profile without a confirmation of adulthood and a terms version.
- **FR-017**: Repeating the same profile request MUST return the first result. A username in use MUST be reported at its field.
- **FR-018**: The terms MUST be readable before they are accepted, in both languages, and marked as a draft.
- **FR-019**: A new profile MUST start with the audience "only me". The screen MUST say that the username cannot be changed later in this version.

**Records on the phone**

- **FR-020**: Each account MUST have its own records, and only the signed-in account's records MUST be open.
- **FR-021**: Records from before sign-in MUST move, complete and only once, to the first account that signs in.
- **FR-022**: Android services MUST use the signed-in account's records without a window, and MUST find nothing when nobody is signed in.

**Signing out**

- **FR-023**: Signing out MUST delete session data, drafts, posts waiting to be sent, saved pictures and social copies from the phone, with or without a connection. Fitness records MUST stay.
- **FR-024**: Signing out MUST end the session at the sign-in service when there is a connection.
- **FR-025**: Signing out MUST be refused while a run is unfinished, with a message that names the reason.
- **FR-026**: The app MUST ask for confirmation before signing out, and say what is deleted and what stays **(proposed, O7)**.

**Access**

- **FR-027**: The server MUST accept a profile request only from the account it belongs to. A signed-out caller MUST be refused.
- **FR-028**: The server MUST refuse an account that is being deleted.

**All screens in this feature**

- **FR-029**: Checks on input MUST run in the core even when the form has already run them. The interface MUST NOT hold its own copy of a rule.
- **FR-030**: While a request runs, its button MUST show progress and MUST NOT start a second request.
- **FR-031**: A failed request MUST keep the typed values, except that a password is cleared when its screen closes.
- **FR-032**: Every error MUST be translated, and MUST be placed at its field when it belongs to one.
- **FR-033**: Fields MUST allow pasting and password managers, and a password MUST be viewable on request.

### Non-Functional Requirements

- **NFR-001**: Passwords, codes, tokens, email addresses and birth dates MUST NOT appear in logs, addresses, error text or test fixtures from real people.
- **NFR-002**: The session MUST be stored encrypted with a key held by Android. The short-lived access token MUST exist only in memory and MUST NOT reach the interface.
- **NFR-003**: All text MUST exist in English and Vietnamese.
- **NFR-004**: All screens MUST work at 320 dp width and 200% text size, by scrolling, without hidden or cut-off actions, also with the keyboard open.
- **NFR-005**: With TalkBack, each field MUST have a name, focus MUST move to the first wrong field or to the new screen's heading, and progress and errors MUST be spoken. Meaning MUST NOT depend on colour alone.
- **NFR-006**: Touch targets MUST be at least 48 dp.
- **NFR-007**: Connections MUST be encrypted. Only a debug build may use an unencrypted connection, and only to `localhost`.

### Key Entities

- **Account**: an email address and password, held by the sign-in service. FitnessCircle does not store them.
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
- **SC-006**: A search of phone and server logs from the whole test run finds no password, code, token, email address or birth date.
- **SC-007**: Ten quick taps on any button in this feature send one request.
- **SC-008**: A person using only TalkBack can complete sign-up, profile, sign-out and sign-in, in each language.
- **SC-009**: Every screen shows all its text and actions at 320 dp width with 200% text size, in each language.

## Assumptions

- The sign-in service is Supabase Auth or a self-run copy of it. For development it runs from `services/dev/`.
- Codes are checked, limited and expired by that service. Its settings decide how long a code lasts.
- The owner still has to choose a hosted service and an email sender. Until then only the local services can be used.
- The person types a true birth date. The app cannot prove age.
- Language and theme follow the phone until changed in settings (F15).
- The terms are a draft until a lawyer has reviewed them.

## Dependencies

- Phase 0 storage, recording service and secret storage, from [001-project-foundation](../001-project-foundation/spec.md).
- The local services in `services/dev/`.

## Out of Scope

- Signing in with Google, a phone number, a passkey or a second factor.
- Links in email, and changing the email address.
- Changing a password while signed in. The forgotten-password flow is used instead.
- Changing the username.
- Seeing or ending sessions on other phones.
- Editing the profile, pictures, bio and searching for people (003-friend-system).
- Settings, deleting content and deleting the account (006-privacy-settings).
- Moving fitness records between phones, and supporting minors.

## Open points

The shared design does not settle these. This folder follows the recommendations, except O5 and O9, until the owner or the design says otherwise. O5 and O9 add work that the design does not contain, so they wait for a decision.

| # | Open point | Recommendation |
|---|---|---|
| O1 | The design's route table answers `GET /me` with 404 when there is no profile. Its general rule answers 401 for the same case | `GET /me` and `POST /me` need only a valid token. No profile: 404. Account being deleted: 401 for both |
| O2 | A profile exists, and `POST /me` arrives with different values | 409 without a field. The app then loads the existing profile |
| O3 | A session is stored, but the phone cannot ask whether a profile exists. The design counts this as signed in | Show the new-profile screen only after a 404. Remember that answer on the phone, and ask again when there is a connection |
| O4 | Resetting takes two calls. If the code is accepted and the new password is refused, the code is already used | Keep the recovery session in memory and repeat only the second call. If the app was killed, ask for a new code |
| O5 | It is not stated whether a new password ends sessions on other phones | End them. Check whether the service does so by itself; if not, sign out the other sessions after the change |
| O6 | A session ends by itself while a run is unfinished or posts are waiting | Keep the account's records open to the recording service, and keep waiting posts for the same account. Refuse another account until the run is finished, then clear the first account's social data before opening the second |
| O7 | Sign-out deletes waiting posts, but no warning is described. `active-account` and planned reminders are not mentioned | Ask for confirmation. Delete `active-account` and cancel this account's reminders. Set them again at the next sign-in |
| O8 | An address that already has a confirmed account probably receives no code after sign-up (to be checked with the local service), and the app must not say so | Show the same help text to everybody on the code screen |
| O9 | Age is checked after the email address is given. A minor, or anyone who stops there, leaves an address at the sign-in service that no route can delete | Ask for the birth date before sign-up, keep it only in memory, and check it again with the profile. Add a job that removes sign-in accounts without a profile after 30 days |
| O10 | P12 moves old records to "the first account that signs in". The phone-core section says "the first account that has no file yet" | Follow P12. Close the old database completely before renaming, so that its journal files are not left behind, and make the move repeatable |
| O11 | The command that creates a profile has no name, and fields for missing terms and an unfinished run are not named | `profile_create`; `acceptsTerms`/`required`; `run`/`unfinished` with a 409 |
