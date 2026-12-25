//! Export, restore, deletion and problem reports (Phase 5).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

names! {
    // Why the social part is or is not in the file.
    SocialPart { Included, LeftOut, Offline, Failed }
    // Page: the interface. App: Rust. Android: Kotlin. System: what Android says about the last end of the app.
    ProblemSource { Page, App, Android, System }
}

requests! {
    ExportPrepareRequest { with_social: bool }
    // "main.js:1:2345". No message, because a message can hold what a person typed.
    PageProblemRequest { place: String }
}

answers! {
    // Used for the phone, for a file, and for what a restore adds.
    #[derive(Copy, Default)]
    DataCounts {
        activities: u32,
        routes: u32,
        sets: u32,
        routines: u32,
        exercises: u32,
        plans: u32,
        goals: u32,
        habits: u32,
        step_days: u32,
    }
    DataOverview {
        counts: DataCounts,
        // Part of `counts.activities`.
        imported: u32,
        first_date: Option<String>,
        database_bytes: i64,
        last_export_at_ms: Option<i64>,
    }
    ExportReady {
        counts: DataCounts,
        social: SocialPart,
        posts: u32,
        bytes: i64,
        // An open run, timer or gym workout is not in the file.
        open_left_out: bool,
        // Records that a restore would refuse (X22). Normally 0.
        left_out: u32,
    }
    ImportPreview {
        created_at_ms: i64,
        app_version: String,
        same_account: bool,
        in_file: DataCounts,
        to_add: DataCounts,
    }
    Problem { at_ms: i64, app_version: String, source: ProblemSource, place: String }
}
