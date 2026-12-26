#![allow(dead_code)]
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering::SeqCst};

use fitness_mobile_core::{Clock, CoreError, Now, Storage};
use jiff::{civil::DateTime, tz::TimeZone};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tempfile::TempDir;
use uuid::Uuid;

pub const ACCOUNT: Uuid = Uuid::from_u128(1);
pub const NOW: i64 = 1_800_000_000_000;

pub async fn storage(dir: &TempDir) -> Storage {
    Storage::open(dir.path(), ACCOUNT).await.unwrap()
}

pub struct TestClock {
    mono: AtomicU64,
    wall: AtomicI64,
}

impl TestClock {
    pub fn new() -> Self {
        Self { mono: AtomicU64::new(1_000_000), wall: AtomicI64::new(NOW) }
    }
    pub fn advance(&self, seconds: u64) {
        self.mono.fetch_add(seconds * 1000, SeqCst);
        self.wall.fetch_add(seconds as i64 * 1000, SeqCst);
    }
    /// Someone changes the time of the phone. The other clock goes on.
    pub fn set_back(&self, seconds: u64) {
        self.wall.fetch_sub(seconds as i64 * 1000, SeqCst);
    }
    pub fn reboot(&self) {
        self.mono.store(5_000, SeqCst);
    }
}

impl Clock for TestClock {
    fn mono_ms(&self) -> u64 {
        self.mono.load(SeqCst)
    }
    fn wall_ms(&self) -> i64 {
        self.wall.load(SeqCst)
    }
}

pub mod fake;
pub mod health;
pub mod transfer;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::Duration,
};

use async_trait::async_trait;
use fitness_contracts::{MediaDraft, SessionState};
use fitness_mobile_core::{
    Account, AccountObserver, BuildSettings, IdentityError, IdentitySource, MobileCore, Platform,
    SecretVault, VaultError,
};

/// An invented picture of 40 by 30 without metadata. Only its structure is real.
pub const JPEG: &[u8] = &[
    0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0, 0xFF, 0xC0, 0, 11,
    8, 0, 30, 0, 40, 1, 1, 0x11, 0, 0xFF, 0xDA, 0, 8, 1, 1, 0, 0, 63, 0, 1, 2, 3, 0xFF, 0xD9,
];

pub fn sha256_hex(text: &str) -> String {
    let hash = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, text.as_bytes());
    hash.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Default)]
pub struct MemoryVault {
    pub values: Mutex<HashMap<String, String>>,
    pub broken: AtomicBool,
}

impl MemoryVault {
    fn check(&self) -> Result<(), VaultError> {
        if self.broken.load(SeqCst) { Err(VaultError) } else { Ok(()) }
    }
    pub fn text(&self) -> String {
        format!("{:?}", self.values.lock().unwrap())
    }
}

#[async_trait]
impl SecretVault for MemoryVault {
    async fn store(&self, name: &str, text: &str) -> Result<(), VaultError> {
        self.check()?;
        self.values.lock().unwrap().insert(name.into(), text.into());
        Ok(())
    }
    async fn load(&self, name: &str) -> Result<Option<String>, VaultError> {
        self.check()?;
        Ok(self.values.lock().unwrap().get(name).cloned())
    }
    async fn delete(&self, name: &str) -> Result<(), VaultError> {
        self.check()?;
        self.values.lock().unwrap().remove(name);
        Ok(())
    }
}

/// Stands in for Google's sheet: gives a token for `user`, or fails or closes as told.
pub struct FakeGoogle {
    pub answer: Mutex<Result<Option<u128>, IdentityError>>,
    pub nonces: Mutex<Vec<String>>,
    pub forgotten: AtomicU64,
}

#[async_trait]
impl IdentitySource for FakeGoogle {
    async fn google_token(&self, client_id: &str, hash: &str) -> Result<Option<String>, IdentityError> {
        assert_eq!(client_id, "client.example.test");
        self.nonces.lock().unwrap().push(hash.into());
        self.answer.lock().unwrap().map(|user| user.map(|user| format!("{user}:{hash}")))
    }
    async fn forget(&self) -> Result<(), IdentityError> {
        self.forgotten.fetch_add(1, SeqCst);
        Ok(())
    }
}

#[derive(Default)]
pub struct Diary(pub Mutex<Vec<String>>);

#[async_trait]
impl AccountObserver for Diary {
    async fn account_opened(&self, account: &Arc<Account>) {
        self.0.lock().unwrap().push(format!("opened {}", account.id.as_u128()));
    }
    async fn account_closed(&self, account: Uuid) {
        self.0.lock().unwrap().push(format!("closed {}", account.as_u128()));
    }
}

