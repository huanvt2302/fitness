# Implementation Plan: Companion and Exercise Pictures

| Question | Decision | Why |
|---|---|---|
| Level | 1 + weeks with workouts on two or more days | Counted from the records, so it needs no table and follows corrections. Two days suit everyone's plan, as every plan has at least two |
| Stages | Level 1, 4 and 8 of each animal, the next animal after 12 good weeks | Something new every three to five weeks |
| Range of the BMI | The one closest to normal is kept in the table `companion` | A weight goes up and down; an animal should not |
| Export | Not part of it. After restoring, the range follows from the height and weight | Nothing is lost but an earlier animal |
| News | The last animal and stage that were looked at, in the same table | Says each change once |
| Pictures | Made with the Codex CLI on the owner's ChatGPT account, as the owner asked. WebP inside the app | Offline, and nobody learns what is looked at |
| Motion | Two positions that fade into each other | Codex makes no films. About 1 MB in place of many |

Commands: `companion_get`, `companion_seen`. No new dependency, no new permission, no change of the server.
Constitution: I (rules in Rust), III (stays on the phone), IX (one module each) pass.
