# Feature Specification: Privacy and Settings, part one

Status: approved for building by the owner's instruction of 2026-12-25 to implement Phase 1; not reviewed line by line.

**Feature Branch**: `002-phase-1-private-social`

**Created**: 2026-12-25

**Feature ID**: F15, first part

**Input**: F15 in the [feature catalog](../../docs/FEATURE_CATALOG.md) and the [shared Phase 1 design](../phase-1-design.md), which decides wherever this text is silent.

## Objective

Give each person one place to decide who can find them, whom new posts are meant for, whom they have blocked, and how the app looks and speaks. Let them delete their content or their whole account, and tell them honestly what deleting and revoking cannot do.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Decide who can find me and who sees new posts (Priority: P1)

A person opens Settings from their profile, turns off being found in search, and chooses the audience that new posts start with.

**Why this priority**: These two choices decide exposure before anything is shared.

**Independent Test**: With two accounts, turn search off for one and search for it from the other. Change the default audience and open the compose screen.

**Acceptance Scenarios**:

1. **Given** a new account, **When** Settings opens, **Then** being found in search is on, the default audience is "Only me", and each choice is explained in one sentence.
2. **Given** search is turned off, **When** another person searches for the beginning of the username, **Then** the account is not in the results, starting with the next search.
3. **Given** search is turned off, **When** the person's friends open their lists, or someone uses the person's invite code, **Then** both still work.
4. **Given** the default audience is changed to "Close friends", **When** the compose screen opens, **Then** it shows "Close friends" in words, and the person can still change it for that post.
5. **Given** existing posts, **When** the default audience changes, **Then** no existing post changes its audience.
6. **Given** no connection, **When** a choice is changed, **Then** an offline message appears, the control returns to its last confirmed value, and nothing is sent later by itself.
7. **Given** a slow connection, **When** the same switch is tapped several times, **Then** one change is sent at a time and the switch ends on the value the server confirmed.

---

### User Story 2 - Review and unblock people (Priority: P1)

A person sees everyone they have blocked and can unblock someone.

**Why this priority**: A blocked person does not appear in search or lists, so without this screen a block could not be undone.

**Independent Test**: Block an account, open the list, unblock it, and check both accounts.

**Acceptance Scenarios**:

1. **Given** blocked people, **When** the list opens, **Then** it shows only the people this person blocked, by name and username, and loads more when needed.
2. **Given** a blocked person, **When** "Unblock" is confirmed, **Then** they leave the list, and the text has said that the friendship does not return by itself.
3. **Given** an unblocked former friend, **When** either opens the other's profile, **Then** they are not friends, and a new request is needed.
4. **Given** nobody is blocked, **When** the list opens, **Then** a sentence says so.
5. **Given** a person was blocked by someone else, **When** they open their own list, **Then** nothing shows or suggests it.
6. **Given** no connection, **When** the list opens or "Unblock" is tapped, **Then** an offline message with "Try again" appears and the block stays.

---

### User Story 3 - Delete my account (Priority: P1)

A person deletes their account from inside the app. They disappear for everyone at once, and their data is erased afterwards.

**Why this priority**: People must be able to leave, and Google Play requires deletion inside the app.

**Independent Test**: With two friends who share posts, delete one account. Check the other person's view at once, then run the jobs and look for remaining rows, files and the sign-in user.

**Acceptance Scenarios**:

1. **Given** Settings, **When** "Delete account" opens, **Then** the screen lists what is deleted, what may remain, that it cannot be undone, and asks for the password.
2. **Given** a wrong password, **When** the person confirms, **Then** the password field shows the error and nothing is deleted.
3. **Given** the right password and a connection, **When** the person confirms, **Then** the app returns to the welcome screen and says that erasure has begun.
4. **Given** the request was accepted, **When** a friend loads the feed, a list, a search, the profile, a post, a comment or a picture, **Then** nothing of that person is there.
5. **Given** the request was accepted, **When** the erasure jobs have run, **Then** the stored files, the sign-in user and the profile with everything belonging to it are gone.
6. **Given** the sign-in service or file storage is not answering, **When** the erasure job runs, **Then** the person stays invisible, the job tries again later, and no step is skipped.
7. **Given** no connection, **When** the person confirms, **Then** an offline message appears, nothing is deleted on the phone or the server, and nothing is sent later by itself.
8. **Given** the confirm button is tapped several times, **When** the requests arrive, **Then** there is one erasure.
9. **Given** a run is unfinished, **When** the person confirms, **Then** nothing is deleted, and the app asks them to finish or discard the run first.
10. **Given** the server accepted the request, **When** the app is killed before the phone is cleaned, **Then** the next start finishes the cleaning before it shows any screen of that account.
11. **Given** a report that this person made, **When** the account is erased, **Then** the report remains without their identity.

