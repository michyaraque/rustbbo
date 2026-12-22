use proto::messages::{GetModeratorUserInfo, ModeratorPermissions, ModeratorUserInfo};
use ui::layout::Node;
use ui::skin::State;

use super::actions::{StaffPage, open_staff_page};
use super::event::{Anchor, ModerationEvent, Recipient, ToolKind};
use super::look::{caption, color_text};
use super::shelf::instantiate;
use crate::host::{Ctx, Event};

const VIEW: &str = "user_info";
const FIELDS: &str = "fields";
const LOADING: &str = "loading_txt";
const ACTION: &str = "modaction_but";
const LAST_SANCTION: &str = "last_sanction_time_txt";
const NO_IDENTITY: &str = "No identity";
const RECENT_SANCTION_HOURS: i32 = 48;
const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const YEAR: i64 = 365 * DAY;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserAction {
    Chatlog,
    Visits,
    StaffInfo,
    Message,
    Action,
    ModeratorLog,
    Identity,
}

pub struct UserPanel {
    pub user_id: i32,
    pub issue_id: Option<i32>,
    data: Option<ModeratorUserInfo>,
}

fn time_ago(minutes: i32) -> String {
    let seconds = i64::from(minutes) * MINUTE;
    if seconds < 2 * MINUTE {
        return format!("{seconds} secs ago");
    }
    let (unit, name) = [(2 * HOUR, MINUTE, "mins"), (2 * DAY, HOUR, "hours"), (2 * YEAR, DAY, "days")]
        .into_iter()
        .find(|(limit, ..)| seconds < *limit)
        .map_or((YEAR, "years"), |(_, unit, name)| (unit, name));
    format!("{} {name} ago", (seconds as f64 / unit as f64).round())
}

fn sanction_color(age_hours: i32) -> Option<u32> {
    let fresh = RECENT_SANCTION_HOURS - age_hours;
    (fresh >= 0).then(|| ((255 * fresh / RECENT_SANCTION_HOURS) as u32) << 16)
}

fn or<'a>(text: &'a str, missing: &'a str) -> &'a str {
    if text.is_empty() { missing } else { text }
}

fn show(node: &mut Node, name: &str, visible: bool) {
    if let Some(found) = node.find_mut(name) {
        found.visible = visible;
    }
}

fn disable(node: &mut Node, name: &str) {
    if let Some(found) = node.find_mut(name) {
        found.state = State::Disabled;
    }
}

fn restrict(node: &mut Node, allowed: ModeratorPermissions) {
    if !allowed.chatlogs {
        disable(node, "chatlog_but");
    }
    if !allowed.alert {
        disable(node, "message_but");
    }
    if !(allowed.alert || allowed.kick || allowed.ban) {
        disable(node, ACTION);
    }
}

fn fill(node: &mut Node, info: &ModeratorUserInfo) {
    let captions: [(&str, &str); 7] = [
        ("name_txt", &info.name),
        ("trading_lock_expiry_txt", or(&info.trading_lock_expiry, "No active lock")),
        ("online_txt", if info.online { "Yes" } else { "No" }),
        ("last_purchase_txt", or(&info.last_purchase, "No purchases")),
        ("email_address_txt", or(&info.email, "No email found")),
        ("user_class_txt", or(&info.classification, "-")),
        (LAST_SANCTION, &info.last_sanction),
    ];
    for (name, text) in captions {
        caption(node, name, text);
    }
    caption(node, "registered_txt", &time_ago(info.registered_minutes_ago));
    caption(node, "last_login_txt", &time_ago(info.login_minutes_ago));
    caption(node, "cfh_count_txt", &info.calls_for_help.to_string());
    caption(node, "id_bans_txt", &info.identity_bans.to_string());
    for (name, view, count) in [
        ("abusive_cfh_count_txt", "view_abusive_cfh_count_txt", info.abusive_calls_for_help),
        ("caution_count_txt", "view_caution_count_txt", info.cautions),
        ("ban_count_txt", "view_ban_count_txt", info.bans),
        ("trading_lock_count_txt", "view_trading_lock_count_txt", info.trading_locks),
    ] {
        show(node, view, count > 0);
        caption(node, name, &count.to_string());
    }
    if let (Some(color), Some(sanction)) = (sanction_color(info.sanction_age_hours), node.find_mut(LAST_SANCTION)) {
        color_text(sanction, color);
    }
    if info.email == NO_IDENTITY {
        disable(node, ACTION);
    }
}

