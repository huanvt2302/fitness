//! Rate limits, held in memory because there is one API instance.

use std::{
    collections::HashMap,
    hash::Hash,
    net::{IpAddr, Ipv6Addr, SocketAddr},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::{extract::ConnectInfo, http::request::Parts};
use uuid::Uuid;

use crate::error::ApiError;

const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// Requests without a valid token, for one address.
const ANONYMOUS: (u32, Duration) = (60, MINUTE);
/// A few megabytes at most for each table.
const MAX_ENTRIES: usize = 50_000;

/// Values are in specs/phase-1-design.md and specs/phase-6-design.md.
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
    GroupInvite,
    /// New groups, challenges and events together.
    GroupItem,
    /// Each request costs the owner money.
    Ai,
}

impl Limit {
    fn rule(self) -> (u32, Duration) {
        match self {
            Self::Read => (600, MINUTE),
            Self::Write => (120, MINUTE),
            Self::Search | Self::Comment => (30, MINUTE),
            Self::FriendRequest | Self::Ai => (20, HOUR),
            Self::InviteAccept => (10, HOUR),
            Self::InviteCreate | Self::Report => (20, DAY),
            Self::GroupInvite => (50, DAY),
            Self::GroupItem => (30, DAY),
            Self::Upload => (60, HOUR),
            Self::Post => (30, HOUR),
        }
    }
}

struct Window {
    ends: Instant,
    uses: u32,
}

type Windows<K> = Mutex<HashMap<K, Window>>;

#[derive(Default)]
pub struct Limits {
    // Apart, so that a flood of addresses cannot push out the counts of people.
    people: Windows<(Uuid, Limit)>,
    addresses: Windows<IpAddr>,
    trust_cf_connecting_ip: bool,
}

impl Limits {
    #[must_use]
    pub fn new(trust_cf_connecting_ip: bool) -> Self {
        Self { trust_cf_connecting_ip, ..Self::default() }
    }

    /// Counts one use, or answers how long to wait.
    pub fn check(&self, person: Uuid, limit: Limit) -> Result<(), ApiError> {
        count(&self.people, (person, limit), limit.rule(), Instant::now())
    }

    /// Counts one request without a valid token. A request without a known address is not counted; the
    /// server always knows it, and only tests that call the router directly do not.
    pub fn check_anonymous(&self, parts: &Parts) -> Result<(), ApiError> {
        let Some(address) = self.address(parts) else { return Ok(()) };
        count(&self.addresses, address, ANONYMOUS, Instant::now())
    }

    fn address(&self, parts: &Parts) -> Option<IpAddr> {
        let named = || parts.headers.get("cf-connecting-ip")?.to_str().ok()?.trim().parse().ok();
        let peer = || Some(parts.extensions.get::<ConnectInfo<SocketAddr>>()?.0.ip());
        let address = if self.trust_cf_connecting_ip { named().or_else(peer) } else { peer() };
        address.map(network)
    }
}

/// One subscriber usually has a whole IPv6 /64, so it counts as one address.
fn network(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from_bits(v6.to_bits() & !u128::from(u64::MAX))),
        v4 @ IpAddr::V4(_) => v4,
    }
}

/// The window starts with the first use and ends after `period`.
fn count<K: Eq + Hash>(
    windows: &Windows<K>,
    key: K,
    (uses, period): (u32, Duration),
    now: Instant,
) -> Result<(), ApiError> {
    let mut windows = windows.lock().unwrap_or_else(PoisonError::into_inner);
    if windows.len() >= MAX_ENTRIES && !windows.contains_key(&key) {
        make_room(&mut windows, now);
    }
    let window = windows.entry(key).or_insert(Window { ends: now + period, uses: 0 });
    if window.ends <= now {
        *window = Window { ends: now + period, uses: 0 };
    }
    if window.uses >= uses {
        let wait = window.ends - now;
        return Err(ApiError::RateLimited { retry_after_seconds: wait.as_secs().saturating_add(1) });
    }
    window.uses += 1;
    Ok(())
}

/// When nothing has ended, every count starts again. That is kinder than refusing new people, and it needs
/// tens of thousands of callers in the same moment.
fn make_room<K: Eq + Hash>(windows: &mut HashMap<K, Window>, now: Instant) {
    windows.retain(|_, window| window.ends > now);
    if windows.len() >= MAX_ENTRIES {
        tracing::warn!("the table of rate limits was full and starts again");
        windows.clear();
    }
}

