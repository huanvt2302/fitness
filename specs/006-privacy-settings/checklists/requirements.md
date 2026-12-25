# Requirements Quality Checklist: Privacy and Settings, part one

**Purpose**: Let a reviewer check the specification itself, not the code
**Created**: 2026-12-25
**Feature**: [spec.md](../spec.md)

Only the reviewer ticks these. A tick means the requirement is written well enough. It does not mean that it is built. The author has ticked nothing.

## Content

- [ ] CHK001 Each user story gives a reason for its priority and can be tested alone
- [ ] CHK002 The text can be understood without knowing the code
- [ ] CHK003 Nothing contradicts the [shared design](../../phase-1-design.md), and every gap in it is listed under "Open points"
- [ ] CHK004 What belongs to 002, 003 and 005 is named and not specified a second time

## Completeness

- [ ] CHK005 The effect of turning off search is clear for friends, requests and invite codes [FR-001]
- [ ] CHK006 It is clear that the default audience never changes existing posts [FR-002]
- [ ] CHK007 The text about revoking matches the [security model](../../../docs/SECURITY_MODEL.md) [FR-008]
- [ ] CHK008 It is stated what "delete content" leaves in place [FR-010]
- [ ] CHK009 It is stated what account deletion removes on the server, on this phone and on other phones [FR-014, FR-017, FR-019]
- [ ] CHK010 What remains after erasure is named: backups and reports without identity [FR-014]
- [ ] CHK011 The order of erasure and the behavior after each failure are defined [FR-017, FR-018]

## Clarity and measurement

- [ ] CHK012 "At once", "recent" and "within 30 days" each have one meaning that a test can check [FR-011, FR-013, FR-015]
- [ ] CHK013 Every requirement has at least one acceptance scenario, edge case or success criterion
- [ ] CHK014 Every success criterion can be measured without knowing the implementation

## Unhappy paths

- [ ] CHK015 Offline behavior is defined for every action, and nothing is sent later without the person knowing [FR-003, FR-004]
- [ ] CHK016 Killing the app is covered before, during and after each deletion [FR-020, O2]
- [ ] CHK017 Repeated taps and simultaneous requests are covered [FR-016, FR-022]
- [ ] CHK018 Small screens, large text and TalkBack have measurable targets [FR-023, SC-007, SC-008]
- [ ] CHK019 Vietnamese and English are required for every text, including errors [FR-023]

## Privacy

- [ ] CHK020 No text or error reveals that someone else blocked the person [FR-006, O5]
- [ ] CHK021 Nothing personal is allowed in logs [FR-024]
- [ ] CHK022 The 30-day promise and the backup period match how the server is run [FR-011, FR-014, O4]

## Owner's decisions

- [ ] CHK023 Open points O1 to O9 are each accepted, changed or refused
- [ ] CHK024 The owner agrees that a deletion request cannot be withdrawn
- [ ] CHK025 The owner agrees that deleting the account also deletes the fitness records on this phone
