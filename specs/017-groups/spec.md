# Feature Specification: Private Groups and Notifications

**Status**: approved for building by the owner's instruction of 2026-12-25 to implement the remaining phases; not reviewed by the owner.

**Feature Branch**: `006-phase-6-social-groups`, shared by all Phase 6 features

**Created**: 2026-12-25

**Feature ID**: F18 (Workout Groups), with the list of notifications for Phase 6

**Input**: "hãy implement các phase còn lại", and the [shared Phase 6 design](../phase-6-design.md). The design takes precedence over this file.

## Objective

Let a person share photos with a chosen circle of friends, in a group that nobody can find or join without an invitation.

## User Scenarios & Testing *(mandatory)*

An owns the group "Morning run". Binh and Chi are An's friends and not each other's. Dung is Binh's close friend and not in the group.

### User Story 1 - Make a group and invite friends (Priority: P1)

**Why this priority**: Everything else in this phase happens in a group.

**Independent Test**: Use three accounts and invite two of them.

**Acceptance Scenarios**:

1. **Given** An has friends, **When** An makes a group and invites Binh, **Then** Binh sees the name, the owner and the number of people, and not who they are.
2. **Given** an invitation, **When** Binh reads it, **Then** it says that all members will see name, picture, username and what Binh shares, and that some may not be friends.
3. **Given** an invitation, **When** Chi declines, **Then** An still sees it as open and gets no notice.
4. **Given** a declined invitation, **When** An invites Chi again, **Then** Chi is not asked again for 30 days.
5. **Given** Dung is not An's friend, **When** An tries to invite Dung by ID, **Then** the server answers as if Dung did not exist.

### User Story 2 - Share a photo with the group (Priority: P1)

**Why this priority**: This makes the audience "One of my groups" real.

**Independent Test**: Publish as Binh and look with four accounts.

**Acceptance Scenarios**:

1. **Given** Binh is in the group, **When** Binh publishes a photo for it, **Then** An and Chi see it in the group and not in their feed.
2. **Given** that photo, **When** Dung opens Binh's page or asks for the picture directly, **Then** it does not exist for Dung.
3. **Given** that photo, **When** Binh edits the audience, **Then** only "Only me" and this group are offered.
4. **Given** Binh was removed while a photo was waiting to be sent, **When** the upload runs, **Then** it is refused, nothing is published, and Binh sees why.
5. **Given** Binh is offline, **When** Binh publishes for the group, **Then** the photo waits and is sent later, as every other post.

### User Story 3 - Leave, remove, block (Priority: P1)

**Why this priority**: A group must be easy to leave, and safe.

**Independent Test**: Block and leave in each combination.

**Acceptance Scenarios**:

1. **Given** Binh has photos and comments in the group, **When** Binh leaves, **Then** the photos are visible only to Binh, and the others no longer see the comments.
2. **Given** Chi and Binh are both members, **When** Chi blocks Binh, **Then** neither sees the other in the group, and An still sees both.
3. **Given** Binh is in An's group, **When** Binh blocks An, **Then** Binh is out of the group at once.
4. **Given** An and Binh are no longer friends, **When** nothing else happens, **Then** Binh stays, and the person who removed the friend was told so. The other gets no notice.
5. **Given** a removed member, **When** An invites them again and they join, **Then** their earlier photos stay "Only me" until they change them.

### User Story 4 - End or hand over a group (Priority: P1)

**Why this priority**: An account can be deleted at any time.

**Independent Test**: Delete the owner's account in both ways.

**Acceptance Scenarios**:

1. **Given** An owns a group, **When** An opens "Delete account", **Then** the group is named, and it can be handed over.
2. **Given** An deletes the account, **When** the group had photos of Binh, **Then** the group is gone for everyone, and the photos are visible only to Binh.
3. **Given** An makes Binh the owner, **When** Chi has blocked Binh, **Then** Chi is no longer in the group.
4. **Given** An is the owner, **When** An tries to leave, **Then** the app asks to hand over or delete the group first.

### User Story 5 - Report and remove (Priority: P1)

**Why this priority**: People write new texts, so there must be a way to report them.

**Independent Test**: Report a group name and run the command of the operator.

**Acceptance Scenarios**:

