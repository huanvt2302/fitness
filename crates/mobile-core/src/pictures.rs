//! Pictures for the interface. The server is asked at every view. A saved copy replaces only the download, or
//! the answer while the phone is offline. For pictures of others this ends after 7 days, see `copies.rs`.

use std::{path::Path, sync::Arc, time::SystemTime};

use fitness_contracts::rest::MediaLink;
use uuid::Uuid;

use crate::{
    Account, CoreError, MobileCore,
    api::{Call, MAX_PICTURE},
    copies,
    core::{View, locked},
    files, jpeg, quick_log,
};

const MAX_SAVED: u64 = 100 * 1024 * 1024;

/// What follows `http://media.localhost`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Address {
    Draft(Uuid),
    Post {
        post: Uuid,
        media: Uuid,
    },
    Avatar {
        user: Uuid,
        version: Uuid,
    },
    /// Of a quick log. Only on this phone.
    Workout(Uuid),
}

impl Address {
    /// Every part must be an ID, so no address can name another file.
    fn parse(path: &str) -> Option<Self> {
        let mut parts = path.strip_prefix('/')?.split('/');
        let kind = parts.next()?;
        let first = Uuid::parse_str(parts.next()?).ok()?;
        let second = parts.next().map(Uuid::parse_str).transpose().ok()?;
        match (kind, second, parts.next()) {
            ("draft", None, None) => Some(Self::Draft(first)),
            ("workout", None, None) => Some(Self::Workout(first)),
            ("post", Some(media), None) => Some(Self::Post { post: first, media }),
            ("avatar", Some(version), None) => Some(Self::Avatar { user: first, version }),
            _ => None,
        }
    }
}

/// How the names of all saved post pictures start.
pub const POST: &str = "post-";

pub fn post_prefix(post: Uuid) -> String {
    format!("{POST}{post}-")
}

pub fn avatar_prefix(user: Uuid) -> String {
    format!("avatar-{user}-")
}

impl MobileCore {
    /// The JPEG for a path such as `/post/{postId}/{mediaId}`. Every error means 404 to the interface.
    pub async fn picture(&self, path: &str) -> Result<Vec<u8>, CoreError> {
        let account = self.signed_in().await?;
        let (call, name, own) = match Address::parse(path).ok_or(CoreError::NotFound)? {
            Address::Draft(id) => {
                return files::read(&account.draft_file(id))?.ok_or(CoreError::NotFound);
            }
            Address::Workout(id) => return quick_log::photo(&account.storage, id).await,
            Address::Post { post, media } => (
                Call::get(format!("/posts/{post}/media/{media}")),
                format!("{}{media}.jpg", post_prefix(post)),
                locked(&account.own_posts).contains(&post),
            ),
            Address::Avatar { user, version } => (
                Call::get(format!("/users/{user}/avatar")),
                format!("{}{version}.jpg", avatar_prefix(user)),
                user == account.id,
            ),
        };
        let saved = account.pictures().join(&name);
        match self.call::<MediaLink>(&account, call).await {
            Ok(link) => match files::read(&saved)? {
                Some(bytes) => {
                    let kept = copies::confirm_picture(&account, &*self.0.clock, &name, own, || Ok(()));
                    self.log("save the time of a picture", kept.await);
                    Ok(bytes)
                }
                None => self.download(&account, &link, &name, own).await,
            },
            Err(error) if error.is_offline() => {
                copies::delete_expired(&account, &*self.0.clock).await?;
                files::read(&saved)?.ok_or(error)
            }
            Err(error) => {
                // Otherwise the copy could appear again while the phone is offline.
                if error.status() == Some(404) {
                    files::remove(&saved)?;
                }
                Err(error)
            }
        }
    }