---

### User Story 4 - Delete what I have posted (Priority: P2)

A person removes all their posts, comments and reactions but keeps the account.

**Why this priority**: It lets someone start again without losing friends. Single posts can already be deleted in the feed (F05).

**Independent Test**: With posts, comments and reactions on both sides, delete the content of one account and compare both accounts.

**Acceptance Scenarios**:

1. **Given** posts, comments and reactions, **When** the person confirms with their password, **Then** all three are gone from everyone's view at the next request.
2. **Given** the same action, **When** it finishes, **Then** profile, profile picture, friends, close friends, blocks, settings and fitness data are unchanged, as the screen said before confirming.
3. **Given** other people commented on the deleted posts, **When** the posts go, **Then** those comments go with them.
4. **Given** no content, **When** the person confirms, **Then** it succeeds without an error.
5. **Given** the answer is lost, **When** the person tries again, **Then** the result is the same.
6. **Given** a wrong password or no connection, **When** the person confirms, **Then** the reason is shown and nothing is deleted.

---

### User Story 5 - Know what revoking can and cannot do (Priority: P2)

A person reads, in plain words, what removing a friend, blocking, narrowing an audience or deleting a post achieves.

**Why this priority**: A false feeling of control is itself a privacy risk.

**Independent Test**: Open the text without a connection in both languages and compare it with the security model.

**Acceptance Scenarios**:

1. **Given** Settings, **When** the section opens, **Then** it says that these actions stop access from the next view.
2. **Given** the same section, **Then** it says that they cannot recall screenshots, saved copies, or a picture link issued in the previous 60 seconds.
3. **Given** no connection, **When** the section opens, **Then** the full text is there.

---

### User Story 6 - Choose language and theme (Priority: P2)

A person uses the app in Vietnamese or English, light or dark, or as the phone is set.

**Why this priority**: Both languages and themes are product requirements, but the phone's own setting already gives a usable result.

**Independent Test**: In airplane mode and signed out, change both, force-stop the app and open it again.

**Acceptance Scenarios**:

1. **Given** a new installation, **When** the app opens, **Then** language and theme follow the phone: Vietnamese for a Vietnamese phone, otherwise English.
2. **Given** any screen, **When** the language changes, **Then** all app text changes at once without a restart, and TalkBack reads it with a voice of that language when one is installed.
3. **Given** any screen, **When** the theme changes, **Then** colors change at once and text stays readable.
4. **Given** a choice was saved, **When** the app is killed and opened, offline or signed out, **Then** the choice is used from the first screen.
5. **Given** "As the phone", **When** the phone switches between light and dark, **Then** the app follows.
6. **Given** two accounts use this phone one after the other, **When** the second signs in, **Then** language and theme stay, because they belong to the phone.

### Edge Cases

- The app is killed while a privacy change is on its way. The next start shows the value the server holds.
- The app is killed or the connection drops after deletion was sent and before an answer. The phone does not know the result (open point O2).
- The Android back gesture is used while a deletion is running. The request is not cancelled, and the screen that opens next shows its result.
- The account is deleted on one phone while another phone is signed in. The second phone loses access at its next request. Fitness records stored on that second phone are not removed from afar.
- The person signs in again after asking for deletion. No data is shown and the deletion goes on.
- Two people have blocked each other and one unblocks (open point O5).
- A blocked person deletes their account. They leave the list.
- Too many password attempts or requests. The app says to wait, and nothing is deleted.
- The settings file is damaged or cannot be written. Reading falls back to "As the phone". A failed save shows an error, and the old choice stays.
- On a small screen with the largest text, switches, audience names and the delete buttons wrap and stay reachable by scrolling, including while the keyboard is open.
- With TalkBack, each switch reads its name, explanation and state. An error is announced, and a deletion is never triggered by moving focus.