1. **Given** an offensive name, **When** Chi, who is only invited, reports it, **Then** the report is saved, and An is not told who did it.
2. **Given** that report, **When** the operator removes the name, **Then** the group is called "Group without a name" until An gives a new one.

### User Story 6 - See what is new (Priority: P2)

**Why this priority**: Without push, people need one place to look.

**Independent Test**: Do each action of the design's table with two accounts.

**Acceptance Scenarios**:

1. **Given** Binh commented on An's photo, **When** An opens the app, **Then** the bell shows 1, and the list names Binh and opens the photo.
2. **Given** An has seen the list, **When** the app is opened again, **Then** the bell shows nothing.
3. **Given** a notice about Binh, **When** An and Binh block each other, **Then** it is gone.
4. **Given** no connection, **When** An opens the list, **Then** it says so and offers "Try again".

### Edge Cases

- Two people join when one place is left: one of them gets `members`/`limit`. A place is already kept for each invitation.
- An invites Binh at the moment when Binh blocks An: either order ends without membership.
- Binh publishes at the moment of being removed: the post is refused, or it was made before and is now "Only me".
- The group is deleted while it is open on another phone: its screens close with a sentence, and the saved copy is deleted.
- The person asked for the deletion of the account and a backup is restored: `reapply-deletions` deletes the owned groups again.
- A post for a group that no longer exists: only "Only me" is offered.
- The Phase 1 app reads its own group post: see "Installed apps" in the design.
- The phone was offline for 8 days: the saved copies of groups are deleted.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A group MUST have one owner, and only the owner MUST invite, remove, rename, hand over and delete.
- **FR-002**: Only current friends of the owner MUST be invited, and nobody MUST be in a group without accepting.
- **FR-003**: A group MUST NOT be findable. For everyone outside, each route MUST answer as if it did not exist.
- **FR-004**: Declining MUST stay private. The owner MUST NOT be able to tell it from an open invitation.
- **FR-005**: A post MUST be made for at most one group and MUST later change only between that group and "Only me".
- **FR-006**: Group posts, media, comments and reactions MUST be visible only to joined members who are not in a block with the author, decided by the server on every access.
- **FR-007**: Leaving, being removed, a block with the owner, or the end of the group MUST make the person's posts for it "Only me" and hide their comments and reactions there.
- **FR-008**: A block between two members MUST hide each from the other in every list, count and content of the group.
- **FR-009**: The deletion of an account MUST delete the groups it owns, after the app has named them and offered to hand them over.
- **FR-010**: The limits of the design MUST be enforced by the server, also for requests at the same time.
- **FR-011**: Group names MUST be reportable by members and invited people, and removable by the operator.
- **FR-012**: The app MUST have a list of notifications that shows only what the person may still see. It MUST NOT use push or run in the background.
- **FR-013**: No answer of the API MUST contain the word `SELECTED_GROUP`, so that the installed app keeps working.
- **FR-014**: The last seen state of a group MUST be readable offline for up to 7 days, with its time. Changes MUST need a connection and MUST NOT be queued, except the upload of a post.
- **FR-015**: Names, titles and counts MUST NOT appear in a log.

### Non-Functional Requirements

- **NFR-001**: `GET /groups/{id}` with 30 people, 5 challenges and 20 events needs a fixed number of queries, independent of the number of people.
- **NFR-002**: The first page of notifications with 1,000 rows takes less than 200 ms in the test database.
- **NFR-003**: Every dialog that ends something names what is lost, and its first button is the safe one.
- **NFR-004**: All of it works at 320 dp, with 200% text, by keyboard and with TalkBack, in English and Vietnamese, light and dark.

## Success Criteria *(mandatory)*

- **SC-001**: 100% of the new routes have an entry in the access matrix with all viewers of the design, and all pass.
- **SC-002**: In 100 trials with two requests at once (post and remove, invite and block, join and limit), no forbidden state remains.
- **SC-003**: The answers of all existing routes are read without an error by the types from before Phase 6.
- **SC-004**: Each kind of notification disappears when its reason ends, shown by one test for each.

## Assumptions

- Phases 1 to 5 are built, and the API is deployed before the app.
- Members of a group may learn each other's names. The invitation says so (J2).

## Out of Scope

- Push, group chat, group pictures, several admins, invitation links, public or searchable groups, posts for several groups, and settings for kinds of notifications.
