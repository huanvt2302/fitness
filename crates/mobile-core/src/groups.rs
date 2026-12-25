//! Groups, challenges and events (F18 to F20). The server decides who may see them. The phone keeps one copy of each
//! group, and counts one's own number for a challenge.

use std::{collections::HashMap, sync::Arc};

use fitness_contracts::{
    Challenge, ChallengeCreateRequest, ChallengeKind, ChallengePreview, ChallengeRequest,
    ChallengeShareRequest, EventAnswerRequest, EventRequest, EventSaveRequest, GroupAnswerRequest,
    GroupCreateRequest, GroupDetail, GroupPageRequest, GroupPersonRequest, GroupRef, GroupRenameRequest,
    GroupRequest, GroupView, Groups, GroupsView, Page, Post,
    rest::{
        ChallengeNumberBody, CreateChallengeBody, CreateGroupBody, EventAnswerBody, EventBody, GroupNameBody,
    },
};
use fitness_domain::{
    challenge::{self, check_dates, is_open_on},
    social,
};
use jiff::civil::Date;
use reqwest::Method;
use uuid::Uuid;

use crate::{
    Account, CoreError, MobileCore, Now, Storage,
    api::{Call, is_final},
    copies,
    core::locked,
    pictures,
    social::{cached, is_missing, uncache},
    text::{choice, date, stored_date},
};

/// Keys of `social_cache`. A single group has its ID behind this word.
const GROUPS: &str = "groups";
pub(crate) const GROUP: &str = "group ";

fn key(group: Uuid) -> String {
    format!("{GROUP}{group}")
}

fn path(group: Uuid) -> String {
    format!("/groups/{group}")
}

/// Keeps a slow answer from replacing the copy of a request that began after it.
#[derive(Default)]
pub(crate) struct Order {
    begun: u64,
    /// Everything that began up to this number is over.
    floor: u64,
    /// The number of the request behind each copy, by key.
    kept: HashMap<String, u64>,
}

impl Order {
    fn begin(&mut self) -> u64 {
        self.begun += 1;
        self.begun
    }

    /// Whether this request is the newest one for the copy so far.
    fn keep(&mut self, key: String, number: u64) -> bool {
        let last = self.kept.entry(key).or_default();
        let is_newest = number > self.floor && number >= *last;
        if is_newest {
            *last = number;
        }
        is_newest
    }
}

impl MobileCore {
    // Copies

    async fn keep_group(&self, account: &Account, number: u64, group: &GroupDetail) -> Result<(), CoreError> {
        let key = key(group.id);
        let _turn = account.keeping.lock().await;
        if locked(&account.groups).keep(key.clone(), number) {
            copies::save(account, &*self.0.clock, &key, group).await?;
        }
        Ok(())
    }

    /// The group is gone, for everyone or for this person.
    async fn forget_group(&self, account: &Account, group: Uuid) -> Result<(), CoreError> {
        let _turn = account.keeping.lock().await;
        {
            let mut order = locked(&account.groups);
            let number = order.begin();
            order.keep(key(group), number);
            order.keep(GROUPS.into(), number);
        }
        uncache(&account.storage, &key(group)).await?;
        uncache(&account.storage, GROUPS).await?;
        account.storage.empty_journal().await;
        // A saved picture does not say whether its post was for this group. The others can be downloaded again.
        account.delete_pictures(pictures::POST)
    }

    /// All copies of groups hold other people.
    pub(crate) async fn forget_groups(&self, account: &Account) -> Result<(), CoreError> {
        let _turn = account.keeping.lock().await;
        {
            let mut order = locked(&account.groups);
            order.floor = order.begun;
        }
        sqlx::query("DELETE FROM social_cache WHERE key = ?1 OR key GLOB ?2")
            .bind(GROUPS)
            .bind(format!("{GROUP}*"))
            .execute(account.storage.writer())
            .await?;
        account.storage.empty_journal().await;
        Ok(())
    }

    /// Sends something that is answered with the whole group.
    async fn change_group(
        &self,
        account: &Arc<Account>,
        group: Uuid,
        call: Call,
    ) -> Result<GroupDetail, CoreError> {
        let number = locked(&account.groups).begin();
        match self.call::<GroupDetail>(account, call).await {
            Ok(detail) => {
                self.keep_group(account, number, &detail).await?;
                Ok(detail)
            }
            Err(error) => Err(self.what_is_gone(account, group, error).await),
        }
    }

