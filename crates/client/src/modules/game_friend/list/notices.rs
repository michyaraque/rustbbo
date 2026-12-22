use proto::messages::{Friend, OnlineIndicator};

use super::asking::NO_RELATIONSHIP;
use crate::content::localization::Params;
use crate::host::{Alert, AlertKind, Ctx, Event, State};
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};

const ONLINE_NOTICES: &str = "friend_online_indicator.enabled";
const ONLINE_TEXT: &str = "notifications.friend_online";
pub(super) const ALERT_TITLE: &str = "${friendlist.alert.title}";

pub(super) fn alert(ctx: &mut Ctx, title: &str, summary: impl Into<String>) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: summary.into() }));
}

pub(super) fn text(ctx: &Ctx, key: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| key.to_string())
}

pub(super) fn variable(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).as_deref() == Some("true")
}

pub(super) fn error_text(code: i32, message_id: i32) -> String {
    match code {
        1 => "${friendlist.error.friendlistownlimit}".into(),
        2 => "${friendlist.error.friendlistlimitofrequester}".into(),
        3 => "${friendlist.error.friend_requests_disabled}".into(),
        4 => "${friendlist.error.requestnotfound}".into(),
        7 => "${friendlist.error.blocked_by_them}".into(),
        8 => "${friendlist.error.blocked_by_you}".into(),
        _ => format!("Received messenger error: msg: {message_id}, errorCode: {code}"),
    }
}

pub(super) fn follow_error_text(code: i32) -> String {
    match code {
        0 => "${friendlist.followerror.notfriend}".into(),
        1 => "${friendlist.followerror.offline}".into(),
        2 => "${friendlist.followerror.hotelview}".into(),
        3 => "${friendlist.followerror.prevented}".into(),
        _ => format!("Unknown follow friend error {code}"),
    }
}

pub(super) fn online_notice(state: &State, friend: &Friend) -> Option<Notification> {
    let gamedata = &state.boot.as_ref()?.gamedata;
    let wanted = match state.preferences.online_indicator {
        OnlineIndicator::Everyone => true,
        OnlineIndicator::RelationshipStatus => friend.relationship_status != NO_RELATIONSHIP,
        OnlineIndicator::Nobody => false,
    };
    if !wanted || !gamedata.variables.boolean(ONLINE_NOTICES) {
        return None;
    }
    let text = gamedata.texts.get(ONLINE_TEXT).unwrap_or_default().fill_param("name", &friend.name);
    let face = NotificationIcon::Face(friend.figure.clone());
    Some(Notification::new(text, NotificationStyle::FriendOnline).icon(face).link(format!("messenger/{}", friend.id)))
}
