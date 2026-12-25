//! The list of notifications. Nothing of it is saved on the phone.

use fitness_contracts::{NotificationsSeenRequest, Page, PageRequest, SocialNotification, UnreadCount};
use reqwest::Method;

use crate::{CoreError, MobileCore, api::Call};

impl MobileCore {
    pub async fn notification_list(
        &self,
        request: PageRequest,
    ) -> Result<Page<SocialNotification>, CoreError> {
        self.ask(Call::get("/notifications").query("cursor", request.cursor)).await
    }

    pub async fn notification_unread(&self) -> Result<UnreadCount, CoreError> {
        self.ask(Call::get("/notifications/unread")).await
    }

    pub async fn notification_seen(&self, request: NotificationsSeenRequest) -> Result<(), CoreError> {
        self.ask(Call::new(Method::PUT, "/notifications/seen").body(&request)?).await
    }
}
