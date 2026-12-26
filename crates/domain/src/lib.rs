//! FitnessCircle business rules. No Tauri, SQL, HTTP or Android dependency is allowed here.

pub mod activity;
pub mod challenge;
pub mod coach;
pub mod companion;
pub mod fitness;
pub mod guided;
pub mod gym;
pub mod health;
pub mod journey;
pub mod personal;
pub mod progress;
pub mod schedule;
pub mod social;
pub mod stopwatch;
pub mod training;

pub use activity::{Activity, ActivityType, DataSource, NewActivity, ValidationError};
