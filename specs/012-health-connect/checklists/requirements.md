# Requirements Quality Checklist: Health Connect and Watch Data

**Purpose**: Check the quality of the requirements for F10 and F11. It does not check the code
**Created**: 2026-12-25
**Feature**: [spec.md](../spec.md)

A reviewer ticks an item only after confirming it. Building began under the owner's instruction of 2026-12-25.

- [ ] CHK001 Every requirement can be traced to a scenario, an edge case or a test task
- [ ] CHK002 Every combination of allowed and refused types has a stated result
- [ ] CHK003 Interruption, expired token, late values and deletion on either side each have a stated result
- [ ] CHK004 The overlap rule has numbers, and a result for each order of arrival
- [ ] CHK005 Missing values are never described as zero
- [ ] CHK006 Disconnecting, withdrawing a permission and deleting data are described as three different things
- [ ] CHK007 The texts promise no background import and no support for a named watch
- [ ] CHK008 Nothing contradicts the constitution, the privacy model or decisions H1 to H16
- [ ] CHK009 Every state has a text in English and Vietnamese

## Decisions for the owner

- [ ] CHK010 The owner accepts that disconnecting leaves the Android permission on until it is turned off in Health Connect
- [ ] CHK011 The owner accepts that new data arrives only when the app is open
- [ ] CHK012 The owner accepts that steps are Health Connect's totals, which can leave out an app
