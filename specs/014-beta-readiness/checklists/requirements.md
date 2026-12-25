# Requirements Quality Checklist: Beta Readiness

**Purpose**: Check the quality of the requirements for Phase 5. It does not check the code
**Created**: 2026-12-25
**Feature**: [spec.md](../spec.md)

A reviewer ticks an item only after confirming it. Building began under the owner's instruction of 2026-12-25.

- [ ] CHK001 Every requirement can be traced to a scenario, an edge case or a task
- [ ] CHK002 Every table of the phone's database is named as exported or left out, and as deleted or kept
- [ ] CHK003 Every way in which a file can be wrong has a stated result
- [ ] CHK004 A stop at every step of saving, restoring and deleting has a stated result
- [ ] CHK005 The result without a connection is stated for each function
- [ ] CHK006 Nothing in the design sends fitness data anywhere
- [ ] CHK007 The new route and the pages say what an unrelated and a blocked person learn
- [ ] CHK008 Every limit has a number, and every number that was not measured is called a proposal
- [ ] CHK009 Every state has a text in English and Vietnamese
- [ ] CHK010 The Play answers, the policy and the deletion page name the same data and the same periods
- [ ] CHK011 Nothing contradicts the constitution or an earlier decision without saying so

## Decisions for the owner

- [ ] CHK012 The owner accepts D8: no automatic backup, only a file that people save themselves
- [ ] CHK013 The owner accepts D9: the database stays unencrypted by the app
- [ ] CHK014 The owner accepts B3: no cloud places in the save dialog
- [ ] CHK015 The owner accepts B4: the file has no password
- [ ] CHK016 The owner accepts that people ask by email for deletion without the app, and names who answers
- [ ] CHK017 The owner decides whether Android 9 to 13 stay in the first beta