## Requirements *(mandatory)*

### Functional Requirements

Privacy choices:

- **FR-001**: A person MUST be able to turn being found in search on or off. While off, search MUST leave them out for everyone. Friends, existing requests and invite codes MUST keep working.
- **FR-002**: A person MUST be able to choose the default audience: only me, friends or close friends. It MUST start as "only me", MUST affect only the starting value of new posts, and MUST NOT change existing posts.
- **FR-003**: Privacy choices MUST be stored on the server. A change MUST be shown as saved only after the server confirms it. When it fails, the control MUST return to the last confirmed value with a reason.
- **FR-004**: Privacy changes and deletions MUST NOT be queued for later while offline.
- **FR-005**: Values that come from a saved copy MUST be marked as such with their time (O7).

Blocked people:

- **FR-006**: A person MUST be able to list the people they blocked and unblock each one after a confirmation. The list MUST NOT reveal who blocked them.
- **FR-007**: Unblocking MUST NOT restore a friendship, a request or a close-friend entry, and the app MUST say so before confirming.

Limits of revoking:

- **FR-008**: The app MUST state that removing access stops later views but cannot recall screenshots, saved copies or a link issued in the previous 60 seconds. The text MUST be available offline.

Language and theme:

- **FR-009**: A person MUST be able to choose language (as the phone, English, Vietnamese) and theme (as the phone, light, dark), before and after sign-in and without a connection. A change MUST apply without a restart and MUST be kept through a restart, sign-out and account deletion.

Deleting content:

- **FR-010**: A person MUST be able to delete all their posts, comments and reactions in one action that succeeds or fails as a whole. Repeating it MUST be harmless. Their profile, picture, relationships and settings MUST stay.
- **FR-011**: Deleted posts MUST be invisible at once. Their rows and files MUST be erased by a job, at the latest within 30 days.
- **FR-012**: After deleting content, the phone MUST remove its saved feed page and saved pictures. Posts still waiting on the phone MUST be cancelled before the request is sent (proposed, O6).

Deleting the account:

- **FR-013**: Deleting content or the account MUST require the current password. The server MUST refuse either action unless the token proves a sign-in within the last 5 minutes. A renewed token alone MUST NOT count.
- **FR-014**: Before the password is asked, the screen MUST say what is deleted, that it cannot be undone, that erasure ends within 30 days, that backups keep a copy until they expire, that reports may be kept without the reporter's identity, and that records on other phones are not removed.
- **FR-015**: From the moment the server accepts the request, the person MUST be absent from every search, list, count, profile, post, comment, reaction and picture request made by others, and their own tokens MUST be refused.
- **FR-016**: Repeated or simultaneous requests MUST create one erasure.
- **FR-017**: Erasure MUST delete the stored files first, then the sign-in user, then the profile and everything belonging to it. A step already done MUST count as done when the job repeats.
- **FR-018**: A failed erasure step MUST be tried again with growing delays, and MUST be visible to the operator without personal data. Missing sign-in or storage settings MUST make the job wait, never skip a step.
- **FR-019**: After the server accepts, the phone MUST delete the tokens, waiting posts, drafts, saved pictures, social cache and that account's local database, including fitness records, and return to the welcome screen (O9). Before acceptance it MUST delete nothing.
- **FR-020**: If the app stops between acceptance and the end of the phone's cleaning, the next start MUST finish the cleaning first, without needing a connection.
- **FR-021**: Account deletion MUST be refused while a run is unfinished, before anything is sent.

All screens:

- **FR-022**: While an action is running, its control MUST be disabled and MUST show progress. Repeated taps MUST NOT send a second action.
- **FR-023**: All text MUST exist in English and Vietnamese. Controls MUST have names and states for TalkBack, a touch height of at least 48 dp, and MUST NOT depend on color alone.
- **FR-024**: Passwords, tokens, email addresses and usernames MUST NOT appear in logs of the phone or the server.

### Key Entities

