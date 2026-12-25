# Feature Specification: Profile and Friend System

**Status**: approved for building by the owner's instruction of 2026-12-25, "implement phase 1"; not reviewed line by line.

**Feature Branch**: `002-phase-1-private-social`, shared by all Phase 1 features

**Created**: 2026-12-25

**Feature ID**: F02 (User Profile) and F03 (Friend System)

**Input**: "implement phase 1", and the [shared Phase 1 design](../phase-1-design.md). The design takes precedence over this file. R1 to R31 are its [settled rules](../phase-1-design.md#rules-settled-by-the-specification-review).

## Objective

Let adults find people they already know, agree to be friends, and control who can reach them. Posts in 004 and 005 are private because of the relationships defined here.

## User Scenarios & Testing *(mandatory)*

In the scenarios, An is the signed-in person, and Binh and Chi are other people.

### User Story 1 - Find a person and ask to be friends (Priority: P1)

An types the beginning of Binh's username, sees who matches, and sends a friend request.

**Why this priority**: Without a friend there is nobody to share with.

**Independent Test**: With two accounts, search for one from the other and send a request. The request appears in "Sent" for one and "Received" for the other.

**Acceptance Scenarios**:

1. **Given** Binh has the username `binh.tran`, **When** An searches for `bin` or `@Bin`, **Then** Binh appears with name, username, picture and current relationship.
2. **Given** An types fewer than 3 characters, **When** An searches, **Then** the app says that at least 3 are needed.
3. **Given** a person who turned off search, a person in a block with An, or a person being deleted, **When** An searches for their exact username, **Then** the result is the same as for a name that does not exist. An's own profile is also left out.
4. **Given** no relationship with Binh, **When** An sends a request, **Then** An sees "Request sent" and Binh finds An in "Received".
5. **Given** a request that was already sent, **When** An sends it again, **Then** there is still one request and no error.
6. **Given** Binh has already asked An, **When** An sends a request to Binh, **Then** they are friends at once.
7. **Given** a pending request from An, **When** An cancels it, **Then** it leaves both lists.

---

### User Story 2 - Answer requests and see friends (Priority: P1)

Binh opens the Friends tab, accepts or declines each request, and sees the list of friends.

**Why this priority**: A friendship needs the consent of both people.

**Independent Test**: Send two requests to one account. Accept one and decline the other, then compare what each account sees.

**Acceptance Scenarios**:

1. **Given** a request from An, **When** Binh accepts it, **Then** each appears in the other's friends list.
2. **Given** a request from An, **When** Binh declines it, **Then** it leaves Binh's "Received" list, and An still sees "Request sent" everywhere.
3. **Given** a declined request, **When** An sends it again, **Then** An sees "Request sent" and Binh receives nothing new.
4. **Given** Binh declined An's request, **When** Binh later sends a request to An, **Then** they are friends at once, because An still appears to be asking.
5. **Given** An cancelled the request a moment ago, **When** Binh accepts it, **Then** no friendship is made, and the app says that the item is not available and refreshes the list.
6. **Given** Chi is not the recipient, **When** Chi tries to accept or decline An's request to Binh, **Then** the answer is the same as for a request that does not exist.
7. **Given** more than 20 friends, **When** An scrolls to the end of the list, **Then** the next page is added without missing or repeated people.
8. **Given** a declined request, **When** An cancels it, **Then** An sees no relationship. **When** An sends it again, **Then** An sees "Request sent", and Binh still receives nothing.
9. **Given** two requests sent at the same time, one pending and one declined, **When** 30 days pass, **Then** both disappear for An on the same day.
10. **Given** Binh accepted a request and the answer was lost, **When** Binh accepts again, **Then** Binh sees that they are friends, without an error.

---

### User Story 3 - Remove or block someone (Priority: P1)

An ends a friendship, or blocks a person so that neither can reach the other.

**Why this priority**: People must be able to stop contact before private photos are shared.

**Independent Test**: Make two accounts friends, block one from the other, and try every action from the blocked account.

**Acceptance Scenarios**:

1. **Given** An and Binh are friends, **When** either removes the other and confirms, **Then** the friendship and both close-friend marks end together. Neither is told.
2. **Given** An and Binh are friends, **When** An blocks Binh and confirms, **Then** the friendship, any request and both close-friend marks end together.
3. **Given** An has blocked Binh, **When** Binh searches for An, opens An's profile or picture, or sends a request, **Then** Binh gets the same answer as for a person who does not exist.
4. **Given** An has blocked Binh, **When** An opens "Blocked people", **Then** Binh is listed and can be unblocked. Binh's list does not mention An.
5. **Given** An unblocks Binh, **When** either looks at the other, **Then** there is no relationship. The earlier friendship does not return.
6. **Given** An removed Binh, **When** Binh next asks for An's profile, **Then** Binh sees only the basic details.
7. **Given** An and Binh have blocked each other, **When** An unblocks Binh, **Then** the app shows no relationship, and nothing tells An that Binh's block remains.

---

### User Story 4 - View a person (Priority: P1)

An opens a person from any list and sees what their relationship allows, with the actions that fit it.

**Why this priority**: Every friend action starts here, and it decides what strangers learn.

**Independent Test**: Open the same profile from accounts with each relationship and compare the results with the table in [Who sees what](#who-sees-what).

**Acceptance Scenarios**:

1. **Given** Binh is a friend, **When** An opens Binh's profile, **Then** An sees name, username, picture, bio and preferred activities.
2. **Given** Binh is not a friend, **When** An opens Binh's profile, **Then** An sees name, username and picture, and a note that other details are for friends. The app does not claim that Binh has no bio.
3. **Given** any relationship, **When** the profile is open, **Then** the relationship is written in words and only valid actions are offered.
4. **Given** Binh put An on a close-friends list, **When** An looks at Binh anywhere, **Then** nothing reveals it.
5. **Given** Binh's account is being deleted, **When** An opens Binh's profile, **Then** the app says that the item is not available, and Binh is gone from every list.

---

### User Story 5 - Edit my profile (Priority: P2)

An changes the display name, bio and preferred activities.

**Why this priority**: Friends need to recognize each other, but the profile made at sign-up is enough to begin.

**Independent Test**: Change each field, force-stop the app, open it again and compare. Then open the profile in airplane mode.

**Acceptance Scenarios**:

1. **Given** An's profile, **When** An saves a new display name, **Then** An sees it at once and others see it at their next view.
2. **Given** a bio, **When** An clears it and saves, **Then** the profile has no bio.
3. **Given** a display name that is empty or over 50 characters, or a bio over 300, **When** An saves, **Then** the field shows a translated message, the text stays, and nothing changes on the server.
4. **Given** the phone is offline, **When** An opens the profile, **Then** the last saved copy appears, marked as saved earlier.
5. **Given** the phone is offline, **When** An saves a change, **Then** the app says it is offline, keeps the text on screen and lets An try again.

---

### User Story 6 - Set my picture (Priority: P2)

An chooses or takes a photo as a profile picture, replaces it or removes it.

**Why this priority**: A picture makes search results easier to recognize. Everything else works without one.

**Independent Test**: Set a synthetic photo that contains a location, then check the stored file and view it from another account.

**Acceptance Scenarios**:

1. **Given** a chosen photo, **When** An saves it, **Then** it becomes a square picture without metadata and appears wherever An is shown.
2. **Given** an existing picture, **When** An replaces it, **Then** the new one is shown and the old file is deleted.
3. **Given** an existing picture, **When** An removes it, **Then** a neutral image with the first letter of the display name takes its place.
4. **Given** the picture screen, **When** An is about to save, **Then** the app says that anyone signed in who can find or open the profile can see the picture.
5. **Given** the connection drops while saving, **When** the attempt ends, **Then** the old picture is still in place and An can try again.

---

### User Story 7 - Keep a close-friends list (Priority: P2)

An marks some friends as close, to use that smaller audience for posts.

**Why this priority**: It gives finer control, but sharing with friends works without it.

**Independent Test**: Mark one of two friends as close and check both accounts for any sign of it.

**Acceptance Scenarios**:

1. **Given** Binh is a friend, **When** An marks Binh as close, **Then** Binh appears in An's close-friends list, and Binh sees no difference.
2. **Given** Binh is on the list, **When** An takes Binh off, **Then** Binh remains a friend.
3. **Given** Chi is not a friend, **When** An tries to mark Chi as close, **Then** nothing changes and the item is reported as not available.
4. **Given** Binh was a close friend and was removed, **When** they become friends again, **Then** Binh is not on the list.

---

### User Story 8 - Become friends with a code (Priority: P2)

An creates a code and gives it to Binh in person or in another app. Binh types it and they are friends.

**Why this priority**: It reaches people who turned off search, but search covers the common case.

**Independent Test**: Create a code on one account, type it on a second, then try it on a third.

**Acceptance Scenarios**:

1. **Given** the Friends tab, **When** An creates a code, **Then** the app shows the code, when it expires, that it works once, and that whoever uses it becomes a friend at once.
2. **Given** a valid code, **When** Binh types it in lower case or with spaces or dashes, **Then** An and Binh are friends and An's profile opens on Binh's phone.
3. **Given** a code that is wrong, used by someone else, expired, cancelled, the caller's own, from a person in a block with the caller, or from a person being deleted, **When** it is entered, **Then** the answer is the same in every case: the code cannot be used.
4. **Given** a request between An and Binh, pending or declined, **When** one uses the other's code, **Then** they are friends and no request remains.
5. **Given** 10 open codes, **When** An creates another, **Then** it is refused, and the app explains the limit, says that codes last 7 days and offers to cancel all open codes.
6. **Given** two people enter the same code at the same moment, **When** both are processed, **Then** exactly one becomes a friend.
7. **Given** a code sent to the wrong person, **When** An cancels all open codes and confirms, **Then** none of them works any more.
8. **Given** An and Binh are friends, **When** Binh enters An's code, **Then** An's profile opens and the code can still be used by someone else.
9. **Given** Binh used An's code and the answer was lost, **When** Binh enters the same code again before it expires, **Then** An's profile opens. If they are no longer friends, the code cannot be used.

### Who sees what

| Viewer | In search | Name, username, picture | Bio, activities |
|---|---|---|---|
| The person | No | Yes | Yes |
| Friend, close or not | Yes | Yes | Yes |
| Request sent, received or declined | Yes | Yes | No |
| Former friend, or unrelated | Yes | Yes | No |
| Blocked by the person | No | Not found | Not found |
| Has blocked the person | No | Not found, except name and username in their own blocked list | Not found |
| Anyone, while the person is being deleted | No | Not found | Not found |
| Signed out, without a profile, or being deleted | Refused | Refused | Refused |

"Yes" in search applies only while the person allows being found. Turning search off does not hide a profile from someone who already has a way to it, such as a list.

### Edge Cases

**Connection and interruption**

- Offline: search, lists, other people and codes show "You are offline" and a retry button, never an empty list that looks like "no friends". Actions are refused and are not stored to run later.
- The connection drops after the server has acted but before the phone hears it. The app loads the real state instead of guessing. After an unclear code entry it loads the friends list.
- The app is killed during an action. At the next start the screen shows the server's state: the action happened fully or not at all.
- The app is killed while a profile is being edited. Unsaved text is lost; saved values are not.
- The app is killed after a code is shown. The code cannot be shown again, because only its hash is kept. It still works and counts as open until it is used, cancelled or expires.
- The session ends while a screen is open. The app asks An to sign in again.

**Repeated and simultaneous actions**

- A button is tapped many times quickly: one action is sent, and the button shows that it is working.
- Both people send a request at the same moment: they become friends, with one relationship.
- One person blocks while the other accepts: the block wins, whatever the order.
- Two phones are signed in to one account: the second shows the new state at its next refresh.
- A request, block, close-friend mark or removal is aimed at oneself: the answer is "not available", and nothing changes.
- A limit is reached: the app says to wait, and does not repeat the action by itself.

**Text and languages**

- A Vietnamese keyboard adds accents to a username search: the app explains which characters a username can have.
- `_` in a search matches only an underscore, not any character.
- Names with Vietnamese letters, emoji, or 50 wide characters do not push buttons off the screen.
- A bio or name that contains HTML is shown as plain text.

**Screens and accessibility**

- A 320 dp wide screen, 200% text, or an open keyboard: screens scroll and every action can be reached.
- TalkBack reads a person as one item with name, username and relationship, reads a code one character at a time, and announces results and errors.
- Android's back gesture returns to the previous screen and does not leave the app from a person's profile.

**Stale content**

- A person in an open list blocks An or deletes their account. The next action or refresh gives "not available", and the person leaves the list.
- A page marker is altered or malformed: the request is refused and no data is returned.

## Requirements *(mandatory)*

### Functional Requirements

**Profile**

- **FR-001**: People MUST be able to view and change their own display name (1 to 50 characters), bio (up to 300, optional) and preferred activities.
- **FR-002**: The app MUST show the last saved copy of the person's own profile while offline, marked as saved earlier.
- **FR-003**: People MUST be able to set, replace and remove a profile picture. It MUST be stored as a square of 512 pixels without metadata, and a replaced or removed file MUST be deleted.
- **FR-004**: The app MUST state, before saving a picture, who can see it.
- **FR-005**: A picture MUST be given only to people who may see the profile, checked at each view.

**Finding and viewing people**

- **FR-006**: Search MUST match the beginning of a username, need at least 3 characters, ignore letter case and a leading `@`, and return at most 20 people.
- **FR-007**: Search MUST leave out the searcher, both sides of a block, people who turned off search and people being deleted.
- **FR-008**: The app MUST say that search uses usernames, and MUST NOT send a search for every typed letter.
- **FR-009**: Bio and preferred activities MUST be given only to friends and to the person. Others MUST be told that these details are for friends.
- **FR-010**: A person who does not exist, has blocked the viewer or is being deleted MUST give the same answer.

**Requests and friends**

- **FR-011**: Each pair of people MUST have at most one relationship. Friendship MUST need the consent of both.
- **FR-012**: People MUST be able to send and cancel their own requests. A request to someone who has already asked MUST make both friends, also when that person's request was declined and still looks sent.
- **FR-013**: Only the recipient of a pending request MUST be able to accept or decline it. Repeating an answer MUST give the recipient the current state. The sender MUST get "not found" while they are not friends (R19).
- **FR-014**: A declined request MUST look pending to its sender in every answer, list and order, also after cancelling it and sending it again. The recipient MUST NOT see it again. Pending and declined requests MUST both be removed 30 days after they were sent (R17).
- **FR-015**: People MUST be able to list their friends, close friends, received requests, sent requests and blocked people, in pages. Friends MUST be ordered by the time of friendship and requests by the time of sending, newest first (R19). Nobody MUST be able to list another person's.
- **FR-016**: Either friend MUST be able to end the friendship. This MUST remove both close-friend marks in the same step.

**Close friends**

- **FR-017**: People MUST be able to add current friends to their own close-friends list, and remove them.
- **FR-018**: Nothing MUST tell a person that they are on, or were taken off, someone's close-friends list.

**Blocks**

- **FR-019**: Blocking MUST remove the friendship, requests and close-friend marks in one step, and MUST prevent search, viewing, requests and codes in both directions.
- **FR-020**: Only the person who blocked MUST be able to unblock. Unblocking MUST always succeed, MUST NOT restore anything, and MUST NOT reveal a block by the other person. Blocking someone again MUST be harmless (R18).

**Codes**

- **FR-021**: A code MUST work for one person, last 7 days and make both people friends at once. A person MUST have at most 10 open codes and MUST be able to cancel all of them together. A code entered by a friend of its creator MUST stay unused (R20). The person who used a code MAY repeat it while they are friends (C11).
- **FR-022**: The server MUST store only a hash of a code. The code MUST NOT appear in logs.
- **FR-023**: Every code that cannot be used MUST give the same answer, whatever the reason.

**Common**

- **FR-024**: The server MUST check every request against the current relationships. Hiding a button is not a check.
- **FR-025**: Repeating any action MUST NOT create a second effect. While an action runs, its button MUST NOT start another.
- **FR-026**: After an unclear result, the app MUST load the current state before it shows one.
- **FR-027**: Offline actions MUST be refused with a clear message and MUST NOT be stored to run later.
- **FR-028**: The limits in the design MUST be enforced for search, friend requests, creating and accepting codes, and other reads and writes. The app MUST NOT retry by itself after reaching one.
- **FR-029**: The app MUST explain in plain words what declining, removing and blocking do. Removing and blocking MUST ask for confirmation.
- **FR-030**: Every list MUST have separate states for loading, empty, offline and error.

### Non-Functional Requirements

- **NFR-001**: All text MUST exist in English and Vietnamese, and MUST work in light and dark themes.
- **NFR-002**: Screens MUST work at 320 dp width and 200% text, with touch targets of at least 48 dp.
- **NFR-003**: Every control MUST have a TalkBack label and state. No meaning MUST depend on color alone.
- **NFR-004**: Names, bios, search text, codes and relationships MUST NOT appear in logs.
- **NFR-005**: Tests MUST use invented people and synthetic pictures.

### Key Entities

- **Profile**: a person's username, display name, bio, preferred activities, picture and search setting.
- **Relationship**: how one person relates to another: none, request sent, request received, friend or blocked.
- **Close-friends list**: friends chosen by one person, visible only to that person.
- **Block**: one person's decision to end contact in both directions.
- **Invite code**: a short code that makes its creator and one other person friends.

## Success Criteria *(mandatory)*

- **SC-001**: Every action and view in this feature is tested as each of the nine viewer types in the [security model](../../docs/SECURITY_MODEL.md#test-matrix), as a person without a profile and as a person being deleted, and no result differs from the expected one.
- **SC-002**: Two people can become friends through search and through a code on two phones or emulators, in both languages.
- **SC-003**: The first request made after a removal or a block is refused, or limited to basic details, in every test.
- **SC-004**: Every answer the sender can get is identical for a pending and a declined request, from sending it until it is removed after 30 days.
- **SC-005**: Ten quick taps on each action leave one relationship and show no error.
- **SC-006**: Force-stopping the app during each action, 5 times each, never leaves a half-finished relationship.
- **SC-007**: Every screen can be completed with TalkBack only, and at 320 dp with 200% text, in both languages, without cut-off text or an unreachable action.
- **SC-008**: Each action tried in airplane mode shows the offline message and changes nothing after the connection returns.

## Assumptions

- The person is signed in and has a profile. Creating the profile, with username, age and terms, belongs to 002-authentication.
- Choosing, taking and uploading a photo use the parts built in 004-private-photo-sharing.
- The "Blocked people" screen is built once, in 006-privacy-settings. Blocking, unblocking and the list behind the screen belong here.
- A profile picture is not queued like a post. If saving fails, the person tries again.
- The switches for being found in search and for the default audience are shown in 006-privacy-settings. This feature stores both on the server and obeys the search setting.
- There are no notifications in Phase 1. A person sees new requests when they open or refresh the Friends tab.
- 320 dp, 200% and 48 dp are this specification's own test values. The design does not set any.

## Out of Scope

- Changing a username, and searching by name, email or phone number.
- Reading the phone's contacts, friend suggestions, mutual friends, and showing one person's friends to another.
- Links, QR codes, the Android share sheet, and a list of open codes.
- Notifications about requests (F07) and groups (F18).
- Posts on a person's profile and reporting a person (005).
