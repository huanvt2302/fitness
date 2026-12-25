# Specification Quality Checklist: Profile and Friend System

**Purpose**: Check the quality of the requirements before the feature is accepted
**Created**: 2026-12-25
**Feature**: [spec.md](../spec.md)

For a reviewer. Tick an item only after checking it. A tick means that the requirement is well written, not that the code is finished. Nothing here has been reviewed yet.

## Content

- [ ] CHK001 Can someone who is not a developer follow each user story?
- [ ] CHK002 Does the specification agree with the [shared design](../../phase-1-design.md) and the [constitution](../../../.specify/memory/constitution.md)?
- [ ] CHK003 Does every user story have a reason for its priority and a test that works alone?
- [ ] CHK004 Are assumptions and exclusions stated, including the parts that belong to 002, 004, 005 and 006?

## Completeness

- [ ] CHK005 Does the specification follow rules R17 to R21 of the shared design, with nothing left open?
- [ ] CHK006 Does every functional requirement have an acceptance scenario, an edge case or a task that proves it?
- [ ] CHK007 Can every success criterion be measured without knowing the code?
- [ ] CHK008 Are all text lengths, counts and times given as numbers, here or in the design?

## Privacy and safety

- [ ] CHK009 Does "Who sees what" cover all nine viewer types in the [security model](../../../docs/SECURITY_MODEL.md#test-matrix)?
- [ ] CHK010 Is every way for a sender to learn of a decline covered: status, lists, order, repeats, cancelling and clearing after 30 days?
- [ ] CHK011 Is it clear that nobody learns about a close-friends list?
- [ ] CHK012 Are the effects of a block defined in both directions, after unblocking, and when two people blocked each other?
- [ ] CHK013 Do unusable codes and unavailable people always give one answer that does not reveal the reason?
- [ ] CHK014 Is it stated who can see a profile picture, and when the person is told?

## Unhappy paths

- [ ] CHK015 Is the behavior defined for each action while offline, and for an answer that is lost?
- [ ] CHK016 Is the result defined when the app is killed during an action, while editing, and after a code is shown?
- [ ] CHK017 Is the result defined for quick repeated taps and for two people acting at once?
- [ ] CHK018 Are loading, empty, offline and error states required for every list?

## Accessibility and languages

- [ ] CHK019 Are small screens, large text, touch targets and TalkBack given as testable requirements?
- [ ] CHK020 Are English and Vietnamese required for every text, including errors and confirmations?
- [ ] CHK021 Is Vietnamese typing considered in usernames, names and search?

## Notes

- Write findings under the item they concern.
- The owner's instruction to implement Phase 1 is the approval to build. It is not a review of this list.