    /// A 404 does not say whether the group is gone, or only what was asked for. One look at the group tells.
    async fn what_is_gone(&self, account: &Arc<Account>, group: Uuid, error: CoreError) -> CoreError {
        if !is_missing(&error) {
            return error;
        }
        match self.read_group(account, group).await {
            Ok(_) => CoreError::ItemGone,
            Err(error) => error,
        }
    }

    async fn read_group(&self, account: &Arc<Account>, group: Uuid) -> Result<GroupDetail, CoreError> {
        let number = locked(&account.groups).begin();
        match self.call::<GroupDetail>(account, Call::get(path(group))).await {
            Ok(detail) => {
                self.keep_group(account, number, &detail).await?;
                Ok(detail)
            }
            Err(error) if is_missing(&error) => {
                self.forget_group(account, group).await?;
                Err(CoreError::NotFound)
            }
            Err(error) => Err(error),
        }
    }

    /// Sends something new under an ID that stays the same only while it is not known whether it has arrived.
    async fn create_once<T>(
        &self,
        what: String,
        send: impl AsyncFnOnce(Uuid) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        let id = *locked(&self.0.new_ids).entry(what.clone()).or_insert_with(Uuid::now_v7);
        let result = send(id).await;
        if !matches!(&result, Err(error) if !is_final(error)) {
            locked(&self.0.new_ids).remove(&what);
        }
        result
    }

    // Groups

    pub async fn group_list(&self) -> Result<GroupsView, CoreError> {
        let account = self.signed_in().await?;
        let number = locked(&account.groups).begin();
        match self.call::<Groups>(&account, Call::get("/groups")).await {
            Ok(lists) => {
                let _turn = account.keeping.lock().await;
                if locked(&account.groups).keep(GROUPS.into(), number) {
                    copies::save(&account, &*self.0.clock, GROUPS, &lists).await?;
                }
                Ok(GroupsView { lists, saved_at_ms: None })
            }
            Err(error) if error.is_offline() => {
                copies::delete_expired(&account, &*self.0.clock).await?;
                let (lists, saved) = cached(&account.storage, GROUPS).await?.ok_or(error)?;
                Ok(GroupsView { lists, saved_at_ms: Some(saved) })
            }
            Err(error) => Err(error),
        }
    }

    pub async fn group_get(&self, request: GroupRequest) -> Result<GroupView, CoreError> {
        let account = self.signed_in().await?;
        match self.read_group(&account, request.group_id).await {
            Ok(group) => Ok(GroupView { group, saved_at_ms: None }),
            Err(error) if error.is_offline() => {
                copies::delete_expired(&account, &*self.0.clock).await?;
                let saved = cached(&account.storage, &key(request.group_id)).await?;
                let (group, saved) = saved.ok_or(error)?;
                Ok(GroupView { group, saved_at_ms: Some(saved) })
            }
            Err(error) => Err(error),
        }
    }

    pub async fn group_create(&self, request: GroupCreateRequest) -> Result<GroupDetail, CoreError> {
        let account = self.signed_in().await?;
        let name = social::group_name(&request.name)?;
        self.create_once(format!("group {name}"), async |id| {
            let number = locked(&account.groups).begin();
            let call = Call::post("/groups").body(&CreateGroupBody { id, name })?;
            let group = self.call(&account, call).await?;
            self.keep_group(&account, number, &group).await?;
            Ok(group)
        })
        .await
    }

    pub async fn group_rename(&self, request: GroupRenameRequest) -> Result<GroupDetail, CoreError> {
        let account = self.signed_in().await?;
        let name = social::group_name(&request.name)?;
        let call = Call::new(Method::PATCH, path(request.group_id)).body(&GroupNameBody { name })?;
        self.change_group(&account, request.group_id, call).await
    }

    /// A group that is gone already counts as deleted.
    pub async fn group_delete(&self, request: GroupRequest) -> Result<(), CoreError> {
        self.end_group(request.group_id, Call::delete(path(request.group_id))).await
    }

    pub async fn group_leave(&self, request: GroupRequest) -> Result<(), CoreError> {
        let call = Call::delete(format!("{}/membership", path(request.group_id)));
        self.end_group(request.group_id, call).await
    }

    async fn end_group(&self, group: Uuid, call: Call) -> Result<(), CoreError> {
        let account = self.signed_in().await?;
        match self.call::<()>(&account, call).await {
            Err(error) if !is_missing(&error) => Err(error),
            _ => self.forget_group(&account, group).await,
        }
    }

