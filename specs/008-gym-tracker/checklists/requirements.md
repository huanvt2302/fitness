# Specification Quality Checklist: Gym Tracker

**Purpose**: Check the quality of the requirements before the feature is accepted
**Created**: 2026-12-25
**Feature**: [spec.md](../spec.md)

For a reviewer. A tick means that the requirement is well written, not that the code is finished. Nothing here has been reviewed yet.

## Content

- [ ] CHK001 Can someone who is not a developer follow each user story?
- [ ] CHK002 Does the specification agree with the [shared design](../../phase-2-design.md) and the [constitution](../../../.specify/memory/constitution.md)?
- [ ] CHK003 Does every user story have a reason for its priority and a test that works alone?
- [ ] CHK004 Is it clear what is out of scope?

## Completeness

- [ ] CHK005 Does every requirement have a scenario, an edge case or a task that proves it?
- [ ] CHK006 Are all limits, times and lengths given as numbers, here or in the design?
- [ ] CHK007 Can every success criterion be measured without knowing the code?
- [ ] CHK008 Is the behavior defined after a forced stop, a restart of the phone, and a full storage?

## Privacy and safety

- [ ] CHK009 Is it clear that no value leaves the phone or appears in a log or on a locked screen?
- [ ] CHK010 Is a missing value always different from zero?
- [ ] CHK011 Are the words free of judgment about rest, missed days and bodies?

## Accessibility and languages

- [ ] CHK012 Are small screens, large text, touch targets and TalkBack given as testable requirements?
- [ ] CHK013 Is the Vietnamese simple and natural? This needs a person who speaks it.

## This feature

- [ ] CHK014 Is it clear when the rest signal can be late, and is this said honestly?
- [ ] CHK015 Are the exercise names plain, and free of texts and pictures from others?
