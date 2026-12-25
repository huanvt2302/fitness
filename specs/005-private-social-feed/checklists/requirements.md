# Requirements Quality Checklist: Private Social Feed

**Purpose**: Check the quality of the requirements for F05. It does not check the code
**Created**: 2026-12-25
**Feature**: [spec.md](../spec.md)

A reviewer ticks an item only after confirming it. Building began under the owner's instruction of 2026-12-25, so open items do not mean that work has not started.

## Completeness

- [ ] CHK001 Every user story has a priority, a reason, an independent test and numbered scenarios
- [ ] CHK002 Every functional requirement can be traced to a scenario, an edge case or a test task
- [ ] CHK003 Every F05 route in the shared design is covered by a requirement
- [ ] CHK004 Loading, empty, failed, end of list and offline states are defined for the feed
- [ ] CHK005 What the operator sees and can do is defined for a person, a post and a comment

## Clarity and measurement

- [ ] CHK006 Each requirement states one behavior that can be tested, without vague words
- [ ] CHK007 Success criteria can be measured without knowing how the feature is built
- [ ] CHK008 "Visible", "removed", "hidden" and "saved page" each have one meaning throughout

## Consistency

- [ ] CHK009 Nothing contradicts decisions P1 to P15, rules R1 to R31, the routes or the limits of the shared design
- [ ] CHK010 Text limits, reaction kinds and report reasons match `crates/contracts` and `crates/domain`
- [ ] CHK011 The boundary with 002, 003, 004 and 006 leaves no action without an owner, including a person's own list of posts

## Privacy and safety

- [ ] CHK012 Refused and missing posts are required to look the same in every action
- [ ] CHK013 The requirements do not let another person learn the audience, a block, a hide or a report
- [ ] CHK014 Counts are required to leave out the same people as the lists
- [ ] CHK015 The limits of a saved page and of removing access are stated honestly
- [ ] CHK016 Text from people is kept out of logs, and the operator's output is limited to what is needed

## Unhappy paths

- [ ] CHK017 No connection, a lost answer, an ended session and too many requests each have a stated result
- [ ] CHK018 Closing the app during a send or a save has a stated result
- [ ] CHK019 Repeated taps are covered for every action that changes something
- [ ] CHK020 Content that disappears while it is open is covered

## Accessibility and language

- [ ] CHK021 Small screens, 200% text and the open keyboard have a testable requirement
- [ ] CHK022 TalkBack names, states, results and focus are described for the feed, comments, reactions and report form
- [ ] CHK023 English and Vietnamese are required for every message, time and count

## Decisions for the owner

- [ ] CHK024 The owner accepts what `remove` does to a person's profile, and that an author is not told about a removal
- [ ] CHK025 Someone is responsible for running the report commands, and how often is agreed
