# Requirements Quality Checklist: Running GPS Tracker

**Purpose**: Let a reviewer check the specification itself, not the code
**Created**: 2026-12-25
**Feature**: [spec.md](../spec.md)

Only the reviewer ticks these. A tick means the requirement is written well enough. It does not mean that it is built. The author has ticked nothing.

## Content

- [ ] CHK001 Each user story can be tested alone
- [ ] CHK002 Nothing contradicts the [shared design](../../phase-4-design.md) and its rules
- [ ] CHK003 What belongs to Phases 2 and 3 is named and not specified a second time

## Completeness

- [ ] CHK004 Each reason that prevents a start has a text and a way out [FR-001]
- [ ] CHK005 Pause, signal gap, lost time and interruption are told apart, each with its effect on time, distance and pace [FR-004 to FR-006]
- [ ] CHK006 It is stated what remains after deleting a route, a run or a discarded run [FR-019]
- [ ] CHK007 Process end, restart, update, forced stop and empty battery are covered [FR-013]
- [ ] CHK008 The effect of a run on totals, goals and imported records is clear [FR-016]

## Clarity and measurement

- [ ] CHK009 Every limit has a number and one place where it is defined
- [ ] CHK010 Every requirement has at least one scenario, edge case or success criterion
- [ ] CHK011 What only a real phone can show is separated from what tests can show [SC-006]

## Privacy

- [ ] CHK012 It is clear that no position reaches the interface, the server, a log or a notification [FR-017]
- [ ] CHK013 The limit of hiding start and end is stated honestly [FR-018]
- [ ] CHK014 Small screens, large text, TalkBack and both languages are required [FR-021]

## Owner's decisions

- [ ] CHK015 The owner agrees with no auto-pause (T2) and running only (T1)
- [ ] CHK016 The owner agrees with a route shape without a map (T3, D6)
- [ ] CHK017 The owner agrees that both ends are hidden at first, with 200 m (T4)
- [ ] CHK018 The owner agrees that time without GPS counts as running time but not for pace (T6)
- [ ] CHK019 The owner accepts the [known limits](../spec.md#known-limits)
