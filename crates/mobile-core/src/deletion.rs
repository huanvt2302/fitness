//! Deleting one's posts or the whole account. The records on the phone go only after the server has agreed.

use std::sync::Arc;

use fitness_contracts::{ErrorCode, FieldError};

use crate::{
    Account, CoreError, MobileCore, Notice,
    accounts::{self, Step},
    api::Call,
};

/// What the answer to a deletion request means for the phone.
enum Answer {
    Accepted,
    /// Certainly not accepted.
    Refused(CoreError),
    /// Perhaps accepted. Nothing is deleted until this is known.
    Unknown(CoreError),
}

impl MobileCore {
    /// Deletes all posts, comments and reactions. Returns false when the person closed Google's sheet.
    pub async fn delete_content(&self) -> Result<bool, CoreError> {
        let account = self.signed_in().await?;
        let http = self.http()?;
        let Some(access) = self.confirm_identity(&account).await? else { return Ok(false) };
        // Nothing may be published during or after the request.
        let held = self.hold_posts(&account).await?;
        let sending = account.sending.lock().await;
        let result = http.api::<()>(&Call::delete("/me/content"), &access).await;
        drop(sending);
        if let Err(error) = result {
            // Without a clear answer the posts stay held, and the person decides.
            if !matches!(error, CoreError::Offline { maybe_sent: true }) {
                self.release_posts(&account, &held).await?;
            }
            return Err(error);
        }
        self.drop_all_posts(&account).await?;
        self.forget_everything_seen(&account).await?;
        Ok(true)
    }

    /// Deletes the account and all its records on this phone. Returns false when the person closed Google's
    /// sheet.
    pub async fn delete_account(&self) -> Result<bool, CoreError> {
        let account = self.signed_in().await?;
        if account.runs.current().await.is_some() {
            return Err(CoreError::ConflictIn("run", "unfinished"));
        }
        let Some(access) = self.confirm_identity(&account).await? else { return Ok(false) };
        let _gate = self.0.gate.lock().await;
        account.runs.seal().await?;
        match self.request_deletion(&account, &access).await {
            Answer::Accepted => {
                self.erase(&account, &access).await;
                Ok(true)
            }
            Answer::Refused(error) | Answer::Unknown(error) => {
                account.runs.unseal().await;
                Err(error)
            }
        }
    }

    /// Repeats a request whose answer was lost. A server that did not get the first one refuses this one,
    /// because the sign-in is no longer recent.
    pub(crate) async fn repeat_deletion(&self) {
        let task = accounts::read_task(&self.0.dir).filter(|task| task.step == Step::DeletionSent);
        let (Some(task), Ok(account)) = (task, self.signed_in().await) else { return };
        if task.account != account.id {
            return;
        }
        let Ok(access) = self.token(&account, None).await else { return };
        let _gate = self.0.gate.lock().await;
        // Another command may have settled it while this one waited.
        let waiting = accounts::read_task(&self.0.dir).is_some_and(|t| t.step == Step::DeletionSent);
        if !waiting || self.account().is_none() || account.runs.seal().await.is_err() {
            return;
        }
        match self.request_deletion(&account, &access).await {
            Answer::Accepted => return self.erase(&account, &access).await,
            Answer::Refused(_) => self.session_changed(Some(Notice::DeletionRefused)),
            Answer::Unknown(error) => tracing::warn!(%error, "the deletion is still unanswered"),
        }
        account.runs.unseal().await;
    }

    async fn request_deletion(&self, account: &Arc<Account>, access: &str) -> Answer {
        let dir = &self.0.dir;
        let http = match self.http() {
            Ok(http) => http,
            Err(error) => return Answer::Refused(error),
        };
        if let Err(error) = accounts::write_task(dir, account.id, Step::DeletionSent) {
            return Answer::Refused(error);
        }
        let error = match http.api::<()>(&Call::post("/me/deletion"), access).await {
            Ok(()) => {
                self.log("save the task", accounts::write_task(dir, account.id, Step::DeletionAccepted));
                return Answer::Accepted;
            }
            Err(error) => error,
        };
        let refused = match &error {
            CoreError::Offline { maybe_sent } => !maybe_sent,
            error => error.status() == Some(403),
        };
        if !refused {
            return Answer::Unknown(error);
        }
        self.log("clear the task", accounts::clear_task(dir));
        Answer::Refused(if error.is_offline() { error } else { nothing_deleted() })
    }

    /// The caller holds the gate and has sealed the runs.
    async fn erase(&self, account: &Arc<Account>, access: &str) {
        let mut done = self.clear_session().await;
        done &= self.close(account, Step::DeletionAccepted).await;
        if done {
            // Otherwise the next start repeats the cleaning.
            self.log("clear the task", accounts::clear_task(&self.0.dir));
        }
        self.session_changed(None);
        if let Ok(http) = self.http() {
            self.revoke(http, access).await;
        }
        if let Some(platform) = self.0.platform.get() {
            self.forget_google(platform).await;
        }
    }
}

fn nothing_deleted() -> CoreError {
    let field = FieldError { field: "account".to_owned(), reason: "notDeleted".to_owned() };
    CoreError::Refused { status: 403, code: ErrorCode::Unauthenticated, fields: vec![field] }
}