#[cfg(test)]
mod tests {
    use axum::http::Request;

    use super::*;

    const ALL: [Limit; 11] = [
        Limit::Read,
        Limit::Write,
        Limit::Search,
        Limit::FriendRequest,
        Limit::InviteAccept,
        Limit::InviteCreate,
        Limit::Upload,
        Limit::Post,
        Limit::Comment,
        Limit::Report,
        Limit::Ai,
    ];

    fn wait(result: Result<(), ApiError>) -> Option<u64> {
        match result {
            Err(ApiError::RateLimited { retry_after_seconds }) => Some(retry_after_seconds),
            _ => None,
        }
    }

    #[test]
    fn each_limit_allows_its_last_use_and_refuses_the_next() {
        let (limits, now) = (Limits::default(), Instant::now());
        let (one, two) = (Uuid::from_u128(1), Uuid::from_u128(2));
        for limit in ALL {
            let (uses, period) = limit.rule();
            let try_at = |person, at| wait(count(&limits.people, (person, limit), limit.rule(), at));
            for _ in 0..uses {
                assert_eq!(try_at(one, now), None, "{limit:?}");
            }
            assert_eq!(try_at(one, now), Some(period.as_secs() + 1), "{limit:?}");
            assert_eq!(try_at(two, now), None, "{limit:?} counts people apart");
            let almost = now + period - Duration::from_millis(1);
            assert_eq!(try_at(one, almost), Some(1), "{limit:?}");
            assert_eq!(try_at(one, now + period), None, "{limit:?}");
        }
    }

    #[test]
    fn memory_has_a_limit() {
        let (windows, now) = (Windows::<u32>::default(), Instant::now());
        for key in 0..MAX_ENTRIES as u32 * 2 + 10 {
            assert!(count(&windows, key, (1, MINUTE), now).is_ok());
            assert!(windows.lock().unwrap().len() <= MAX_ENTRIES);
        }
    }

    #[test]
    fn a_full_table_drops_ended_windows_first() {
        let (windows, now) = (Windows::<u32>::default(), Instant::now());
        count(&windows, 0, (1, HOUR), now).unwrap();
        for key in 1..MAX_ENTRIES as u32 {
            count(&windows, key, (1, MINUTE), now).unwrap();
        }
        count(&windows, u32::MAX, (1, MINUTE), now + MINUTE).unwrap();
        assert_eq!(windows.lock().unwrap().len(), 2);
        assert!(count(&windows, 0, (1, HOUR), now + MINUTE).is_err());
    }

    #[test]
    fn the_header_counts_only_when_it_is_trusted() {
        let parts = |header: Option<&str>, peer: &str| {
            let mut request = Request::builder();
            if let Some(header) = header {
                request = request.header("cf-connecting-ip", header);
            }
            let mut parts = request.body(()).unwrap().into_parts().0;
            parts.extensions.insert(ConnectInfo::<SocketAddr>(peer.parse().unwrap()));
            parts
        };
        let ip = |text: &str| Some(text.parse::<IpAddr>().unwrap());
        let spoofed = parts(Some("203.0.113.9"), "192.0.2.1:9");
        assert_eq!(Limits::new(false).address(&spoofed), ip("192.0.2.1"));
        assert_eq!(Limits::new(true).address(&spoofed), ip("203.0.113.9"));
        assert_eq!(Limits::new(true).address(&parts(Some("nonsense"), "192.0.2.1:9")), ip("192.0.2.1"));
        assert_eq!(Limits::new(true).address(&parts(None, "[::ffff:192.0.2.1]:9")), ip("192.0.2.1"));
        let v6 = parts(Some("2001:db8:1:2:3:4:5:6"), "192.0.2.1:9");
        assert_eq!(Limits::new(true).address(&v6), ip("2001:db8:1:2::"));
        let limits = Limits::new(true);
        (0..60).for_each(|_| limits.check_anonymous(&spoofed).unwrap());
        assert!(wait(limits.check_anonymous(&spoofed)).is_some());
        assert_eq!(wait(limits.check_anonymous(&v6)), None);
    }
}
