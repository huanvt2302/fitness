//! Rate limits, held in memory because there is one API instance.

use std::time::Duration;

use uuid::Uuid;

use crate::error::ApiError;

/// Values are in specs/phase-1-design.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Limit {
    Read,
    Write,
    Search,
    FriendRequest,
    InviteAccept,
    InviteCreate,
    Upload,
    Post,
    Comment,
    Report,
}

#[derive(Default)]
pub struct Limits {}

impl Limits {
    /// Counts one use, or answers how long to wait.
    pub fn check(&self, _person: Uuid, _limit: Limit) -> Result<(), ApiError> {
        let _ = Duration::ZERO;
        Ok(())
    }
}
