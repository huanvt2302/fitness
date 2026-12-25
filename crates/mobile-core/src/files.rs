//! Small file operations that survive a stop at any moment.

use std::{
    fs::{self, File},
    io::{self, ErrorKind, Write},
    path::Path,
    sync::{Mutex, PoisonError},
};

/// Two writers of one file would share its `.part` file, and one could publish what the other has begun.
static WRITING: Mutex<()> = Mutex::new(());

/// Replaces the file as a whole. A reader sees the old or the new content, never a part.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let part = path.with_extension("part");
    let written = File::create(&part).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()
    });
    if let Err(error) = written.and_then(|()| fs::rename(&part, path)) {
        // Without this, a full phone would keep the useless part.
        let _ = fs::remove_file(&part);
        return Err(error);
    }
    sync_folder(path)
}

/// Makes a rename or removal in the file's folder permanent.
pub fn sync_folder(path: &Path) -> io::Result<()> {
    path.parent().map_or(Ok(()), |folder| File::open(folder)?.sync_all())
}

pub fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    found(fs::read(path))
}

pub fn remove(path: &Path) -> io::Result<()> {
    found(fs::remove_file(path)).map(|_| ())
}

pub fn remove_folder(path: &Path) -> io::Result<()> {
    found(fs::remove_dir_all(path)).map(|_| ())
}

fn found<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The files of a folder. A missing folder has none.
pub fn list(folder: &Path) -> io::Result<Vec<fs::DirEntry>> {
    found(fs::read_dir(folder))?.map_or(Ok(Vec::new()), Iterator::collect)
}
