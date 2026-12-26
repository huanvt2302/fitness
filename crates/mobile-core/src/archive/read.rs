//! Reads the files of an export. They are not trusted: everything is checked before a row is written.

use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::BufReader,
    path::PathBuf,
};

use serde::de::DeserializeOwned;
use uuid::Uuid;

use super::{
    check::{Points, check},
    format::{Archive, FORMAT, Manifest, VERSION},
    gpx,
};
use crate::{CoreError, api::MAX_PICTURE, jpeg, text::invalid};

/// The same for writing and for reading, so that a saved file can always be restored.
pub const MAX_ENTRIES: usize = 20_000;
pub const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

/// One file that Kotlin has unpacked. `name` is its name inside the ZIP, `path` where it is now.
#[derive(Debug, Clone)]
pub struct Unpacked {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
}

pub struct Content {
    pub manifest: Manifest,
    pub archive: Archive,
    pub routes: HashMap<Uuid, PathBuf>,
    pub photos: HashMap<Uuid, PathBuf>,
}

fn damaged<T>() -> Result<T, CoreError> {
    invalid("file", "damaged")
}

fn json<T: DeserializeOwned>(path: &PathBuf) -> Result<T, CoreError> {
    serde_json::from_slice(&std::fs::read(path)?).or_else(|_| damaged())
}

/// Refuses what is too large, before anything is read.
pub fn check_size(files: &[Unpacked]) -> Result<(), CoreError> {
    let fitness = files.iter().filter(|file| !file.name.starts_with("social/"));
    let total: u64 = fitness.map(|file| file.bytes).sum();
    let is_large = files.iter().any(|file| file.bytes > MAX_ENTRY_BYTES);
    if files.len() > MAX_ENTRIES || is_large || total > MAX_TOTAL_BYTES {
        return invalid("file", "tooLarge");
    }
    Ok(())
}

pub fn read(files: &[Unpacked], built_in: &HashSet<Uuid>) -> Result<Content, CoreError> {
    check_size(files)?;
    let mut by_name = HashMap::new();
    let mut is_double = false;
    for file in files {
        is_double |= by_name.insert(file.name.as_str(), &file.path).is_some();
    }
    let Some(manifest) = by_name.remove("manifest.json") else { return invalid("file", "notOurs") };
    let Ok(plain) = serde_json::from_slice::<serde_json::Value>(&std::fs::read(manifest)?) else {
        return invalid("file", "notOurs");
    };
    if plain["format"] != FORMAT {
        return invalid("file", "notOurs");
    }
    if plain["formatVersion"].as_u64().is_some_and(|version| version > u64::from(VERSION)) {
        return invalid("file", "newer");
    }
    let manifest: Manifest = serde_json::from_value(plain).or_else(|_| damaged())?;
    let Some(data) = by_name.remove("fitness/data.json") else { return damaged() };
    let archive: Archive = json(data)?;
    let (mut routes, mut photos) = (HashMap::new(), HashMap::new());
    for (name, path) in by_name {
        if ["README.txt", "fitness/activities.csv", "fitness/sets.csv"].contains(&name)
            || name.starts_with("social/")
        {
            continue;
        }
        let kinds = [("fitness/routes/", ".gpx", &mut routes), ("fitness/photos/", ".jpg", &mut photos)];
        let found = kinds.into_iter().find_map(|(folder, end, list)| {
            let text = name.strip_prefix(folder)?.strip_suffix(end)?;
            // Exactly the form that is written, so that two names cannot mean one run.
            Some((Uuid::parse_str(text).ok().filter(|id| id.to_string() == text)?, list))
        });
        let Some((id, list)) = found else { return damaged() };
        list.insert(id, path.clone());
    }
    let points = count_points(&routes)?;
    let with_route = archive.activities.iter().filter(|activity| activity.has_route()).count();
    let is_wrong = is_double
        || manifest.format_version == 0
        || with_route != routes.len()
        || points.values().any(|count| *count == 0)
        || !check(&archive, &points, built_in).is_empty()
        || !are_photos(&archive, &photos)?;
    if is_wrong { damaged() } else { Ok(Content { manifest, archive, routes, photos }) }
}

/// Each photo has its file and the other way round, and each is a picture as this app makes them.
fn are_photos(archive: &Archive, files: &HashMap<Uuid, PathBuf>) -> Result<bool, CoreError> {
    let rows: Vec<_> = archive.activities.iter().filter_map(|activity| activity.photo.as_ref()).collect();
    for row in &rows {
        let Some(path) = files.get(&row.id) else { return Ok(false) };
        if std::fs::metadata(path)?.len() > MAX_PICTURE as u64
            || jpeg::plain_size(&std::fs::read(path)?) != Some((row.width, row.height))
        {
            return Ok(false);
        }
    }
    Ok(rows.len() == files.len())
}

fn count_points(routes: &HashMap<Uuid, PathBuf>) -> Result<Points, CoreError> {
    let mut points = Points::new();
    for (id, path) in routes {
        let mut count = 0;
        let is_whole = gpx::read(BufReader::new(File::open(path)?), |_| {
            count += 1;
            true
        });
        if is_whole.is_none() {
            return damaged();
        }
        points.insert(*id, count);
    }
    Ok(points)
}
