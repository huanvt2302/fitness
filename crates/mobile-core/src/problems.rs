//! When the app stopped unexpectedly: the time and the place in its code, on this phone only. Never a message,
//! because a message can hold what a person typed.

use std::path::Path;

use fitness_contracts::{Problem, ProblemSource};
use serde::{Deserialize, Serialize};

use crate::{CoreError, MobileCore, core::locked, files};

const FILE: &str = "problems.json";
/// Written by Kotlin when it ends. One entry in the form of [`Problem`].
const ANDROID_FILE: &str = "problem-android.json";
const MAX_PROBLEMS: usize = 20;
const MAX_AGE_MS: i64 = 30 * 24 * 60 * 60 * 1000;
const MAX_PLACE: usize = 300;
/// The interface may write no more until the next start.
const MAX_FROM_PAGE: u32 = 5;

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Diary {
    problems: Vec<Problem>,
    /// The newest end of the app that Android has told.
    last_exit_ms: i64,
    /// The person has not been told yet.
    is_news: bool,
}

fn plain(place: &str) -> String {
    let known = |c: char| c.is_ascii_alphanumeric() || "._:$/-() ,".contains(c);
    place.chars().take(MAX_PLACE).map(|c| if known(c) { c } else { '?' }).collect()
}

/// A file that cannot be read is as good as none.
fn load(dir: &Path) -> Diary {
    let text = files::read(&dir.join(FILE)).ok().flatten();
    text.and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

fn save(dir: &Path, diary: &Diary) -> Result<(), CoreError> {
    let text = serde_json::to_vec(diary).map_err(|_| CoreError::Corrupt("problems"))?;
    Ok(files::write_whole(&dir.join(FILE), &text)?)
}

impl Diary {
    fn add(&mut self, problem: Problem) {
        self.is_news |= problem.source != ProblemSource::Page;
        self.problems.push(Problem {
            place: plain(&problem.place),
            app_version: plain(&problem.app_version),
            ..problem
        });
        let extra = self.problems.len().saturating_sub(MAX_PROBLEMS);
        self.problems.drain(..extra);
    }

    fn forget_old(&mut self, now_ms: i64) {
        self.problems.retain(|problem| now_ms.saturating_sub(problem.at_ms) <= MAX_AGE_MS);
    }
}

/// For the panic hook, which has no core. Never fails.
pub fn write_panic(dir: &Path, app_version: &str, at_ms: i64, place: &str) {
    add(
        dir,
        Problem {
            at_ms,
            app_version: app_version.to_owned(),
            source: ProblemSource::App,
            place: place.to_owned(),
        },
    );
}

fn add(dir: &Path, problem: Problem) {
    let mut diary = load(dir);
    diary.add(problem);
    if let Err(error) = save(dir, &diary) {
        tracing::warn!(%error, "a problem was not written down");
    }
}

pub(crate) fn erase(dir: &Path) -> Result<(), CoreError> {
    files::remove(&dir.join(ANDROID_FILE))?;
    Ok(files::remove(&dir.join(FILE))?)
}

impl MobileCore {
    /// Newest first.
    #[must_use]
    pub fn problems(&self) -> Vec<Problem> {
        let mut diary = load(&self.0.dir);
        diary.forget_old(self.0.clock.wall_ms());
        diary.problems.reverse();
        diary.problems
    }

    pub fn problems_clear(&self) -> Result<(), CoreError> {
        let diary = load(&self.0.dir);
        files::remove(&self.0.dir.join(ANDROID_FILE))?;
        save(&self.0.dir, &Diary { last_exit_ms: diary.last_exit_ms, ..Diary::default() })
    }

    /// From the interface. A report that is too much or cannot be written is dropped.
    pub fn problem_from_page(&self, app_version: &str, place: &str) {
        let mut count = locked(&self.0.page_problems);
        if *count < MAX_FROM_PAGE {
            *count += 1;
            add(
                &self.0.dir,
                Problem {
                    at_ms: self.0.clock.wall_ms(),
                    app_version: app_version.to_owned(),
                    source: ProblemSource::Page,
                    place: place.to_owned(),
                },
            );
        }
    }

    /// Call once at the start of the app. `last_exit`: the time and reason of the last unexpected end, from
    /// Android. The interface tells the person once, see [`MobileCore::take_stopped`].
    pub fn problems_at_start(&self, app_version: &str, last_exit: Option<(i64, &str)>) {
        let dir = &self.0.dir;
        let mut diary = load(dir);
        let android = dir.join(ANDROID_FILE);
        if let Ok(Some(text)) = files::read(&android) {
            if let Ok(problem) = serde_json::from_slice::<Problem>(&text) {
                diary.add(Problem { source: ProblemSource::Android, ..problem });
            }
            self.log("delete a problem that was taken over", files::remove(&android));
        }
        if let Some((at_ms, reason)) = last_exit.filter(|exit| exit.0 > diary.last_exit_ms) {
            diary.last_exit_ms = at_ms;
            // An ordinary crash is described better by the entry of Rust or Kotlin.
            if reason != "CRASH" {
                diary.add(Problem {
                    at_ms,
                    app_version: app_version.to_owned(),
                    source: ProblemSource::System,
                    place: reason.to_owned(),
                });
            }
        }
        diary.forget_old(self.0.clock.wall_ms());
        let is_news = std::mem::take(&mut diary.is_news);
        self.log("write down problems", save(dir, &diary));
        if is_news {
            self.stopped_before();
        }
    }
}
