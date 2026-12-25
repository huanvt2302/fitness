# Feature Specification: Private Photo Sharing

**Status**: approved for building by the owner's instruction of 2026-12-25, "implement phase 1"; not reviewed line by line.

**Feature Branch**: `002-phase-1-private-social`, shared by all Phase 1 features

**Created**: 2026-12-25

**Feature ID**: F04 (depends on F01, F02 and F03; F05 depends on it)

**Input**: "implement phase 1", and the [shared Phase 1 design](../phase-1-design.md), which takes precedence over this file. R1 to R31 are its [settled rules](../phase-1-design.md#rules-settled-by-the-specification-review).

## Objective

A person chooses or takes one picture, decides who may see it, and publishes it. The post reaches the server once, even on a bad connection. Only the people the author chose can open the picture, and the author can change or delete the post later.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Publish a picture to a chosen audience (Priority: P1)

A person opens the compose screen, chooses a picture from the phone, adds a caption if they want one, checks the audience and publishes.

**Why this priority**: This is the feature. The other stories protect or extend it.

**Independent Test**: With one test account, choose a synthetic picture that contains location data, publish it without changing the audience, and check the stored post and file.

**Acceptance Scenarios**:

1. **Given** the compose screen, **When** the person chooses a picture, **Then** Android's own picture picker opens, no photo permission is requested, and the chosen picture appears upright.
2. **Given** a person who never changed their default audience, **When** the compose screen opens, **Then** it says in words that only they will see the post.
3. **Given** a person whose default audience is friends, **When** the compose screen opens, **Then** it says that friends will see the post, and the person can change this before publishing.
4. **Given** a chosen picture and no caption, **When** the person publishes, **Then** the post is created with the audience shown on the screen.
5. **Given** a picture with location data, **When** it is uploaded, **Then** the uploaded file already contains no metadata, and neither does the stored file.
6. **Given** a caption of 1,001 characters, **When** the person tries to publish, **Then** the caption field explains the limit, the text is kept and nothing is sent.
7. **Given** the picture picker, **When** the person closes it without choosing, **Then** the compose screen is unchanged and no error is shown.
8. **Given** a file that cannot be read as a picture, **When** it is chosen, **Then** a message asks for another picture and the caption and audience are kept.
9. **Given** a screen 320 dp wide with text at 200%, **When** the person composes a post, **Then** the picture, caption, audience and publish button can all be reached by scrolling, and no text is cut off.
10. **Given** TalkBack, **When** the person moves through the compose screen, **Then** the picture, caption, audience and buttons are announced with their name, value and state, in reading order.
11. **Given** the app in Vietnamese or in English, **When** the person publishes, **Then** every label, message and audience description is in that language.

---

### User Story 2 - Only the chosen people see the picture (Priority: P1)

A permitted friend opens the picture. Anyone else gets the same answer as for a picture that does not exist.

**Why this priority**: A private photo that reaches the wrong person is the most harmful failure of the product.

**Independent Test**: Publish one post for each audience and request it as each of the nine viewers in the [test matrix](../../docs/SECURITY_MODEL.md#test-matrix).

**Acceptance Scenarios**:

1. **Given** a post for friends, **When** a current friend opens it, **Then** the picture is shown.
2. **Given** a post for close friends, **When** a friend who is not on the author's list requests it, **Then** the answer is identical to the one for a missing post.
3. **Given** a post for only the author, **When** anyone else requests the post or its picture, **Then** the answer is identical to the one for a missing post.
4. **Given** a friend who has seen the picture, **When** the friendship ends or either person blocks the other, **Then** the next view is refused, even though the friend's phone has a saved copy.
5. **Given** a link issued by the server, **When** more than 60 seconds pass, **Then** the link no longer works.
6. **Given** a post for close friends, **When** a close friend reads it, **Then** nothing in the answer tells them which audience was chosen.
7. **Given** an offline phone with a saved copy, **When** the person opens the post, **Then** the saved picture is shown and the screen says that the phone is offline.
8. **Given** an offline phone without a saved copy, **When** the person opens the post, **Then** the picture area says that the picture is not available offline and offers to try again.
9. **Given** TalkBack, **When** focus reaches a picture, **Then** it announces a picture by the author's name, and the caption is read as text.

---

### User Story 3 - The post arrives once, despite a bad connection (Priority: P1)

A person publishes without a connection, or loses it halfway. The post waits on the phone and is sent later. It never appears twice.

**Why this priority**: Gyms and outdoor routes often have weak signal. A lost or doubled post damages trust.

**Independent Test**: Publish in airplane mode, force-stop the app, reconnect and open the app. Then repeat with the connection cut after each step of the upload.

**Acceptance Scenarios**:

1. **Given** airplane mode, **When** the person publishes, **Then** the post is saved on the phone and shown as waiting, with its picture and audience.
2. **Given** a waiting post and an open app, **When** the connection returns, **Then** the post is sent without another action.
3. **Given** a waiting or partly sent post, **When** the app is force-stopped and opened again, **Then** sending continues and exactly one post exists.
4. **Given** the compose screen, **When** the person taps publish several times quickly, **Then** one post is created.
5. **Given** a post that the server created but whose answer was lost, **When** the phone tries again, **Then** it receives the first post, and no second one is created.
6. **Given** a post that failed for a reason that waiting cannot solve, **When** the person looks at it, **Then** they see the reason in their language and can try again or cancel, with nothing lost.
7. **Given** a waiting post, **When** the person cancels it, **Then** the post and its picture leave the phone and are never published later.
8. **Given** a "too many requests" answer, **When** the phone retries, **Then** it waits at least as long as the server asked.
9. **Given** a picture that was uploaded more than 24 hours ago but never used, **When** the phone continues, **Then** it uploads the picture once more under a new ID and publishes one post.
10. **Given** a waiting post, **When** the person signs out, **Then** the post and its picture are deleted from the phone and are not sent for the next account.
11. **Given** a post that the author deleted on another phone, or that was removed, **When** this phone still tries to send it, **Then** the server refuses it, no post appears again, and the waiting entry leaves the phone.
12. **Given** a post first sent more than 30 days ago without a clear answer, **When** the phone would try again, **Then** it stops and shows the post as failed.
13. **Given** a session that ended by itself while a post waited, **When** the same person signs in again, **Then** the post is sent. **When** another person signs in instead, **Then** it is deleted first.

---

### User Story 4 - Change or delete a post (Priority: P2)

The author corrects the caption, changes the audience, or deletes the post.

**Why this priority**: People make mistakes with private pictures and need to correct them quickly. It needs published posts first.

**Independent Test**: Publish a post for friends, open it as a friend, narrow the audience, check that the friend is refused, then delete it.

**Acceptance Scenarios**:

1. **Given** the author's own post, **When** they change the caption, **Then** everyone who may see the post gets the new caption at the next view.
2. **Given** a post for friends, **When** the author changes it to only themselves, **Then** a friend's next view of the post or picture is refused.
3. **Given** the author's own post, **When** they empty the caption, **Then** the caption is removed and the picture stays.
4. **Given** the author's own post, **When** they choose delete, **Then** the app asks for confirmation and explains that saved copies and screenshots cannot be recalled.
5. **Given** a confirmed deletion, **When** anyone requests the post or its picture, **Then** the answer is identical to the one for a missing post, and the stored file, caption, comments and reactions are erased afterwards.
6. **Given** a friend who may see a post, **When** a change or deletion is requested with that friend's account, **Then** it is refused and the post is unchanged.
7. **Given** no connection, **When** the author saves a change or deletes, **Then** the app says that a connection is needed, keeps the entered text and does not claim success.
8. **Given** a repeated tap on delete, **When** the second request arrives, **Then** the author sees a deleted post and no error.

---

### User Story 5 - Take a picture (Priority: P2)

A person takes a new picture with the phone's camera app and uses it in a post.

**Why this priority**: It is a shortcut. A person can also take the picture first and choose it as in User Story 1.

**Independent Test**: On an emulator with its simulated camera, take a picture and publish it.

**Acceptance Scenarios**:

1. **Given** the compose screen, **When** the person takes a picture and accepts it, **Then** it appears upright as the draft, and FitnessCircle has not asked for a camera permission.
2. **Given** the camera app, **When** the person goes back without taking a picture, **Then** the compose screen is unchanged and no error is shown.
3. **Given** a phone without a camera app, **When** the person chooses to take a picture, **Then** the app says that this is not available, and choosing a picture still works.
4. **Given** a picture from the camera, **When** the draft is ready or the camera was cancelled, **Then** the temporary original in the app's folder is deleted.

### Edge Cases

- The phone rotates, changes text size or is folded while the picker or camera is open. The result arrives once and is not lost.
- Android ends the app while the camera is open, or while a draft is being written. The draft is not restored, and its files are deleted at the next start.
- The picture is a HEIC file, a very wide panorama, a transparent image or an animation. The result is one still JPEG of at most 2048 px on the longer side.
- The chosen picture lives in a cloud album and cannot be downloaded. The app treats it as an unreadable picture.
- The phone has no free space while a draft or waiting post is saved. The person sees a storage message, and no half-saved post remains.
- The connection changes between Wi-Fi and mobile data during an upload.
- The upload link expires before the file is sent. The phone asks for a new one.
- The session ends while a post waits. Nothing is sent without a valid session.
- The person cancels at the moment when the server creates the post. The phone also asks the server to delete the post, and a "not found" answer counts as done.
- The friend is removed while the picture is on the screen. The rule applies at the next view.
- The caption contains emoji, line breaks, Vietnamese accents or text that looks like HTML. It is shown as plain text, and the limit counts characters, not bytes.
- The server has no photo storage configured. Publishing reports that the function is not available, and the post stays on the phone.
- The API is unreachable behind its proxy, for example during an update. The phone treats this as offline, and the post waits.
- The API stops between storing a finished picture and saving its record. A job removes the unused file.

## Requirements *(mandatory)*

### Functional Requirements

**Choosing and preparing a picture**

- **FR-001**: A person MUST be able to choose one picture with Android's picture picker. The app MUST NOT request broad access to photos.
- **FR-002**: A person MUST be able to take one picture with the phone's camera app. The app MUST NOT request a camera permission. If no camera app exists, the app MUST say so and keep choosing available.
- **FR-003**: The phone MUST turn the picture into a new JPEG that is upright, at most 2048 px on the longer side and free of metadata, before anything is uploaded.
- **FR-004**: The app MUST delete the temporary original as soon as the draft is ready, fails or is cancelled. At start it MUST delete picture files that belong to no waiting post, and no others (R27).
- **FR-005**: A picture that cannot be read MUST give a clear message and MUST NOT remove the caption or the chosen audience.
- **FR-006**: A person MUST be able to replace or discard the draft picture. Discarding MUST delete its file.

**Composing**

- **FR-007**: The compose screen MUST always show the audience in words. It MUST start from the person's default audience, or from only themselves when the server has not just confirmed the default (C18).
- **FR-008**: The audiences are only me, friends and close friends. The server MUST refuse any other value and MUST use only me when none is given.
- **FR-009**: A caption is optional and has at most 1,000 characters. The phone and the server MUST apply the same rule.
- **FR-010**: A post MUST be published only after an explicit action on the compose screen. Publishing MUST NOT be offered after a workout, and nothing from an activity is attached.

**Sending**

- **FR-011**: Publishing MUST save the post and its picture on the phone before the first network request.
- **FR-012**: The app MUST show each unsent post with its picture, audience and state: waiting, uploading or failed.
- **FR-013**: The phone MUST retry by itself while the app process is alive and when the app opens, with growing delays, and MUST respect the wait that the server asks for. Only a lost connection, an answer that counts as offline (R29), "too many requests" and a server failure are retried without the person.
- **FR-014**: Repeated taps, repeated requests, lost answers and a killed app MUST lead to exactly one post. The draft's ID is the post's ID (R27). The ID of a deleted or removed post MUST NOT create a post again, and the phone MUST stop trying 30 days after the first attempt (R22).
- **FR-015**: A failed post MUST keep its picture, caption and audience, show a translated reason, and offer to try again or cancel.
- **FR-016**: Cancelling MUST delete the unsent post and its picture from the phone and MUST prevent later publication. If the server may already have the post, cancelling MUST also delete it there. An uploaded but unused picture is removed from the server.
- **FR-017**: Unsent posts MUST belong to one account. They MUST be deleted at sign-out and before another account opens. They MUST be kept when a session ends by itself (R4, R5).

**Storing**

- **FR-018**: The server MUST decide the file type from the content, accept only JPEG up to 10 MB, because the phone sends nothing else (C9), refuse files that cannot be decoded, store a newly encoded picture without metadata, and delete the uploaded original. A JPEG that was cut off but can still be decoded is accepted.
- **FR-019**: A post MUST contain exactly one picture that belongs to the author, has been checked by the server and is not used by another post.
- **FR-020**: A picture that is not used within 24 hours MUST be removed from the server. When a picture is missing, not ready or already used, the phone MUST upload it once more under a new ID and then show a failure (R22).
- **FR-021**: Uploads and new posts MUST be limited per person with the values in the shared design. Sending one file may take up to 5 minutes (R27).

**Viewing**

- **FR-022**: The server MUST check permission on every request for a post or picture. A refusal MUST be identical to the answer for something that does not exist.
- **FR-023**: A picture link MUST expire after 60 seconds. Neither the link nor a storage key may reach the interface.
- **FR-024**: The interface MUST receive pictures only through the app-only address in the shared design. Unknown or forbidden addresses MUST give the same "not found" answer.
- **FR-025**: A saved copy MUST be shown only after permission is confirmed for that view, or while the phone is offline. A saved copy MUST be deleted when the server answers "not found", and MUST be kept after a failure that says nothing about permission (R27). Saved copies MUST stay within 100 MB and MUST be deleted at sign-out and when a session ends by itself.
- **FR-026**: The screen MUST tell loading, offline and unavailable pictures apart, and MUST keep the picture's space so that the layout does not jump.
- **FR-027**: Only the author MUST receive the audience of a post.

**Changing and deleting**

- **FR-028**: The author MUST be able to change the caption and audience. A missing value keeps the current one, and an empty caption removes it. The picture cannot be replaced. A change that is based on an older state of the post MUST be refused, and the person MUST be asked again (C18).
- **FR-029**: A changed audience MUST apply from the next request.
- **FR-030**: The author MUST be able to delete a post after confirming. The post MUST be unreachable at once, and its file, caption, comments and reactions MUST be erased by a background job. The empty record stays 30 days, so that a late retry cannot create the post again (R22).
- **FR-031**: A person who may see a post but is not its author MUST be refused when changing or deleting it. A person who may not see it MUST get "not found".
- **FR-032**: Changing and deleting need a connection. Without one, the app MUST say so and keep the entered text.

### Non-Functional Requirements

- **NFR-001**: Logs MUST NOT contain captions, picture content, tokens, or picture links with their signature.
- **NFR-002**: All text MUST exist in English and Vietnamese, in light and dark themes.
- **NFR-003**: Compose, waiting, view, edit and delete MUST work with TalkBack, with text at 200%, on a screen 320 dp wide, and with touch targets of at least 48 dp. State MUST NOT be shown by color alone, and a state change MUST be announced.
- **NFR-004**: Requests and answers MUST contain no health, route or location field.
- **NFR-005**: Automated tests MUST use synthetic pictures and invented coordinates.
- **NFR-006**: No stored file may stay behind without a record that names it, also when the server stops halfway (R28).

### Key Entities

- **Draft**: a prepared picture on the phone that has not been published.
- **Pending post**: a post that the person published and the server has not confirmed. It has a caption, audience, state and reason for failure.
- **Post**: a published picture with author, optional caption, audience and time.
- **Picture (media)**: a stored file with its owner and size. It is awaiting upload, ready or rejected, and belongs to at most one post.
- **Saved copy**: a picture kept on the viewer's phone to save data and to show while offline.

## Dependencies

- F01 for a session, F02 for the default audience, F03 for friends, close friends, blocks, the limits, the job loop and the access matrix.
- Photo storage (D5 in the [roadmap](../../docs/ROADMAP.md#open-decisions)) is not chosen yet. Local tests do not need it. Real use does.

## Out of Scope

- More than one picture in a post, video, filters, cropping, drawing and tags of people.
- The feed, a person's list of posts, comments, reactions, hiding and reporting. See F05.
- Setting the default audience, blocked people and account deletion. See F15.
- Attaching an activity summary, and the audience "selected group" (F18).
- Sending while the app process is not running (P10).
- Restoring a draft that was not published before the app was closed.
- Notifications about posts, and downloading or sharing a picture outside the app.
- A written description of the picture for screen readers. The contracts have no field for it.

## Success Criteria *(mandatory)*

- **SC-001**: For every audience and all nine kinds of viewer, a person without a profile and a person being deleted, 100% of forbidden requests for a post or picture are refused, with an answer identical to that for a missing item.
- **SC-002**: With the app force-stopped at 20 different moments of publishing, each attempt ends with exactly one post after the app is opened with a connection.
- **SC-003**: No uploaded or stored test picture contains the invented location that was in its source.
- **SC-004**: After a friend is removed or blocked, or the audience is narrowed, the next view is refused in every test. A link issued earlier stops within 60 seconds.
- **SC-005**: After deletion, the post is refused at the next request, and its stored file is gone after the background job has run.
- **SC-006**: Publishing, cancelling, editing and deleting can each be completed with TalkBack alone, in both languages, and at 320 dp with text at 200%.
- **SC-007**: After sign-out, the phone holds no draft, pending post or saved picture of that account.
- **SC-008**: After every upload test, including stops halfway, the storage holds no file without a record once the due jobs have run.

## Assumptions

- Accounts belong to adults, as F01 requires.
- Android's picker and the phone's camera app keep their own behavior. FitnessCircle does not control whether a camera app also saves the picture in the gallery.
- A refusal cannot recall a screenshot, a copy that someone saved, or a link issued in the previous 60 seconds.
- An emulator is enough for the logic. Camera and picker behavior on a named phone is claimed only after a test on that phone.