    /// Answers an invitation. Saying yes also works after an earlier no.
    pub async fn group_answer(&self, request: GroupAnswerRequest) -> Result<(), CoreError> {
        let account = self.signed_in().await?;
        let group = request.group_id;
        if request.accept {
            let call = Call::post(format!("{}/accept", path(group)));
            return self.change_group(&account, group, call).await.map(|_| ());
        }
        match self.call(&account, Call::post(format!("{}/decline", path(group)))).await {
            // The invitation is gone, and the person did not want it.
            Err(error) if is_missing(&error) => Ok(()),
            result => result,
        }
    }

    pub async fn group_invite(&self, request: GroupPersonRequest) -> Result<GroupDetail, CoreError> {
        self.about_member(request, |path| Call::new(Method::PUT, path), "members").await
    }

    pub async fn group_remove(&self, request: GroupPersonRequest) -> Result<GroupDetail, CoreError> {
        self.about_member(request, Call::delete, "members").await
    }

    pub async fn group_hand_over(&self, request: GroupPersonRequest) -> Result<GroupDetail, CoreError> {
        self.about_member(request, Call::post, "owner").await
    }

    async fn about_member(
        &self,
        request: GroupPersonRequest,
        call: impl FnOnce(String) -> Call,
        word: &str,
    ) -> Result<GroupDetail, CoreError> {
        let account = self.signed_in().await?;
        let call = call(format!("{}/{word}/{}", path(request.group_id), request.user_id));
        self.change_group(&account, request.group_id, call).await
    }

    /// Not saved, because nothing here says when access to them ends.
    pub async fn group_posts(&self, request: GroupPageRequest) -> Result<Page<Post>, CoreError> {
        let account = self.signed_in().await?;
        let call = Call::get(format!("{}/posts", path(request.group_id))).query("cursor", request.cursor);
        match self.post_page(&account, call).await {
            Err(error) => Err(self.what_is_gone(&account, request.group_id, error).await),
            page => page,
        }
    }

    // Challenges

    pub async fn challenge_create(
        &self,
        now: &Now,
        request: ChallengeCreateRequest,
    ) -> Result<GroupDetail, CoreError> {
        let account = self.signed_in().await?;
        let title = social::item_title(&request.title)?;
        challenge::ChallengeKind::from(request.kind).check_target(request.target)?;
        let (start, end) = (date(&request.start_date, "startDate")?, date(&request.end_date, "endDate")?);
        check_dates(start, end, now.today(), 0)?;
        let group = request.group_id;
        let what =
            format!("challenge {group} {} {} {start} {end} {title}", choice(&request.kind)?, request.target);
        self.create_once(what, async |id| {
            let body = CreateChallengeBody {
                id,
                title,
                kind: request.kind,
                target: request.target,
                start_date: request.start_date,
                end_date: request.end_date,
            };
            let call = Call::post(format!("{}/challenges", path(group))).body(&body)?;
            self.change_group(&account, group, call).await
        })
        .await
    }

    pub async fn challenge_delete(&self, request: ChallengeRequest) -> Result<GroupDetail, CoreError> {
        let account = self.signed_in().await?;
        let call = Call::delete(format!("/challenges/{}", request.challenge_id));
        self.change_group(&account, request.group_id, call).await
    }

    /// Reads only this phone.
    pub async fn challenge_preview(
        &self,
        now: &Now,
        request: ChallengeRequest,
    ) -> Result<ChallengePreview, CoreError> {
        let account = self.signed_in().await?;
        let saved: Option<(GroupDetail, i64)> = cached(&account.storage, &key(request.group_id)).await?;
        let (group, _) = saved.ok_or(CoreError::NotFound)?;
        let challenge = group.challenges.iter().find(|challenge| challenge.id == request.challenge_id);
        count(&account.storage, now, challenge.ok_or(CoreError::NotFound)?).await
    }

    /// Sends one number: the one that the person has just seen, and only if it is still right.
    pub async fn challenge_share(
        &self,
        now: &Now,
        request: ChallengeShareRequest,
    ) -> Result<GroupDetail, CoreError> {
        let (group_id, challenge_id) = (request.group_id, request.challenge_id);
        let counted = self.challenge_preview(now, ChallengeRequest { group_id, challenge_id }).await?;
        if counted.value != request.value {
            return Err(CoreError::ConflictIn("value", "changed"));
        }
        let account = self.signed_in().await?;
        let call = Call::new(Method::PUT, format!("/challenges/{challenge_id}/number"));
        let call = call.body(&ChallengeNumberBody { value: counted.value })?;
        self.change_group(&account, group_id, call).await
    }