- **Privacy choices**: searchable and default audience. Part of the person's own profile on the server.
- **Phone settings**: language and theme. They belong to the phone, not to an account.
- **Block**: one person's decision about another. Visible only to the person who made it.
- **Deletion request**: the time at which a person asked to be erased. It cannot be withdrawn.
- **Erasure job**: work left after a deletion, with its attempts and next time.

## Open points

The shared design is silent or contradicts another document here. Nothing below is decided. Requirements that rely on a proposal name it.

| # | Gap | Proposal |
|---|---|---|
| O1 | `POST /me` is the one route that accepts a person being deleted. An access token also stays valid until it expires, even after the sign-in user is erased, so it could create a new profile without a sign-in user | `POST /me` answers 401 when a deletion was requested. The profile row is removed only after the longest token lifetime has passed since the sign-in user was erased |
| O2 | When the answer to a deletion is lost, a repeat gets 401, because the person no longer counts as a member. The design does not say what a 401 with a fresh token means | `POST /me/deletion` answers 204 again for someone already being deleted. On the phone, 401 with a fresh token means the account is being deleted, provided that a missing profile answers 404 as proposed in O1 of 002. If the session cannot be renewed at all, sign out and keep the local database, since the result is unknown |
| O3 | Confirming with a password needs the email address, which the phone does not keep | Read the address from the access token in memory. Check first that the sign-in service puts it there |
| O4 | Jobs stop after 10 failures, and the schema document clears failed jobs after 30 days. An erasure could stop for good and break the 30-day promise | Erasure jobs never stop: at most one day between attempts, an error in the log each time, and no clearing |
| O5 | Someone who blocked the viewer gives 404. If two people blocked each other, unblocking would fail and reveal the other block | `DELETE /blocks/{userId}` always removes the caller's own block and answers `NONE`, whether or not the other block exists |
| O6 | `DELETE /me/content` does not cover posts still waiting on the phone, which would be published afterwards | The phone cancels them first |
| O7 | Saved copies must be marked with their time, but `MyProfile` has no field for it, only `Feed` has | Add `savedAtMs` to what `profile_me` returns |
| O8 | Android notifications and the health explanation take their language from the phone, not from the app's setting | Accept as a known limit in Phase 1 and say so beside the language choice |
| O9 | The design keeps fitness data at sign-out and does not mention account deletion. The privacy model and schema document say deletion removes the local database | Follow those two documents, as FR-019 does, and cancel this account's reminders, as O7 of 002 proposes for sign-out |

## Success Criteria *(mandatory)*

- **SC-001**: After search is turned off, the very next search by any other test account does not contain the person.
- **SC-002**: After a deletion request, the first request to every social route by a friend, a close friend and an unrelated person shows nothing of the deleted person.
- **SC-003**: After the due jobs have run, no row, stored file or sign-in user of the erased test account remains, apart from reports without its identity.
- **SC-004**: Ten simultaneous deletion requests lead to one erasure.
- **SC-005**: With each outside service failing in turn, erasure completes after the service returns, with no step skipped.
- **SC-006**: Stopping the app at each step of the phone's cleaning leaves no file of the account after the next start.
- **SC-007**: On a 320 dp wide screen with text at 200%, every control on these screens can be read and used without sideways scrolling, in both languages and both themes.
- **SC-008**: With TalkBack alone, a tester can change every setting, unblock a person and delete an account.
- **SC-009**: Language and theme survive 10 forced stops in airplane mode.

## Assumptions

- Sign-up, sign-in, sessions and sign-out come from 002-authentication. Editing a profile, search and blocking come from 003-friend-system. Deleting one post comes from 005-private-social-feed.
- Being findable starts as on, as the server schema defines.
- A person who forgot their password signs out and uses the reset from 002 first.
- A username becomes free after erasure and not before.
- Backups are kept for 14 days, as [PRODUCTION_SERVER.md](../../docs/PRODUCTION_SERVER.md) states. The time shown to people must match it.
- Erasure on the production server needs the sign-in and photo storage settings, which do not exist there yet (D5).
- The legal wording is a draft until a lawyer has read it.

## Out of Scope

- Export of data, which Phase 5 completes.
- Health Connect controls and deleting only the local health records.
- The web page for deletion after uninstalling, needed before a Google Play release.
- Withdrawing a deletion request, pausing an account, and changing the email address.
- Notification settings and choosing a different audience for each friend.