pub fn classify(path: &[String]) -> Option<UserAction> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "chatlog_but" => UserAction::Chatlog,
            "roomvisits_but" => UserAction::Visits,
            "habboinfotool_but" => UserAction::StaffInfo,
            "message_but" => UserAction::Message,
            ACTION => UserAction::Action,
            "view_caution_count_txt" | "view_ban_count_txt" | "view_trading_lock_count_txt" => UserAction::ModeratorLog,
            "view_id_bans_txt" => UserAction::Identity,
            _ => return None,
        })
    })
}

impl UserPanel {
    pub fn load(ctx: &mut Ctx, host: &mut Node, user_id: i32, issue_id: Option<i32>) -> Self {
        let panel = Self { user_id, issue_id, data: None };
        if host.find(VIEW).is_none()
            && let Some(mut view) = instantiate(ctx, VIEW)
        {
            restrict(&mut view, ctx.state.moderation.permissions);
            host.children.push(view);
        }
        panel.refresh(host);
        ctx.post(&GetModeratorUserInfo(user_id));
        panel
    }

    pub fn receive(&mut self, host: &mut Node, info: &ModeratorUserInfo) -> bool {
        if info.user_id != self.user_id {
            return false;
        }
        self.data = Some(info.clone());
        self.refresh(host);
        true
    }

    fn refresh(&self, host: &mut Node) {
        let Some(view) = host.find_mut(VIEW) else { return };
        show(view, FIELDS, self.data.is_some());
        show(view, LOADING, self.data.is_none());
        if let Some(info) = &self.data {
            fill(view, info);
        }
    }

    pub fn act(&self, ctx: &mut Ctx, action: UserAction, anchor: Anchor) {
        let Some(info) = &self.data else { return };
        let recipient = || Recipient { user_id: info.user_id, name: info.name.clone(), issue_id: self.issue_id };
        let tool = match action {
            UserAction::Chatlog => ToolKind::UserChatlog { user_id: info.user_id },
            UserAction::Visits => ToolKind::RoomVisits { user_id: info.user_id },
            UserAction::Message => ToolKind::Message(recipient()),
            UserAction::Action => ToolKind::Action(recipient()),
            UserAction::StaffInfo => return open_staff_page(ctx, StaffPage::UserInfo, &info.name),
            UserAction::ModeratorLog => return open_staff_page(ctx, StaffPage::ModeratorLog, &info.name),
            UserAction::Identity => return open_staff_page(ctx, StaffPage::Identity, &info.identity_id.to_string()),
        };
        ctx.emit(Event::Moderation(ModerationEvent::Toggle { tool, anchor: Some(anchor) }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(name: &str) -> Node {
        Node { kind: "text".into(), name: name.into(), ..Node::default() }
    }

    #[test]
    fn ages_use_the_largest_unit_with_at_least_two() {
        assert_eq!(time_ago(1), "60 secs ago");
        assert_eq!(time_ago(2), "2 mins ago");
        assert_eq!(time_ago(119), "119 mins ago");
        assert_eq!(time_ago(150), "3 hours ago");
        assert_eq!(time_ago(3 * 24 * 60), "3 days ago");
        assert_eq!(time_ago(2 * 365 * 24 * 60), "2 years ago");
    }

    #[test]
    fn recent_sanctions_fade_from_red_to_black() {
        assert_eq!((sanction_color(0), sanction_color(24)), (Some(0xFF_0000), Some(0x7F_0000)));
        assert_eq!((sanction_color(48), sanction_color(49)), (Some(0), None));
    }

    #[test]
    fn missing_details_say_so_and_counts_offer_their_log_only_when_there_is_one() {
        let names = ["email_address_txt", "ban_count_txt", "view_ban_count_txt", "caution_count_txt", "view_caution_count_txt"];
        let mut node = Node { children: names.map(text).into(), ..Node::default() };
        fill(&mut node, &ModeratorUserInfo { bans: 2, ..ModeratorUserInfo::default() });
        let caption = |name: &str| node.find(name).map(|n| n.caption.as_str());
        assert_eq!((caption("email_address_txt"), caption("ban_count_txt")), (Some("No email found"), Some("2")));
        let visible = |name: &str| node.find(name).is_some_and(|n| n.visible);
        assert!(visible("view_ban_count_txt") && !visible("view_caution_count_txt"));
    }

    #[test]
    fn buttons_follow_the_permissions_of_the_moderator() {
        let button = |name: &str| Node { kind: "button".into(), name: name.into(), ..Node::default() };
        let mut node = Node { children: ["chatlog_but", "message_but", ACTION].map(button).into(), ..Node::default() };
        restrict(&mut node, ModeratorPermissions { chatlogs: true, kick: true, ..ModeratorPermissions::default() });
        let states: Vec<State> = node.children.iter().map(|child| child.state).collect();
        assert_eq!(states, [State::Default, State::Disabled, State::Default]);
    }
}
