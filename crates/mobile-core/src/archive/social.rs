//! What the server knows about the person: their own content, and the names on their lists.

use std::{path::Path, sync::Arc, time::Duration};

use fitness_contracts::{
    MyProfile, Page, PeopleFilter, Person, Post, SocialPart,
    rest::{ExportEntry, ExportPart, MediaLink},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use super::{Transfer, write::json};
use crate::{Account, CoreError, MobileCore, api::Call, jpeg, text::choice};

const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// When the server names no time.
const USUAL_WAIT: Duration = Duration::from_secs(5);
const MAX_WAITS: u32 = 10;

const PEOPLE: [(PeopleFilter, &str); 5] = [
    (PeopleFilter::Friends, "friends"),
    (PeopleFilter::CloseFriends, "closeFriends"),
    (PeopleFilter::Blocked, "blocked"),
    (PeopleFilter::Received, "requestsReceived"),
    (PeopleFilter::Sent, "requestsSent"),
];
const PARTS: [(ExportPart, &str); 6] = [
    (ExportPart::Comments, "comments"),
    (ExportPart::Reactions, "reactions"),
    (ExportPart::HiddenPosts, "hidden-posts"),
    (ExportPart::Reports, "reports"),
    (ExportPart::Groups, "groups"),
    (ExportPart::Account, "account"),
];

/// All of it or nothing, and the number of posts. Only stopping and a full phone are errors: without the social
/// part the file is still worth saving.
pub async fn write(
    core: &MobileCore,
    account: &Arc<Account>,
    folder: &Path,
    work: &Transfer,
) -> Result<(SocialPart, u32), CoreError> {
    let social = folder.join("social");
    std::fs::create_dir_all(social.join("pictures"))?;
    let mut visit = Visit { core, account, work, waits: 0 };
    let part = match visit.write(&social).await {
        Ok(posts) => return Ok((SocialPart::Included, posts)),
        Err(error @ (CoreError::File(_) | CoreError::Transfer(_))) => return Err(error),
        Err(error) if error.is_offline() => SocialPart::Offline,
        Err(error) => {
            tracing::warn!(%error, "the file is made without the social part");
            SocialPart::Failed
        }
    };
    crate::files::remove_folder(&social)?;
    Ok((part, 0))
}

struct Visit<'a> {
    core: &'a MobileCore,
    account: &'a Arc<Account>,
    work: &'a Transfer,
    waits: u32,
}

impl Visit<'_> {
    async fn write(&mut self, folder: &Path) -> Result<u32, CoreError> {
        let me: MyProfile = self.ask(|| Call::get("/me")).await?;
        json(&folder.join("profile.json"), &me)?;
        if me.avatar_version.is_some() {
            self.picture(&format!("/users/{}/avatar", me.id), &folder.join("pictures/profile.jpg")).await?;
        }
        let mut people = Map::new();
        for (filter, name) in PEOPLE {
            let filter = choice(&filter)?;
            let list: Vec<Person> =
                self.pages(|| Call::get("/people").query("filter", Some(filter.as_str()))).await?;
            people.insert(name.to_owned(), value(&list)?);
        }
        json(&folder.join("people.json"), &people)?;
        let posts: Vec<Post> = self.pages(|| Call::get(format!("/users/{}/posts", me.id))).await?;
        json(&folder.join("posts.json"), &posts)?;
        for post in &posts {
            for media in &post.media {
                let file = folder.join(format!("pictures/{}.jpg", media.media_id));
                self.picture(&format!("/posts/{}/media/{}", post.id, media.media_id), &file).await?;
            }
        }
        for (part, name) in PARTS {
            let part = choice(&part)?;
            let list: Vec<ExportEntry> =
                self.pages(|| Call::get("/me/export").query("part", Some(part.as_str()))).await?;
            json(&folder.join(format!("{name}.json")), &list)?;
        }
        Ok(super::format::count(posts.len()))
    }

    async fn pages<T: DeserializeOwned>(&mut self, call: impl Fn() -> Call) -> Result<Vec<T>, CoreError> {
        let (mut items, mut cursor) = (Vec::new(), None::<String>);
        loop {
            let page: Page<T> = self.ask(|| call().query("cursor", cursor.clone())).await?;
            items.extend(page.items);
            if items.len() > super::MAX_ENTRIES {
                return Err(CoreError::Unexpected("number of entries"));
            }
            cursor = page.next_cursor;
            if cursor.is_none() {
                return Ok(items);
            }
        }
    }

    async fn picture(&mut self, path: &str, file: &Path) -> Result<(), CoreError> {
        let link: MediaLink = self.ask(|| Call::get(path)).await?;
        let bytes = self.core.http()?.get_file(&link.url).await?;
        if jpeg::plain_size(&bytes).is_none() {
            return Err(CoreError::Unexpected("picture"));
        }
        Ok(std::fs::write(file, bytes)?)
    }

    async fn ask<T: DeserializeOwned>(&mut self, call: impl Fn() -> Call) -> Result<T, CoreError> {
        loop {
            self.work.stopped()?;
            match self.core.call(self.account, call()).await {
                Err(CoreError::RateLimited { wait }) if self.waits < MAX_WAITS => {
                    self.waits += 1;
                    let mut left = wait.unwrap_or(USUAL_WAIT).min(LONGEST_WAIT);
                    while !left.is_zero() {
                        self.work.stopped()?;
                        let part = left.min(Duration::from_secs(1));
                        tokio::time::sleep(part).await;
                        left -= part;
                    }
                }
                result => return result,
            }
        }
    }
}

fn value(list: &impl Serialize) -> Result<Value, CoreError> {
    serde_json::to_value(list).map_err(|_| CoreError::Corrupt("export"))
}
