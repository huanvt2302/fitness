# Feature Specification: Private Social Feed

**Feature Branch**: `002-phase-1-private-social`, shared by all Phase 1 features

**Created**: 2026-12-25

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement Phase 1; not reviewed line by line.

**Feature ID**: F05

**Input**: The owner's instruction "implement phase 1", the [shared Phase 1 design](../phase-1-design.md) and F05 in the [feature catalog](../../docs/FEATURE_CATALOG.md).

## Objective

Let a person see the posts that friends chose to share with them, respond in a small and private way, and act on content they do not want to see. Nobody else learns that a post exists.

The shared design is authoritative for routes, limits and decisions P1 to P15. This document says what a person must be able to do and how to check it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Read the private feed (Priority: P1)

A person opens the Feed tab and sees their own posts and the posts they are allowed to see, newest first.

**Why this priority**: It is the reason to share a photo at all, and it is where a privacy fault would do the most harm.

**Independent Test**: Create posts for the nine viewer types in the [security model](../../docs/SECURITY_MODEL.md#test-matrix) and read the feed as each one.

**Acceptance Scenarios**:

1. **Given** a friend's post for friends, **When** the person opens the feed, **Then** the post shows its picture, author, caption, time, reactions and number of comments.
2. **Given** a post for close friends, **When** a friend who is not on the author's close-friends list opens the feed, **Then** the post is absent and nothing suggests that it exists.
3. **Given** another person's post, **When** it is shown, **Then** its audience is not shown. The author sees the audience of their own post in words.
4. **Given** 45 permitted posts, **When** the person scrolls to the end, **Then** each post appears once, also when a new post is published during scrolling.
5. **Given** a post on screen, **When** its author removes the friendship, blocks the person or deletes the post, **Then** the post is gone at the next refresh, and opening it says that it is not available.
6. **Given** no permitted posts, **When** the feed opens, **Then** it explains that the feed is empty and offers to find friends or share a photo.
7. **Given** nobody is signed in, **When** the feed is requested, **Then** it is refused and the sign-in screen opens.

---

### User Story 2 - Respond to a post (Priority: P1)

A person opens a post, chooses one reaction, reads the comments and writes one.

**Why this priority**: Without a response, sharing has little value for a small group of friends.

**Independent Test**: With two friends and one unrelated person, react, change the reaction, comment and delete, and read the post again as each one.

**Acceptance Scenarios**:

1. **Given** a visible post, **When** the person chooses a reaction, **Then** it counts once and is marked as theirs.
2. **Given** an existing reaction, **When** the person chooses another, **Then** the new one replaces it. **When** they choose the same one again, **Then** it is removed.
3. **Given** a visible post, **When** the person sends a comment of 1 to 500 characters, **Then** it appears once at the end of the comments and the number of comments is correct.
4. **Given** a comment that is empty or longer than 500 characters, **When** it is sent, **Then** the field shows what is wrong and keeps the text.
5. **Given** a comment sent as the connection breaks, **When** the person sends it again from the same screen, **Then** the post has that comment once.
6. **Given** a comment, **When** its author or the post's author deletes it, **Then** it disappears for everyone. No other person is offered this action, and the server refuses it from them.
7. **Given** a comment by someone in a block with the reader, **When** the post is opened, **Then** the comment, the reaction and their share of the counts are left out.
8. **Given** a post that the person may not see, **When** they try to read, comment or react by its ID, **Then** the answer is the same as for a post that does not exist.

---

### User Story 3 - Report a person, post or comment (Priority: P2)

A person reports something harmful and is told that the report was received.

**Why this priority**: Google Play expects it for user content, and a private group can still contain abuse. It has value only together with User Story 4.

**Independent Test**: Report one item of each kind, repeat one report, and check the stored reports.

**Acceptance Scenarios**:

1. **Given** a visible person, post or comment, **When** the person chooses a reason and sends the report, **Then** a confirmation appears and one open report is stored.
2. **Given** a report that was already sent, **When** the same person sends it again, **Then** they see the same confirmation and no second report is stored.
3. **Given** the report form, **When** no reason is chosen, **Then** it cannot be sent and says that a reason is needed. Details are optional, up to 1000 characters.
4. **Given** a target the person cannot see, **When** they report its ID, **Then** the answer is that it is not available.
5. **Given** a sent report, **When** the reported person uses the app, **Then** nothing tells them about the report or who sent it.
6. **Given** no connection, **When** the report is sent, **Then** the app says that it was not sent and keeps the reason and details on screen.

---

### User Story 4 - Handle reports on the server (Priority: P2)

The operator lists open reports with a command and closes each one, with or without removing the content.

**Why this priority**: A report that nobody can act on protects no one.

**Independent Test**: Create reports for a post and a comment, dismiss one and remove the other, and read the feed as each viewer.

**Acceptance Scenarios**:

1. **Given** open reports, **When** the operator runs `fitness-api reports`, **Then** they are listed oldest first with report ID, date, kind of target, target ID, reason, details and the reported text.
2. **Given** a reported post or comment, **When** the operator runs `fitness-api resolve <report> remove`, **Then** the content is gone from the next request of every person, its author included, and the report is closed as acted on.
3. **Given** an open report, **When** the operator runs `fitness-api resolve <report> dismiss`, **Then** the content stays and the report is closed as dismissed.
4. **Given** a closed report, an unknown report ID or an unknown action, **When** `resolve` runs, **Then** it changes nothing, says why and ends with an error status.
5. **Given** a reported post that its author has deleted, **When** reports are listed, **Then** the report says that the content is no longer available, and it can be dismissed.
6. **Given** no open reports, **When** the operator lists them, **Then** the command says so and ends normally.

---

### User Story 5 - Read the last feed without a connection (Priority: P2)

A person opens the app offline and sees the last first page of the feed, clearly marked with the time it was saved.

**Why this priority**: The app must stay useful in a gym with no signal, but a copy must never look current.

**Independent Test**: Load the feed, turn on airplane mode, force-stop the app and open it again.

**Acceptance Scenarios**:

1. **Given** a loaded feed, **When** the app is force-stopped and opened offline, **Then** the saved page is shown with its saved time and a message that the phone is offline.
2. **Given** the saved page, **When** a picture was saved on the phone, **Then** it is shown. **When** it was not, **Then** a neutral placeholder is shown and the rest of the post stays readable.
3. **Given** the saved page, **When** the person opens a post, **Then** the post is shown, and the comments area says that comments need a connection.
4. **Given** the phone is offline, **When** the person reacts, comments, hides or reports, **Then** the app says that a connection is needed, changes nothing and keeps typed text. Nothing is sent later without the person.
5. **Given** the saved page, **When** the connection returns and the feed is refreshed, **Then** the new page replaces the saved one completely, also when the new page is empty.
6. **Given** no saved page, **When** the feed opens offline, **Then** the app says that it is offline and offers to try again.
7. **Given** a saved page, **When** the person signs out, or another person signs in, **Then** the saved page and pictures are gone.

---

### User Story 6 - Hide a post (Priority: P3)

A person removes one post from their own feed without telling its author.

**Why this priority**: It is a gentle alternative to reporting or removing a friend, and the feed works without it.

**Independent Test**: Hide a friend's post, refresh, undo, refresh again.

**Acceptance Scenarios**:

1. **Given** a friend's post, **When** the person hides it, **Then** it leaves their feed at once, stays hidden after a restart, and a message offers to undo.
2. **Given** that message, **When** the person chooses undo, **Then** the post returns to its place in the feed.
3. **Given** a hidden post, **When** its author or another friend opens the feed, **Then** nothing has changed for them.
4. **Given** the person's own post, **When** its actions are shown, **Then** hiding is not offered, and the server refuses it with a conflict.
5. **Given** a post hidden while online, **When** the phone then goes offline, **Then** the saved page does not show the hidden post.

### Edge Cases

- **Repeated taps**: quick taps on a reaction end with the last choice, counted once. Repeated taps on Send, Delete, Hide or Report have the effect of one.
- **App killed while a comment is being sent**: the comment is either stored once or not at all. Text that was not sent is lost, because comment text is not saved on the phone.
- **App killed while the feed is being saved**: the earlier saved page or the new one is shown, never a mix.
- **Post removed while it is open**: the next action says that the post is not available and returns to a feed without it.
- **Deleting something that is already deleted**: the item disappears from the screen, and no error remains.
- **Relationship changes while a comment is being written**: sending says that the post is not available. The author does not learn of the attempt.
- **A comment added during paging**: it is not shown twice when a later page contains it.
- **Damaged or old page position**: the server answers 400. The app starts again from the first page.
- **Photo storage not configured or not reachable**: captions, comments and reactions still work, and pictures show the placeholder.
- **Too many requests**: the app asks the person to wait and keeps their text.
- **Text**: line breaks are kept. HTML, links and emoji are shown as typed text. Control characters other than a line break are refused with a message.
- **Long names and long words**: they wrap and do not push buttons off the screen.
- **Small screen and large text**: at 320 dp wide with text at 200%, every action can be reached by scrolling, also with the keyboard open.
- **TalkBack**: each post is announced with author, time and caption. Each reaction says its name, count and whether it is chosen. Results of actions are announced, and focus does not jump to the top after a change.
- **Language**: messages, times and counts follow the chosen language, English or Vietnamese. What people wrote is never translated.

## Requirements *(mandatory)*

### Functional Requirements

**Feed**

- **FR-001**: The feed MUST contain the person's own posts and the posts that the shared visibility rule permits at the time of the request, without posts they have hidden.
- **FR-002**: The feed MUST be ordered by publishing time, newest first, with the post ID as the second key. Pages MUST have 20 posts by default and MUST NOT repeat or skip a post because a new one was published.
- **FR-003**: Audience MUST be sent only to a post's author. The app MUST NOT show another person a hint about it.
- **FR-004**: A missing post and a post that is not permitted MUST give the same answer, in every action of this feature.
- **FR-005**: The feed MUST have distinct states for loading, empty, failed with retry, end of list and offline.

**Comments and reactions**

- **FR-006**: A person who can see a post MUST be able to have at most one reaction on it, change it and remove it. The four kinds are those in the shared types.
- **FR-007**: A person who can see a post MUST be able to read its comments, oldest first and in pages, and add one of 1 to 500 characters.
- **FR-008**: Repeating the same comment request MUST NOT create a second comment. The phone MUST reuse the comment's ID until the server has answered or the person leaves the screen or changes the text.
- **FR-009**: A comment MUST be deletable by its author and by the post's author, while they can see the post, and by nobody else. The app MUST offer the action only where the server says it is allowed, and MUST ask for confirmation.
- **FR-010**: Comments, reactions and counts MUST leave out people in a block with the viewer, people being deleted and removed comments. The number of comments MUST match the comments that the viewer can list.

**Hide and report**

- **FR-011**: A person MUST be able to hide a visible post of someone else and undo it directly afterwards. Its author MUST NOT be told.
- **FR-012**: A person MUST be able to report a visible person, post or comment with one reason from the shared types and optional details of up to 1000 characters. Reporting oneself MUST be refused.
- **FR-013**: Repeating a report MUST be harmless. The reported person MUST NOT be told about it.

**Operator commands**

- **FR-014**: The operator MUST be able to list open reports and close one with `dismiss` or `remove`, using the commands in decision P14.
- **FR-015**: `remove` MUST take down the post or comment and close the report as one change. The content MUST be refused from the next request.
- **FR-016**: Report details and reported text MUST appear only in the output of the list command, never in a log. The output MUST NOT name the reporter.
- **FR-017**: Until open point O1 is decided, `remove` on a report about a person MUST change nothing and say that only `dismiss` is available.

**Offline copy**

- **FR-018**: The phone MUST save the first feed page after each successful load, replacing the earlier copy completely, and show it with its saved time when there is no connection.
- **FR-019**: The saved page MUST NOT be used after the server has refused a request, and MUST NOT be shown when nobody is signed in.
- **FR-020**: After a hide, delete, block or removal of a friend on this phone, the saved page MUST no longer show the posts concerned.
- **FR-021**: Reactions, comments, hides and reports MUST need a connection. They MUST NOT be queued.

### Non-Functional Requirements

- **NFR-001**: Every route MUST have tests for the nine viewer types in the security model.
- **NFR-002**: Captions, comments, report details and people's names MUST NOT appear in logs.
- **NFR-003**: Touch targets MUST be at least 48 dp. State MUST NOT be shown by color alone, and text contrast MUST be at least 4.5 to 1, in both themes.
- **NFR-004**: All interface text MUST exist in English and Vietnamese.
- **NFR-005**: Text from people MUST be shown as text and never run or loaded as markup.

### Business Rules

- **BR-001**: The order of the feed is time only. There is no ranking, suggestion, public count of views or list of who reacted.
- **BR-002**: Limits and text rules come from the shared Rust rules. The interface shows their result and does not repeat them.
- **BR-003**: Tests use invented people, text and pictures.

### Key Entities

- **Feed page**: posts, the position of the next page and, for a saved copy, the time it was saved.
- **Comment**: text by one person on one post, with its time and whether the viewer may delete it.
- **Reaction**: one of four kinds, at most one per person and post.
- **Hidden post**: one person's choice not to see one post in the feed.
- **Report**: who reported, the target, reason, optional details, and whether it is open, acted on or dismissed.

## Success Criteria *(mandatory)*

- **SC-001**: In the test matrix, every request from a person without permission is refused, for every route of this feature.
- **SC-002**: With 45 permitted posts and new posts published between pages, each of the 45 appears exactly once.
- **SC-003**: Ten quick taps on Send give one comment, and ten on a reaction leave at most one reaction.
- **SC-004**: After 10 forced stops in airplane mode, the saved page opens each time with its saved time.
- **SC-005**: A post is absent from the first refresh after its author narrows the audience, removes the friendship, blocks the person or deletes it.
- **SC-006**: Reading, reacting, commenting, hiding and reporting can each be completed with TalkBack only, and at 320 dp wide with 200% text, in both languages.
- **SC-007**: After the operator removes a reported post, no person can read it or get a new picture link.
- **SC-008**: After sign-out, the phone holds no saved feed page and no saved picture.

## Assumptions

- Accounts, friends, blocks and posts from specifications 002, 003 and 004 exist. Tests can create this data directly.
- A comment by a friend of the author can be seen by everyone who may see the post, with the commenter's name, username and picture, also when the two readers are not friends.
- Hiding affects the feed only. A hidden post can still be seen on its author's page.
- The operator has access to the server's command line, which is outside the app. Leaving the reporter out of the list keeps their identity from anyone who sees the output.

## Dependencies

- Migration `0002_private_social.sql`, the shared types and the shared rules, which are fixed before this work.
- A sign-in service and photo storage for a complete test. Without them, API tests use the local test services.

## Out of Scope

- Creating, editing and deleting posts, and pending uploads: 004.
- Friends, blocking and the person page: 003.
- Notifications about comments and reactions: F07.
- Groups, replies to a comment, mentions, editing a comment and a list of who reacted.
- An admin screen, suspending a person, appeals and automatic moderation.
- A list of hidden posts.
- Image descriptions written by the author.

## Open Points

These are not settled by the shared design. The rule in the last column applies until the owner decides.

| # | Point | Used until decided |
|---|---|---|
| O1 | What `remove` does for a report about a person | FR-017: only `dismiss` |
| O2 | Several people report the same content | `resolve` closes only the named report. The others show that the content is gone and are dismissed one by one |
| O3 | The operator cannot see a reported picture with the commands | The list says that the post has a picture and gives its post ID |
| O4 | An author is not told that a post was removed, and how long its files are kept is not stated | The post disappears without a message |
| O5 | A former friend cannot delete their own earlier comments one at a time | As in the design. `DELETE /me/content` removes all of them |
| O6 | A person can no longer be reported once either side has blocked the other | As in the design |
| O7 | The same person reports content again after an earlier report was closed | Counted as a repeat; no new report |
| O8 | The server answers with an error such as 502 while the phone has a connection | An error with retry, not the saved page |
