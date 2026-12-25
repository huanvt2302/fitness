# Specification Quality Checklist: Authentication and Onboarding

**Purpose**: Help a reviewer judge whether the specification is complete, clear and safe to build from
**Created**: 2026-12-25
**Feature**: [spec.md](../spec.md)

No item has been reviewed. Only the reviewer ticks a box, when the requirement text meets the point. A tick does not mean that the feature works.

## Content Quality

- [ ] CHK001 Each requirement describes what a person or the system must do, not how it is coded
- [ ] CHK002 The text can be understood without knowledge of the code
- [ ] CHK003 The specification agrees with the [shared design](../../phase-1-design.md), and every difference is an open point
- [ ] CHK004 Nothing in the text claims a test, review or service that does not exist

## Completeness

- [ ] CHK005 Sign-up, code, sign-in, reset, sign-out, staying signed in, profile, separate records and moved records are all covered
- [ ] CHK006 Every functional requirement has at least one acceptance scenario, success criterion or task that proves it
- [ ] CHK007 Each story can be tested without a later story, or names what it needs
- [ ] CHK008 Out of scope names what a reader could wrongly expect, such as changing the email address or username
- [ ] CHK009 Assumptions name what the owner still has to provide: the hosted sign-in service, email sender and reviewed terms

## Clarity

- [ ] CHK010 Each success criterion can be measured and has a clear pass or fail
- [ ] CHK011 "Unfinished run", "session" and "records from before sign-in" have one meaning throughout
- [ ] CHK012 It is clear which events end a session and which do not
- [ ] CHK013 It is clear what sign-out deletes and what it keeps

## Unhappy Paths

- [ ] CHK014 Loss of connection is described for every form, for app start and for sign-out
- [ ] CHK015 The app being killed is described for the code screen, the new profile, renewal, sign-out and the move of records
- [ ] CHK016 Repeated taps and repeated requests are described, including a lost answer
- [ ] CHK017 Wrong, expired and older codes are described
- [ ] CHK018 A refused session, a lost Android key and an account being deleted are described

## Privacy and Security

- [ ] CHK019 No answer or message reveals whether an address has an account
- [ ] CHK020 The birth date is never sent, stored or logged, and the limits of the age check are stated
- [ ] CHK021 One account can never read another account's records, also through an Android service
- [ ] CHK022 The owner accepts that records from before sign-in go to whoever signs in first on that phone
- [ ] CHK023 Places where passwords, codes, tokens and addresses must not appear are listed

## Accessibility and Languages

- [ ] CHK024 Small screens, large text, the open keyboard and rotation are covered with measurable limits
- [ ] CHK025 TalkBack requirements cover names, focus, progress and errors
- [ ] CHK026 All text, including the terms and errors, is required in English and Vietnamese

## Decisions Needed

- [ ] CHK027 O1, the contradiction about `GET /me`, is decided
- [ ] CHK028 O4 and O5, about resetting a password, are decided
- [ ] CHK029 O9, about addresses left behind by minors and unfinished sign-ups, is decided
- [ ] CHK030 The remaining open points are accepted or changed

## Notes

- Write findings beside the item, with the requirement or scenario number.
- An item stays open if the text needs a correction, even when the intended meaning is clear.
