---
description: "Tasks for the UI redesign"
---

# Tasks: UI Redesign

**Input**: [spec.md](./spec.md), [plan.md](./plan.md). A task is ticked only after its tests have run and passed.

## Foundation

- [ ] T001 Tokens and utilities in `app.css`, contrast test for the new pairs. Covers: FR-001, FR-002, FR-003, FR-005
- [ ] T002 Buttons, fields, choices, switch, segmented control, lists, notes. Covers: FR-004, FR-006
- [ ] T003 `Bento`, `Tile`, `Metric`, `Ring`, chart with tests. Covers: FR-004

## Frame

- [ ] T004 Header, floating navigation, run bar, safe areas. Covers: US2
- [ ] T005 Sheet and transitions, also with "remove animations". Covers: US2, FR-007

## Screens

- [ ] T006 Activity tab, recording, run, progress, goals, plan, coach. Covers: US1
- [ ] T007 Welcome, feed, posts, friends, profile, groups, journey. Covers: US2
- [ ] T008 Settings, data, health, remaining routes; Android colors. Covers: US2, FR-004

## Proof

- [ ] T009 All interface checks; no change in Rust, API or bindings. Covers: FR-008, FR-009, SC-001, SC-002
- [ ] T010 Emulator: both themes, both languages, 320 dp with 200% text, TalkBack names, reduced motion. Write `validation.md`. Covers: US3, SC-003
