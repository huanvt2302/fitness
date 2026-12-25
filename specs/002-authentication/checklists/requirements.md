# Specification Quality Checklist: Authentication and Onboarding

**Purpose**: Help a reviewer judge whether the specification is complete, clear and safe to build from
**Created**: 2026-12-25
**Feature**: [spec.md](../spec.md)

No item has been reviewed. Only the reviewer ticks a box, when the requirement text meets the point. A tick does not mean that the feature works.

## Content Quality

- [ ] CHK001 Each requirement describes what a person or the system must do, not how it is coded
- [ ] CHK002 The text can be understood without knowledge of the code
- [ ] CHK003 The specification agrees with the [shared design](../../phase-1-design.md) and its rules R1 to R31
- [ ] CHK004 Nothing in the text claims a test, review or service that does not exist

## Completeness

- [ ] CHK005 Signing in with Google, staying signed in, profile, separate records, moved records and sign-out are all covered
- [ ] CHK006 Every functional requirement has at least one acceptance scenario, success criterion or task that proves it
- [ ] CHK007 Each story can be tested without a later story, or names what it needs
- [ ] CHK008 Out of scope names what a reader could wrongly expect, such as email and password or changing the username
- [ ] CHK009 Assumptions name what the owner still has to provide: the Google client ID and reviewed terms

## Clarity

- [ ] CHK010 Each success criterion can be measured and has a clear pass or fail
- [ ] CHK011 "Unfinished run", "session" and "records from before sign-in" have one meaning throughout
- [ ] CHK012 It is clear which events end a session and which do not
- [ ] CHK013 It is clear what is deleted and kept at sign-out, and what when a session ends by itself

## Unhappy Paths

- [ ] CHK014 Loss of connection is described for sign-in, the new profile, app start and sign-out
- [ ] CHK015 The app being killed is described for Google's sheet, the new profile, renewal, sign-out and the move of records
- [ ] CHK016 Repeated taps and repeated requests are described, including a lost answer
- [ ] CHK017 A closed sheet, a phone without Google and a refused identity token are described
- [ ] CHK018 A refused session, a lost Android key and an account being deleted are described

## Privacy and Security

- [ ] CHK019 The birth date is never sent, stored or logged, and the limits of the age check are stated
- [ ] CHK020 One account can never read another account's records, also through an Android service
- [ ] CHK021 Places where tokens, nonces, names and addresses must not appear are listed
- [ ] CHK022 The local stand-in for Google cannot reach a release build

## Accessibility and Languages

- [ ] CHK023 Small screens, large text, the open keyboard and rotation are covered with measurable limits
- [ ] CHK024 TalkBack requirements cover names, focus, progress and errors
- [ ] CHK025 All text, including the terms and errors, is required in English and Vietnamese

## Owner's decisions

- [ ] CHK026 The owner accepts that records from before sign-in go to whoever signs in first on that phone
- [ ] CHK027 The owner accepts the [known limits](../spec.md#known-limits)

## Notes

- Write findings beside the item, with the requirement or scenario number.
- An item stays open if the text needs a correction, even when the intended meaning is clear.
