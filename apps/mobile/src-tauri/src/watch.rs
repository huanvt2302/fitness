//! Tells the page what changed without it.

use std::sync::{Mutex, PoisonError};

use fitness_contracts::AppEvent;
use fitness_mobile_core::{Changes, MobileCore};
use tauri::{Manager, State, WebviewWindow, async_runtime::JoinHandle, ipc::Channel};
use tokio::sync::watch::{Receiver, Sender};

/// The task that sends to the current page.
#[derive(Default)]
pub struct Watcher(Mutex<Option<JoinHandle<()>>>);

impl Watcher {
    /// Ends the task of the page before.
    pub fn replace(&self, task: impl Future<Output = ()> + Send + 'static) {
        let mut current = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(previous) = current.take() {
            previous.abort();
        }
        *current = Some(tauri::async_runtime::spawn(task));
    }
}

/// One for each channel.
pub struct Watchers {
    pub run: Watcher,
    pub app: Watcher,
    /// Whether the person can see the app.
    pub visible: Sender<bool>,
}

impl Default for Watchers {
    fn default() -> Self {
        Self { run: Watcher::default(), app: Watcher::default(), visible: Sender::new(true) }
    }
}

/// Sends a reason that nobody has shown yet, then a hint after each change, until the page is replaced.
#[tauri::command]
pub fn app_watch(
    window: WebviewWindow,
    core: State<'_, MobileCore>,
    watchers: State<'_, Watchers>,
    channel: Channel<AppEvent>,
) {
    // Before the answer, because the page asks for the state after it.
    let news = News::new(&core);
    watchers.app.replace(async move {
        // Sending to a closed window reports no error.
        let is_open = || window.get_webview_window(window.label()).is_some();
        news.tell(is_open, |event| channel.send(event).is_ok()).await;
    });
}

struct News {
    core: MobileCore,
    changes: Receiver<Changes>,
    told: Changes,
}

impl News {
    fn new(core: &MobileCore) -> Self {
        let changes = core.changes();
        let told = *changes.borrow();
        Self { core: core.clone(), changes, told }
    }

    /// Ends when the page is gone. What it was not told waits for the next page.
    async fn tell(mut self, is_open: impl Fn() -> bool, send: impl Fn(AppEvent) -> bool) {
        while is_open() {
            if !self.next().into_iter().flatten().all(&send) || self.changes.changed().await.is_err() {
                return;
            }
        }
    }

    fn next(&mut self) -> [Option<AppEvent>; 4] {
        // Looked at before the notice is taken: a change in between is then seen again, not missed.
        let now = *self.changes.borrow_and_update();
        let before = std::mem::replace(&mut self.told, now);
        let session = self
            .core
            .take_notice()
            .map(AppEvent::from)
            .or((now.session != before.session).then_some(AppEvent::SessionChanged));
        [
            session,
            (now.posts != before.posts).then_some(AppEvent::PostsChanged),
            (now.plan != before.plan).then_some(AppEvent::PlanChanged),
            self.core.take_stopped().then_some(AppEvent::AppStopped),
        ]
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering::SeqCst},
            mpsc,
        },
        time::Duration,
    };

    use fitness_contracts::PublishRequest;
    use fitness_mobile_core::{BuildSettings, Notice};
    use tauri::async_runtime::{block_on, spawn};

    use super::*;
    use crate::phone::{JPEG, core};

    /// Answers every request like a sign-in service that has ended the session.
    fn ending_service() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 4096]);
                let body = r#"{"error_code":"session_not_found"}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        address
    }

    fn page(core: &MobileCore, open: &Arc<AtomicBool>) -> mpsc::Receiver<AppEvent> {
        let (sender, events) = mpsc::channel();
        let open = open.clone();
        spawn(News::new(core).tell(move || open.load(SeqCst), move |event| sender.send(event).is_ok()));
        events
    }

    fn next(events: &mpsc::Receiver<AppEvent>) -> AppEvent {
        events.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    #[test]
    fn a_page_is_told_about_posts_and_the_session() {
        let dir = tempfile::tempdir().unwrap();
        let core = block_on(core(dir.path(), true, BuildSettings::default()));
        let events = page(&core, &Arc::new(AtomicBool::new(true)));

        let picture = dir.path().join("picture.jpg");
        std::fs::write(&picture, JPEG).unwrap();
        let draft = block_on(core.accept_picture(&picture)).unwrap();
        assert!(events.try_recv().is_err());
        let request =
            PublishRequest { draft_id: draft.draft_id, caption: None, visibility: None, group_id: None };
        block_on(core.publish(request)).unwrap();
        assert_eq!(next(&events), AppEvent::PostsChanged);

        core.plan_changed();
        while next(&events) != AppEvent::PlanChanged {}

        block_on(core.sign_out()).unwrap();
        while next(&events) != AppEvent::SessionChanged {}
    }

    #[test]
    fn a_reason_waits_for_a_page_and_is_told_once() {
        let dir = tempfile::tempdir().unwrap();
        let address = Some(ending_service());
        let settings =
            BuildSettings { api_url: address.clone(), auth_url: address, ..BuildSettings::default() };
        let core = block_on(core(dir.path(), true, settings));
        let mut changes = core.changes();

        let open = Arc::new(AtomicBool::new(true));
        let closed_page = page(&core, &open);
        open.store(false, SeqCst);
        assert!(block_on(core.my_profile()).is_err());
        block_on(async { changes.wait_for(|now| now.session > 0).await.map(|_| ()) }).unwrap();
        // It ends without telling anything.
        assert_eq!(
            closed_page.recv_timeout(Duration::from_secs(10)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        assert_eq!(core.changes().borrow().notice, Some(Notice::SessionEnded));

        open.store(true, SeqCst);
        assert_eq!(next(&page(&core, &open)), AppEvent::SessionEnded);
        assert_eq!(core.take_notice(), None);
    }
}
