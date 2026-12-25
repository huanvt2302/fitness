# Feature Specification: Privacy and Settings, part one

**Status**: approved for building by the owner's instruction of 2026-12-25, "implement phase 1"; not reviewed line by line.

**Feature Branch**: `002-phase-1-private-social`, shared by all Phase 1 features

**Created**: 2026-12-25

**Feature ID**: F15, first part

**Input**: F15 in the [feature catalog](../../docs/FEATURE_CATALOG.md) and the [shared Phase 1 design](../phase-1-design.md), which takes precedence over this file. R1 to R31 are its [settled rules](../phase-1-design.md#rules-settled-by-the-specification-review).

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
7. **Given** two people who blocked each other, **When** one unblocks, **Then** the other leaves the list, and nothing tells that the other block remains.

---

### User Story 3 - Delete my account (Priority: P1)

A person deletes their account from inside the app. They disappear for everyone at once, and their data is erased afterwards.

**Why this priority**: People must be able to leave, and Google Play requires deletion inside the app.

**Independent Test**: With two friends who share posts, delete one account. Check the other person's view at once, then run the jobs and look for remaining rows, files and the sign-in user.

**Acceptance Scenarios**:

1. **Given** Settings, **When** "Delete account" opens, **Then** the screen lists what is deleted, what may remain and that it cannot be undone. One sentence of its own says that all workouts and health records on this phone are deleted and cannot be recovered.
2. **Given** that screen, **When** the person has confirmed in words, **Then** Google asks for the account again. **When** they close Google's sheet, **Then** nothing is deleted and no error is shown.
3. **Given** Google's sheet, **When** the person chooses a different account than the open one, **Then** nothing is sent or deleted, the open account stays signed in, and the app asks for the same account.
4. **Given** the same account and a connection, **When** the server accepts the request, **Then** the app returns to the welcome screen and says that erasure has begun.
5. **Given** the request was accepted, **When** a friend loads the feed, a list, a search, the profile, a post, a comment or a picture, **Then** nothing of that person is there.
6. **Given** the request was accepted, **When** the erasure jobs have run, **Then** the stored files, posts, comments, reactions and the sign-in user are gone, and 24 hours later the profile and everything that belongs to it.
7. **Given** the sign-in service or file storage is not answering, **When** the erasure job runs, **Then** the person stays invisible, the job tries again later, and no step is skipped.
8. **Given** no connection, **When** the person confirms, **Then** an offline message appears, and nothing is deleted on the phone or the server.
9. **Given** the confirm button is tapped several times, **When** the requests arrive, **Then** there is one erasure.
10. **Given** a run is unfinished, **When** the person confirms, **Then** nothing is deleted, and the app asks them to finish or discard the run first.
11. **Given** the server accepted the request, **When** the app is killed before the phone is cleaned, **Then** the next start finishes the cleaning before it shows any screen of that account.
12. **Given** the answer to the request was lost, **When** the app can ask again, **Then** it repeats the request. Accepted: the phone is cleaned. Refused because the sign-in is too old: the app says that nothing was deleted. Anything else: the records on the phone stay.
13. **Given** a person who signed in but has no profile, **When** they delete the account from the new-profile screen, **Then** their sign-in user is erased.
14. **Given** a person who asked for deletion, **When** they sign in again, **Then** the app says "This account is being deleted", shows no data, and the deletion goes on.
15. **Given** a report that this person made, **When** the account is erased, **Then** the report remains without their identity and without the details they wrote.

---

### User Story 4 - Delete what I have posted (Priority: P2)

A person removes all their posts, comments and reactions but keeps the account.

**Why this priority**: It lets someone start again without losing friends. Single posts can already be deleted (F04).

**Independent Test**: With posts, comments and reactions on both sides, delete the content of one account and compare both accounts.

**Acceptance Scenarios**:

1. **Given** posts, comments and reactions, **When** the person confirms in words and then with Google, **Then** all three are gone from everyone's view at the next request.
2. **Given** the same action, **When** it finishes, **Then** profile, profile picture, friends, close friends, blocks, settings and fitness data are unchanged, as the screen said before confirming.
3. **Given** other people commented on the deleted posts, **When** the posts go, **Then** those comments go with them.
4. **Given** no content, **When** the person confirms, **Then** it succeeds without an error.
5. **Given** the answer is lost, **When** the person tries again, **Then** the result is the same.
6. **Given** a closed Google sheet, a different Google account or no connection, **When** the person tries to confirm, **Then** nothing is deleted, and the app gives the reason unless they closed the sheet themselves.
7. **Given** posts waiting on this phone, **When** the person deletes their content, **Then** none of them is sent during the request, and they are cancelled once the server has accepted it. If the server refused, they stay and are sent later as before.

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
- The app is killed or the connection drops after deletion was sent and before an answer. The phone does not know the result and asks again (R12).
- The Android back gesture is used while a deletion is running. The request is not cancelled, and the screen that opens next shows its result.
- The account is deleted on one phone while another phone is signed in. The second phone loses access at its next request. Fitness records stored on that second phone are not removed from afar.
- A blocked person deletes their account. They leave the list.
- Too many requests. The app says to wait, and nothing is deleted.
- The Google sign-in is more than 5 minutes old when the request arrives. The server refuses it, and the app asks for Google again.
- An older access token is used after the account was erased. It cannot create a profile again.
- A backup of the server is restored. Accounts, contents and posts deleted since then are deleted again before the API starts.
- The settings file is damaged or cannot be written. Reading falls back to "As the phone". A failed save shows an error, and the old choice stays.
- On a small screen with the largest text, switches, audience names and the delete buttons wrap and stay reachable by scrolling, including while the keyboard is open.
- With TalkBack, each switch reads its name, explanation and state. An error is announced, and a deletion is never triggered by moving focus.

## Requirements *(mandatory)*

### Functional Requirements

Privacy choices:

- **FR-001**: A person MUST be able to turn being found in search on or off. While off, search MUST leave them out for everyone. Friends, existing requests and invite codes MUST keep working.
- **FR-002**: A person MUST be able to choose the default audience: only me, friends or close friends. It MUST start as "only me", MUST affect only the starting value of new posts, and MUST NOT change existing posts.
- **FR-003**: Privacy choices MUST be stored on the server. A change MUST be shown as saved only after the server confirms it. When it fails, the control MUST return to the last confirmed value with a reason.
- **FR-004**: Privacy changes and deletions MUST NOT be queued for later while offline. Asking for the result of a deletion that was already sent is not a new deletion (FR-020).
- **FR-005**: Values that come from a saved copy MUST be marked as such with their time.

Blocked people:

- **FR-006**: A person MUST be able to list the people they blocked and unblock each one after a confirmation. The list MUST NOT reveal who blocked them.
- **FR-007**: Unblocking MUST NOT restore a friendship, a request or a close-friend entry, and the app MUST say so before confirming. It MUST NOT reveal a block by the other person (R18).

Limits of revoking:

- **FR-008**: The app MUST state that removing access stops later views but cannot recall screenshots, saved copies or a link issued in the previous 60 seconds. The text MUST be available offline.

Language and theme:

- **FR-009**: A person MUST be able to choose language (as the phone, English, Vietnamese) and theme (as the phone, light, dark), before and after sign-in and without a connection. A change MUST apply without a restart and MUST be kept through a restart, sign-out and account deletion. The app MUST say that Android notifications follow the phone's language.

Deleting content:

- **FR-010**: A person MUST be able to delete all their posts, comments and reactions in one action that succeeds or fails as a whole. Repeating it MUST be harmless. Their profile, picture, relationships and settings MUST stay.
- **FR-011**: Deleted posts MUST be invisible at once. Their files, captions, comments and reactions MUST be erased by a job, at the latest within 30 days. The empty record is removed after 30 days (R22).
- **FR-012**: After deleting content, the phone MUST remove its saved feed page and saved pictures. Posts still waiting on the phone MUST be held back before the request is sent, cancelled when the server has accepted it, and released when it certainly has not. After an unclear answer they MUST stay held until the person decides.

Deleting the account:

- **FR-013**: Deleting content or the account MUST need a confirmation in words and then a new Google sign-in. The phone MUST check that it belongs to the open account before sending anything. The server MUST refuse either action unless the token proves a Google sign-in within the last 5 minutes. A renewed token alone MUST NOT count (R10).
- **FR-014**: Before Google is asked, the screen MUST say what is deleted, that it cannot be undone, that erasure ends within 30 days, that backups keep a copy until they expire, that reports may be kept without the reporter's identity, and that records on other phones are not removed. A sentence of its own MUST say that all workouts and health records on this phone are deleted and cannot be recovered (R12).
- **FR-015**: From the moment the server accepts the request, the person MUST be absent from every search, list, count, profile, post, comment, reaction and picture request made by others, and their own requests MUST be refused, except that repeating the deletion succeeds (R9).
- **FR-016**: Repeated or simultaneous requests MUST create one erasure.
- **FR-017**: Erasure MUST delete the stored files and content first, then the sign-in user, and the profile with everything belonging to it 24 hours after that (R11). A step already done MUST count as done when the job repeats.
- **FR-018**: A failed erasure step MUST be tried again without end, with growing delays of at most one day, and each failure MUST be visible to the operator without personal data (R13). Missing sign-in or storage settings MUST make the job wait, never skip a step.
- **FR-019**: Only after the server has accepted, the phone MUST delete the tokens, waiting posts, drafts, saved pictures, social cache, reminders and that account's local database, including fitness records, and return to the welcome screen.
- **FR-020**: The phone MUST remember that a deletion was sent. While the result is unknown it MUST ask again and keep the records. If the app stops between acceptance and the end of the phone's cleaning, the next start MUST finish the cleaning first, without needing a connection (R12).
- **FR-021**: Account deletion MUST be refused while a run is unfinished, before anything is sent.
- **FR-025**: A person without a profile MUST be able to delete the account too. This erases the sign-in user (R9).
- **FR-026**: The server MUST be able to record accepted deletions of accounts, contents and posts outside the database, as ID, kind and time only, and to apply them again after a backup was restored (R14). When this is switched on, nothing MUST be erased before it is recorded. Applying a content deletion again MUST NOT delete anything created after it.

All screens:

- **FR-022**: While an action is running, its control MUST be disabled and MUST show progress. Repeated taps MUST NOT send a second action.
- **FR-023**: All text MUST exist in English and Vietnamese. Controls MUST have names and states for TalkBack, a touch height of at least 48 dp, and MUST NOT depend on color alone.
- **FR-024**: Tokens, including the one for erasing sign-in users, email addresses and usernames MUST NOT appear in logs of the phone or the server.

### Key Entities

- **Privacy choices**: searchable and default audience. Part of the person's own profile on the server.
- **Phone settings**: language and theme. They belong to the phone, not to an account.
- **Block**: one person's decision about another. Visible only to the person who made it.
- **Deletion request**: the time at which a person asked to be erased. It cannot be withdrawn.
- **Erasure job**: work left after a deletion, with its attempts and next time.
- **Deletion log**: IDs, kinds and times of accepted deletions, kept outside the database for use after a restore.

## Known limits

- Posts waiting on a second phone may still be sent after the content was deleted. They can be deleted there one by one.
- Android notifications and the health explanation take their language from the phone, not from the app's setting.
- If the answer to an account deletion was lost and the sign-in user is erased before the app can ask again, the phone never learns the result. It keeps the fitness records, because it must not delete them without an answer, and nobody can open them.

## Success Criteria *(mandatory)*

- **SC-001**: After search is turned off, the very next search by any other test account does not contain the person.
- **SC-002**: After a deletion request, the first request to every social route by a friend, a close friend and an unrelated person shows nothing of the deleted person.
- **SC-003**: After the due jobs have run, including the one 24 hours after the sign-in user was erased, no row, stored file or sign-in user of the erased test account remains, apart from reports without its identity or words.
- **SC-004**: Ten simultaneous deletion requests lead to one erasure.
- **SC-005**: With each outside service failing in turn, erasure completes after the service returns, with no step skipped.
- **SC-006**: Stopping the app at each step of the phone's cleaning leaves no file of the account after the next start.
- **SC-007**: On a 320 dp wide screen with text at 200%, every control on these screens can be read and used without sideways scrolling, in both languages and both themes.
- **SC-008**: With TalkBack alone, a tester can change every setting, unblock a person and delete an account.
- **SC-009**: Language and theme survive 10 forced stops in airplane mode.
- **SC-010**: In every test in which the server did not accept the deletion, the fitness records on the phone are unchanged.
- **SC-011**: After restoring a backup made before a deletion and applying the deletion log, nothing deleted is visible.

## Assumptions

- Sign-in, sessions and sign-out come from 002-authentication. The profile, search and block routes, including the fields for both privacy choices, come from 003-friend-system. Deleting one post comes from 004-private-photo-sharing.
- Being findable starts as on, as the server schema defines.
- A username becomes free when the profile is erased and not before.
- Backups are kept for 14 days, as [PRODUCTION_SERVER.md](../../docs/PRODUCTION_SERVER.md) states. The time shown to people must match it.
- Erasure on the production server needs the settings for erasing sign-in users and for photo storage. The deletion log needs a place that is not part of the database backup.
- The legal wording is a draft until a lawyer has read it.

## Out of Scope

- Export of data, which Phase 5 completes.
- Health Connect controls and deleting only the local health records.
- The web page for deletion after uninstalling, needed before a Google Play release.
- Withdrawing a deletion request, and pausing an account.
- Notification settings and choosing a different audience for each friend.