    pub async fn challenge_take_back(&self, request: ChallengeRequest) -> Result<GroupDetail, CoreError> {
        let account = self.signed_in().await?;
        let call = Call::delete(format!("/challenges/{}/number", request.challenge_id));
        self.change_group(&account, request.group_id, call).await
    }

    // Events

    pub async fn event_save(&self, request: EventSaveRequest) -> Result<GroupDetail, CoreError> {
        let account = self.signed_in().await?;
        let title = social::item_title(&request.title)?;
        let place = request.place.as_deref().map(social::event_place).transpose()?.flatten();
        let note = request.note.as_deref().map(social::event_note).transpose()?.flatten();
        let starts_at_ms = request.starts_at_ms;
        social::event_start(starts_at_ms, self.0.clock.wall_ms())?;
        let group = request.group_id;
        let mut body = EventBody { id: None, title, place, note, starts_at_ms };
        if let Some(event) = request.event_id {
            let call = Call::new(Method::PUT, format!("/events/{event}")).body(&body)?;
            return self.change_group(&account, group, call).await;
        }
        let what = format!("event {group} {starts_at_ms} {:?} {:?} {:?}", body.title, body.place, body.note);
        self.create_once(what, async |id| {
            body.id = Some(id);
            let call = Call::post(format!("{}/events", path(group))).body(&body)?;
            self.change_group(&account, group, call).await
        })
        .await
    }

    pub async fn event_delete(&self, request: EventRequest) -> Result<GroupDetail, CoreError> {
        let account = self.signed_in().await?;
        let call = Call::delete(format!("/events/{}", request.event_id));
        self.change_group(&account, request.group_id, call).await
    }

    pub async fn event_answer(&self, request: EventAnswerRequest) -> Result<GroupDetail, CoreError> {
        let account = self.signed_in().await?;
        let path = format!("/events/{}/answer", request.event_id);
        let call = match request.answer {
            Some(answer) => Call::new(Method::PUT, path).body(&EventAnswerBody { answer })?,
            None => Call::delete(path),
        };
        self.change_group(&account, request.group_id, call).await
    }
}

/// The name of a group as it was last seen, for a post that waits.
pub(crate) async fn known(storage: &Storage, id: Uuid) -> Result<GroupRef, CoreError> {
    let saved: Option<(Groups, i64)> = cached(storage, GROUPS).await?;
    let name = saved.and_then(|(lists, _)| lists.groups.into_iter().find(|group| group.id == id)?.name);
    Ok(GroupRef { id, name })
}

#[derive(sqlx::FromRow)]
struct Counted {
    is_imported: bool,
    active_ms: i64,
    distance_m: Option<f64>,
}

/// Counts what was recorded with this app (N4). Workouts from Health Connect never become a part of the number.
async fn count(storage: &Storage, now: &Now, challenge: &Challenge) -> Result<ChallengePreview, CoreError> {
    let day = |text: &str| -> Result<Date, CoreError> { stored_date(text) };
    let (start, end) = (day(&challenge.start_date)?, day(&challenge.end_date)?);
    let is_run = challenge.kind == ChallengeKind::RunDistance;
    let rows: Vec<Counted> = sqlx::query_as(
        "SELECT source = 'HEALTH_CONNECT' AS is_imported, active_ms, distance_m FROM activity_sessions
         WHERE status = 'COMPLETED' AND superseded_by IS NULL AND local_date BETWEEN ?1 AND ?2
           AND (NOT ?3 OR activity_type = 'RUNNING')",
    )
    .bind(start.to_string())
    .bind(end.to_string())
    .bind(is_run)
    .fetch_all(storage.reader())
    .await?;
    let (imported, own): (Vec<_>, Vec<_>) = rows.into_iter().partition(|row| row.is_imported);
    let number = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    Ok(ChallengePreview {
        value: match challenge.kind {
            ChallengeKind::Workouts => number(own.len()),
            ChallengeKind::ActiveMinutes => {
                let minutes = own.iter().map(|row| row.active_ms).sum::<i64>() / 60_000;
                u32::try_from(minutes).unwrap_or(u32::MAX)
            }
            // The conversion cuts off the part of a metre, and stays within the type.
            ChallengeKind::RunDistance => own.iter().filter_map(|row| row.distance_m).sum::<f64>() as u32,
        },
        left_out_imported: number(imported.len()),
        without_distance: if is_run {
            number(own.iter().filter(|row| row.distance_m.is_none()).count())
        } else {
            0
        },
        is_open: is_open_on(start, end, now.today()),
    })
}
