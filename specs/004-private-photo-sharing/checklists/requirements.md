# Requirements Quality Checklist: Private Photo Sharing

**Purpose**: Check whether the requirements are clear, complete and safe to build from
**Created**: 2026-12-25
**Feature**: [spec.md](../spec.md)

For a reviewer. Tick an item only after checking it yourself. A tick means that the requirement is well written, not that the code exists.

## Completeness

- [ ] CHK001 Does every user story have an independent test and both successful and failing scenarios?
- [ ] CHK002 Is each step from choosing a picture to erasing its file covered by a requirement? [FR-001 to FR-032]
- [ ] CHK003 Are cancelling the picker, an unreadable file, no camera app and full storage covered? [US1, US5, Edge Cases]
- [ ] CHK004 Are offline, lost answer, expired link, killed app and repeated taps covered for publishing? [US3]
- [ ] CHK005 Is it stated what happens offline for viewing, editing and deleting as well as for publishing? [US2, US4]

## Clarity

- [ ] CHK006 Are all limits given as numbers: 2048 px, 10 MB, 1,000 characters, 60 seconds, 24 hours, 100 MB?
- [ ] CHK007 Is it clear when the app retries alone and when the person must act? [FR-013, FR-015]
- [ ] CHK008 Is "next view" clear enough to test the end of access? [FR-025, FR-029]
- [ ] CHK009 Can someone without technical knowledge understand the user stories?

## Privacy and Security

- [ ] CHK010 Is the default audience private in every case, including an unknown default? [FR-007, FR-008]
- [ ] CHK011 Are refusals required to be identical to missing items, for both posts and pictures? [FR-022, FR-024]
- [ ] CHK012 Is it required that friends cannot learn the audience of a post? [FR-027]
- [ ] CHK013 Is removal of location data required on the phone and on the server, with proof? [FR-003, FR-018, SC-003]
- [ ] CHK014 Are the limits of removing access stated honestly to the person? [US4, Assumptions]
- [ ] CHK015 Is every local copy covered at sign-out and when a session ends by itself: drafts, waiting posts and saved pictures? [FR-017, FR-025, SC-007]
- [ ] CHK016 Are log contents and test data restricted? [NFR-001, NFR-005]

## Accessibility and Language

- [ ] CHK017 Are screen width, text size and touch target given as testable values? [NFR-003]
- [ ] CHK018 Do requirements cover TalkBack names, order and announced state changes? [US1, US2, NFR-003]
- [ ] CHK019 Are English and Vietnamese required for messages and errors as well as labels? [NFR-002]
- [ ] CHK020 Is leaving out a written picture description acceptable for Phase 1? [Out of Scope]

## Consistency and Measurement

- [ ] CHK021 Do the requirements agree with the [shared design](../../phase-1-design.md), the [security model](../../../docs/SECURITY_MODEL.md) and the [privacy model](../../../docs/PRIVACY_MODEL.md)?
- [ ] CHK022 Can every success criterion be checked with a yes or no result?
- [ ] CHK023 Is the boundary with F02, F03, F05 and F15 clear?
- [ ] CHK024 Does every requirement appear in at least one task in [tasks.md](../tasks.md)?

## Settled rules and limits

- [ ] CHK025 Do the requirements follow rules R22, R27, R28, R29 and R30 of the shared design?
- [ ] CHK026 Has the owner accepted the known limits: no sending while the app is not running, and no restored drafts?

## Notes

- The owner approved building on 2026-12-25 without reviewing each line. These boxes are left open for that reason.
