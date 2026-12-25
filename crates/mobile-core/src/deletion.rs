//! Deleting one's posts or the whole account. The records on the phone go only after the server has agreed.

use std::sync::Arc;

use fitness_contracts::{ErrorCode, FieldError};

use crate::{
    Account, CoreError, MobileCore, Notice,
    accounts::{self, Step},
    api::Call,
};

/// What the answer to a deletion request means for the phone.
pub enum Answer {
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
            if is_unclear(&error) {
                // The posts stay held, and the person decides.
                tracing::warn!(%error, "the deletion of the content is unanswered");
                return Err(CoreError::DeletionUnanswered("content"));
            }
            self.release_posts(&account, &held).await?;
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
        let access = match self.confirm_identity(&account).await {
            Ok(Some(access)) => access,
            Ok(None) => return Ok(false),
            // Nothing was sent now, but an earlier request may have been accepted.
            Err(error) if error.is_offline() && accounts::is_unanswered(&self.0.dir, account.id) => {
                return Err(CoreError::DeletionUnanswered("account"));
            }
            Err(error) => return Err(error),
        };
        let _gate = self.0.gate.lock().await;
        account.runs.seal().await?;
        match self.request_deletion(&account, &access).await {
            Answer::Accepted => {
                self.erase(&account, &access).await;
                Ok(true)
            }
            Answer::Refused(error) => {
                account.runs.unseal().await;
                Err(error)
            }
            Answer::Unknown(error) => {
                tracing::warn!(%error, "the deletion is unanswered");
                account.runs.unseal().await;
                Err(CoreError::DeletionUnanswered("account"))
            }
        }
    }

    /// Repeats a request whose answer was lost. A server that did not get the first one refuses this one,
    /// because the sign-in is no longer recent.
    pub(crate) async fn repeat_deletion(&self) {
        let Ok(account) = self.signed_in().await else { return };
        if !accounts::is_unanswered(&self.0.dir, account.id) {
            return;
        }
        let Ok(access) = self.token(&account, None).await else { return };
        let _gate = self.0.gate.lock().await;
        // Another command may have settled it while this one waited.
        let waiting = accounts::is_unanswered(&self.0.dir, account.id);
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

    /// Only a 403 answers an earlier request with "no". A failure to send this one says nothing about it.
    pub(crate) async fn request_deletion(&self, account: &Arc<Account>, access: &str) -> Answer {
        let dir = &self.0.dir;
        let asked_before = accounts::deletion_asked(dir, account.id);
        let error = match self.send_deletion(account, access).await {
            Ok(()) => {
                self.log("save the task", accounts::write_task(dir, account.id, Step::DeletionAccepted));
                return Answer::Accepted;
            }
            Err(error) => error,
        };
        let refused = error.status() == Some(403);
        let never_left = matches!(error, CoreError::Offline { maybe_sent: false } | CoreError::File(_));
        if !refused && (asked_before || !never_left) {
            return Answer::Unknown(error);
        }
        self.log("clear the task", accounts::deletion_refused(dir, account.id));
        Answer::Refused(if refused { nothing_deleted() } else { error })
    }

    async fn send_deletion(&self, account: &Account, access: &str) -> Result<(), CoreError> {
        let http = self.http()?;
        accounts::ask_deletion(&self.0.dir, account.id)?;
        http.api(&Call::post("/me/deletion"), access).await
    }

    /// The caller holds the gate and has sealed the runs.
    pub(crate) async fn erase(&self, account: &Arc<Account>, access: &str) {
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

/// True when the server may have carried out the request all the same.
fn is_unclear(error: &CoreError) -> bool {
    matches!(error, CoreError::Offline { maybe_sent: true } | CoreError::Unexpected(_))
        || error.status().is_some_and(|status| status >= 500)
}

fn nothing_deleted() -> CoreError {
    let field = FieldError { field: "account".to_owned(), reason: "notDeleted".to_owned() };
    CoreError::Refused { status: 403, code: ErrorCode::Unauthenticated, fields: vec![field] }
}