    async fn download(
        &self,
        account: &Arc<Account>,
        link: &MediaLink,
        name: &str,
        own: bool,
    ) -> Result<Vec<u8>, CoreError> {
        let bytes = self.http()?.get_file(&link.url).await?;
        if jpeg::plain_size(&bytes).is_none() {
            return Err(CoreError::Unexpected("picture"));
        }
        // The person may have signed out during the download.
        if self.view() == View::In(account.id) {
            let folder = account.pictures();
            let kept = copies::confirm_picture(account, &*self.0.clock, name, own, || {
                make_room(&folder, bytes.len() as u64, MAX_SAVED)?;
                files::write_whole(&folder.join(name), &bytes)
            });
            self.log("save a picture", kept.await);
        }
        Ok(bytes)
    }

    /// Takes over a picture that Android has prepared, and deletes the given file in every case.
    pub async fn accept_picture(&self, file: &Path) -> Result<fitness_contracts::MediaDraft, CoreError> {
        let result = self.keep_draft(file).await;
        self.log("delete a prepared picture", files::remove(file));
        result
    }

    async fn keep_draft(&self, file: &Path) -> Result<fitness_contracts::MediaDraft, CoreError> {
        let account = self.signed_in().await?;
        let unreadable = || fitness_domain::ValidationError { field: "file", reason: "notAnImage" };
        if std::fs::metadata(file)?.len() > MAX_PICTURE as u64 {
            return Err(unreadable().into());
        }
        let bytes = std::fs::read(file)?;
        let (width, height) = jpeg::plain_size(&bytes).ok_or_else(unreadable)?;
        let draft_id = Uuid::now_v7();
        files::write_whole(&account.draft_file(draft_id), &bytes)?;
        Ok(fitness_contracts::MediaDraft { draft_id, width, height })
    }
}

/// Deletes the oldest saved pictures until `needed` more bytes fit.
fn make_room(folder: &Path, needed: u64, limit: u64) -> std::io::Result<()> {
    let mut saved = Vec::new();
    for file in files::list(folder)? {
        let data = file.metadata()?;
        saved.push((data.modified().unwrap_or(SystemTime::UNIX_EPOCH), data.len(), file.path()));
    }
    saved.sort();
    let mut total: u64 = saved.iter().map(|(_, size, _)| size).sum();
    for (_, size, path) in saved {
        if total + needed <= limit {
            break;
        }
        files::remove(&path)?;
        total -= size;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_addresses_are_read() {
        let id = Uuid::from_u128(1);
        assert_eq!(Address::parse(&format!("/draft/{id}")), Some(Address::Draft(id)));
        assert_eq!(Address::parse(&format!("/post/{id}/{id}")), Some(Address::Post { post: id, media: id }));
        assert_eq!(
            Address::parse(&format!("/avatar/{id}/{id}")),
            Some(Address::Avatar { user: id, version: id })
        );
        for bad in [
            String::new(),
            "/".into(),
            format!("draft/{id}"),
            "/draft/..".into(),
            "/draft/../../active-account".into(),
            format!("/draft/{id}/"),
            format!("/draft/{id}/{id}"),
            format!("/post/{id}"),
            format!("/post/{id}/{id}/{id}"),
            format!("/avatar/{id}/..%2f"),
            format!("/other/{id}"),
        ] {
            assert_eq!(Address::parse(&bad), None, "{bad}");
        }
    }

    #[test]
    fn the_oldest_pictures_go_first() {
        let dir = tempfile::TempDir::new().unwrap();
        for (age, name) in [(30, "oldest"), (20, "middle"), (10, "newest")] {
            let path = dir.path().join(name);
            std::fs::write(&path, [0; 10]).unwrap();
            let time = SystemTime::now() - std::time::Duration::from_secs(age);
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        }
        let left = || files::list(dir.path()).unwrap().len();
        make_room(dir.path(), 5, 35).unwrap();
        assert_eq!(left(), 3);
        make_room(dir.path(), 10, 35).unwrap();
        assert!(!dir.path().join("oldest").exists() && left() == 2);
        make_room(dir.path(), 35, 35).unwrap();
        assert_eq!(left(), 0);
    }
}