/// One phone: its folder and secrets survive a restart of the app.
pub struct Phone {
    pub dir: TempDir,
    pub server: fake::Fake,
    pub vault: Arc<MemoryVault>,
    pub google: Arc<FakeGoogle>,
    pub diary: Arc<Diary>,
    pub clock: Arc<TestClock>,
}

impl Phone {
    pub async fn new() -> Self {
        let google =
            FakeGoogle { answer: Mutex::new(Ok(Some(1))), nonces: Mutex::default(), forgotten: 0.into() };
        Self {
            dir: TempDir::new().unwrap(),
            server: fake::Fake::start().await,
            vault: Arc::default(),
            google: Arc::new(google),
            diary: Arc::default(),
            clock: Arc::new(TestClock::new()),
        }
    }

    /// A phone on which person 1 has signed in and has a profile.
    pub async fn signed_in() -> (Self, MobileCore) {
        let phone = Self::new().await;
        phone.server.add_profile(user(1), "an");
        let core = phone.start().await;
        assert_eq!(core.sign_in_google().await.unwrap(), Some(SessionState::SignedIn));
        (phone, core)
    }

    pub fn settings(&self) -> BuildSettings {
        BuildSettings {
            api_url: Some(self.server.url.clone()),
            auth_url: Some(self.server.url.clone()),
            google_client_id: Some("client.example.test".into()),
            ..BuildSettings::default()
        }
    }

    /// What an Android service gets: no window, no secrets.
    pub async fn open(&self) -> MobileCore {
        MobileCore::open(self.dir.path(), self.clock.clone(), self.settings()).await.unwrap()
    }

    pub async fn start(&self) -> MobileCore {
        let core = self.open().await;
        core.start(self.platform()).await;
        core
    }

    pub fn platform(&self) -> Platform {
        Platform { vault: self.vault.clone(), identity: self.google.clone(), observer: self.diary.clone() }
    }

    pub fn google_gives(&self, answer: Result<Option<u128>, IdentityError>) {
        *self.google.answer.lock().unwrap() = answer;
    }

    pub fn active(&self) -> Option<String> {
        std::fs::read_to_string(self.dir.path().join("active-account")).ok()
    }

    pub fn has_task(&self) -> bool {
        self.dir.path().join("unfinished-task").exists()
    }

    /// Every file of the app that contains the text.
    pub fn files_with(&self, text: &str) -> Vec<PathBuf> {
        let has = |bytes: Vec<u8>| bytes.windows(text.len()).any(|part| part == text.as_bytes());
        all_files(self.dir.path()).into_iter().filter(|p| std::fs::read(p).is_ok_and(has)).collect()
    }

    pub async fn draft(&self, core: &MobileCore) -> MediaDraft {
        let file = self.dir.path().join("prepared.jpg");
        std::fs::write(&file, JPEG).unwrap();
        core.accept_picture(&file).await.unwrap()
    }
}

pub fn all_files(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().map(|e| e.unwrap().path());
    entries.flat_map(|p| if p.is_dir() { all_files(&p) } else { vec![p] }).collect()
}

pub fn user(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// Waits for something that happens in the background.
pub async fn eventually(what: &str, check: impl AsyncFn() -> bool) {
    for _ in 0..500 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("did not happen: {what}");
}

pub const HOME: &str = "Asia/Ho_Chi_Minh";

/// A local time in a zone, for example `2027-01-04T07:00`.
pub fn at(local: &str, zone: &str) -> Now {
    let zone = TimeZone::get(zone).unwrap();
    let time: DateTime = local.parse().unwrap();
    let wall_ms = zone.to_timestamp(time).unwrap().as_millisecond();
    Now { wall_ms, mono_ms: u64::try_from(wall_ms).unwrap() / 2, boot_count: 3, zone }
}

pub fn later(now: &Now, minutes: i64) -> Now {
    let mono_ms = now.mono_ms + u64::try_from(minutes * 60_000).unwrap();
    Now { wall_ms: now.wall_ms + minutes * 60_000, mono_ms, ..now.clone() }
}

/// A request as the interface sends it.
pub fn req<T: DeserializeOwned>(json: Value) -> T {
    serde_json::from_value(json).unwrap()
}

/// `field/reason` of a refusal.
pub fn refusal<T: std::fmt::Debug>(result: Result<T, CoreError>) -> String {
    match result.unwrap_err() {
        CoreError::ConflictIn(field, reason) => format!("{field}/{reason}"),
        CoreError::Validation(e) => format!("{}/{}", e.field, e.reason),
        CoreError::NotFound => "not found".into(),
        other => panic!("{other:?}"),
    }
}

/// An exercise without targets.
pub fn plain(exercise: uuid::Uuid) -> serde_json::Value {
    serde_json::json!({ "exerciseId": exercise, "targetSets": null, "targetReps": null, "restSeconds": null })
}
