//! FitnessCircle business rules. No Tauri, SQL, HTTP or Android dependency is allowed here.

pub mod activity;
pub mod fitness;
pub mod health;
pub mod schedule;
pub mod social;

pub use activity::{Activity, ActivityType, DataSource, NewActivity, ValidationError};
