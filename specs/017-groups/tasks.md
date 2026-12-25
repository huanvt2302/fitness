---
description: "Tasks for private Groups and Notifications"
---

# Tasks: Private Groups and Notifications

**Input**: [spec.md](./spec.md), [plan.md](./plan.md) and the [shared design](../phase-6-design.md)

Tests come before the code they cover and must fail first. `[P]` marks tasks that can run at the same time as the others of their group. A task is ticked only after its tests have run and passed.

## Before the workers start

- [ ] T001 Add both migrations, all types, commands, error pairs and text functions of the phase in one commit, as written in the design
  - Depends on: Phases 2 to 5 merged. Covers: FR-010, FR-013.
  - Accepted when: `export-types --check` passes, the workspace compiles with commands that answer `CAPABILITY_UNAVAILABLE`, and databases of both kinds from before this phase open with their data.

## Server worker

- [ ] T002 Write tests, then implement groups, invitations and `remove_member`, `delete_group` in `services/api/src/groups.rs`
  - Depends on: T001. Covers: FR-001 to FR-004, FR-007, FR-010.
  - Accepted when: `tests/groups.rs` covers every rule G1 to G11, each limit at its value and above it, and 100 trials with two requests at once.
- [ ] T003 Write tests, then add the group audience to `posts.rs` and `interactions.rs`
  - Depends on: T002. Covers: FR-005 to FR-008, FR-013.
  - Accepted when: the matrix has the new viewers, and a copy of the old types reads every answer with posts.
- [ ] T004 Write tests, then join groups with blocks, the end of a friendship, deletion, the deletion log, clearing up, reports and export
  - Depends on: T002. Covers: FR-007 to FR-009, FR-011.
  - Accepted when: tests cover the owner and a member for each, and `reapply-deletions` after a restore.
- [ ] T005 Write tests, then implement `notifications.rs` and call `notify` at each place of the table
  - Depends on: T002. Covers: FR-012, FR-015.
  - Accepted when: there is a test for each kind: it appears, it disappears with its reason, and a declined invitation writes nothing.

## Core worker

- [ ] T006 [P] Write tests, then implement the group and notification commands with saved copies
  - Depends on: T001. Covers: FR-010, FR-012, FR-014.
  - Accepted when: tests with a pretend server cover offline, 404, 7 days, sign-out and a repeated request with the same ID.
- [ ] T007 [P] Write tests, then add groups to drafts, uploads and the audience of own posts
  - Depends on: T001. Covers: FR-005, FR-013, FR-014.
  - Accepted when: tests cover a group post after a restart, `notMember`, and C18 between "Only me" and the group.

## Android worker

- [ ] T008 [P] Implement the commands in `group_commands.rs`
  - Depends on: T001. Covers: FR-012, FR-015.
  - Accepted when: each command answers, and a recorded log holds no name.

## Screen worker

- [ ] T009 [P] Write tests, then build the group screens, notifications and bell
  - Depends on: T001. Covers: FR-001 to FR-004, FR-012, FR-014.
  - Accepted when: Vitest covers each state of the design, owner and member, and offline.
- [ ] T010 [P] Write tests, then change Compose, EditPost, PostCard, Person, DeleteData and ReportForm
  - Depends on: T001. Covers: FR-005, FR-007, FR-009, FR-011.
  - Accepted when: Vitest covers a group without a choice, a group that is gone, and the names of owned groups before deletion.

## Check the whole feature

- [ ] T011 Run every scenario on an emulator with local services, with the accounts of the specification and the Phase 1 app beside them, in airplane mode where it applies, with a forced stop, 320 dp, 200% text, TalkBack, both languages and both themes. Write the results to `specs/017-groups/validation.md`
  - Depends on: T002 to T010. Covers: all requirements.
  - Accepted when: each scenario has a result, and what was not run is listed as not run.
- [ ] T012 Update `FEATURE_CATALOG.md`, `ROADMAP.md`, `DATABASE_SCHEMA.md` (no `post_audiences`), `API_DESIGN.md`, `IPC_CONTRACTS.md`, `PRIVACY_MODEL.md`, `SECURITY_MODEL.md` and `PRODUCTION_SERVER.md` in `docs/` for this feature, and `TEST_STRATEGY.md`
  - Depends on: T011. Covers: all requirements.
  - Accepted when: tables, routes, commands and limits match the code.
- [ ] T013 Run `./scripts/check-all.sh`, the Android build and lint, and `cargo clippy --locked -p fitness-app --target aarch64-linux-android -- -D warnings`
  - Depends on: T012. Covers: all requirements.
  - Accepted when: all pass, and each success criterion has a result or is listed as open.
