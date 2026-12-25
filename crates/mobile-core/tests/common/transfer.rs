//! Saves and restores as the shell does it, with copied files instead of a ZIP.

use std::{collections::BTreeMap, path::Path};

use fitness_contracts::{DataCounts, ExportPrepareRequest, ExportReady, ImportPreview};
use fitness_mobile_core::{CoreError, MobileCore, Now, Unpacked};
use serde_json::Value;

use super::{HOME, all_files, at};

pub type Files = BTreeMap<String, Vec<u8>>;

pub const RECORDS: &str = include_str!("records.sql");

pub fn now() -> Now {
    at("2027-01-15T15:00", HOME)
}

pub async fn sql(core: &MobileCore, sql: &'static str) {
    let account = core.account().unwrap();
    sqlx::raw_sql(sql).execute(account.storage.writer()).await.unwrap();
}

pub async fn prepare(core: &MobileCore, with_social: bool) -> Result<ExportReady, CoreError> {
    core.export_prepare(&now(), "0.5.0", ExportPrepareRequest { with_social }).await
}

/// Everything in the prepared folder, by the names inside the ZIP.
pub async fn saved(core: &MobileCore) -> Files {
    let (work, folder, name) = core.export_ready().await.unwrap();
    assert_eq!(name, "fitnesscircle-2027-01-15.zip");
    let files = contents(&folder);
    core.export_saved(&now(), work).await.unwrap();
    files
}

pub fn contents(folder: &Path) -> Files {
    let name = |path: &Path| path.strip_prefix(folder).unwrap().to_str().unwrap().to_owned();
    all_files(folder).into_iter().map(|path| (name(&path), std::fs::read(&path).unwrap())).collect()
}

pub async fn export(core: &MobileCore) -> Files {
    assert_eq!(prepare(core, false).await.unwrap().left_out, 0);
    saved(core).await
}

pub async fn open(core: &MobileCore, files: &Files) -> Result<ImportPreview, CoreError> {
    let list: Vec<_> = files.iter().map(|(name, bytes)| (name.clone(), bytes.clone())).collect();
    open_list(core, &list).await
}

/// A list can hold one name twice, as a ZIP can.
pub async fn open_list(core: &MobileCore, files: &[(String, Vec<u8>)]) -> Result<ImportPreview, CoreError> {
    let (work, folder) = core.import_folder().await?;
    let mut unpacked = Vec::new();
    for (i, (name, bytes)) in files.iter().enumerate() {
        let path = folder.join(i.to_string());
        std::fs::write(&path, bytes).unwrap();
        unpacked.push(Unpacked { name: name.clone(), path, bytes: bytes.len() as u64 });
    }
    core.import_read(&now(), work, unpacked).await
}

pub async fn restore(core: &MobileCore, files: &Files) -> Result<DataCounts, CoreError> {
    let preview = open(core, files).await?;
    let added = core.import_apply(&now()).await?;
    assert_eq!(added, preview.to_add);
    Ok(added)
}

pub fn data(files: &Files) -> Value {
    serde_json::from_slice(&files["fitness/data.json"]).unwrap()
}
