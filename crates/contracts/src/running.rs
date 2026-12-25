//! Runs that are being recorded or were recorded. No type here has a field for a position on the earth.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunSplit {
    /// 1 for the first kilometre.
    pub position: u32,
    /// 1000, or less for the last one.
    pub distance_m: f64,
    pub active_ms: i64,
    pub pace_s_per_km: Option<u32>,
    /// GPS or recording was missing for a while.
    pub has_gap: bool,
}

/// Blocks a start until the person changes something in Android's settings, or for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RunProblem {
    NoGps,
    LocationOff,
}

/// Recording can start, but may stop or stay unseen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RunWarning {
    ScreenOffStopsGps,
    BackgroundRestricted,
    NotificationsOff,
}

/// `OPPO` includes realme and OnePlus, `XIAOMI` includes Redmi and POCO, `HUAWEI` includes Honor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PhoneMaker {
    Samsung,
    Xiaomi,
    Oppo,
    Vivo,
    Huawei,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunCheck {
    pub problem: Option<RunProblem>,
    /// Starting will show Android's question about the precise location.
    pub asks_permission: bool,
    pub warnings: Vec<RunWarning>,
    pub maker: PhoneMaker,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    pub session_id: Uuid,
    pub title: Option<String>,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub utc_offset_minutes: i32,
    pub active_ms: i64,
    pub distance_m: Option<f64>,
    pub pace_s_per_km: Option<u32>,
    /// False when another record of the same activity is counted instead.
    pub counted: bool,
}

/// What `ActivityDetail` of Phase 2 does not have.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunDetail {
    pub gap_ms: i64,
    pub no_signal_ms: i64,
    pub splits: Vec<RunSplit>,
    pub route_deleted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunRouteRequest {
    pub session_id: Uuid,
    pub whole: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RouteState {
    Available,
    EndsOnly,
    TooShort,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunRoute {
    pub state: RouteState,
    pub shape: Option<RouteShape>,
}

/// Units of a square of 1000 by 1000, `[x, y]` with y downwards. Holds no coordinates of the earth.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RouteShape {
    /// One line for each part without a gap. Never connect two lines.
    pub lines: Vec<Vec<[f32; 2]>>,
    /// Only for the whole route.
    pub start: Option<[f32; 2]>,
    pub end: Option<[f32; 2]>,
}
