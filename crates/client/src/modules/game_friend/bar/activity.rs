use assets::gamedata::Gamedata;
use proto::messages::{FriendActivity, FriendNotification};
use ui::animation::motion::drop_bounce;
use ui::layout::{Node, localize};
use ui::param::{INPUT_PROCESSOR, PARENT_CONTEXT};
use ui::skin::Rect;
use ui::window::Window;

use crate::session::badges::badge_name;

const EVENT_ICON: &str = "friend_bar_event_notification_icon";
const GAME_TOKEN: &str = "icon_game";
const GAME_NOTICE: &str = "btn_game";
const GAME_ICON: &str = "game_center_snowball_notification_icon";
const ICON_SIZE: i32 = 25;
const BOUNCE_MS: f64 = 600.0;
const SETTLE_MS: f64 = 200.0;
const BOUNCE_HEIGHT: f32 = 32.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub kind: FriendActivity,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Activities {
    seen: Vec<Activity>,
    since_ms: f64,
    pub event_id: Option<i32>,
}

pub fn is_on_game(window: &Window, (x, y): (i32, i32), path: &[String]) -> bool {
    path.iter().any(|name| name == GAME_TOKEN) || window.rect_of(GAME_NOTICE).is_some_and(|notice| notice.contains(x, y))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    Fresh,
    Repeated,
}

impl Activity {
    fn is_viewed_once(&self) -> bool {
        self.kind != FriendActivity::PlayingGame
    }

    fn notice_name(&self) -> Option<&'static str> {
        (self.kind == FriendActivity::PlayingGame).then_some(GAME_NOTICE)
    }

    fn icon(&self) -> &'static str {
        if self.kind == FriendActivity::PlayingGame { GAME_ICON } else { EVENT_ICON }
    }

    pub fn texts(&self, gamedata: &Gamedata) -> (&'static str, String) {
        let named = |key: String| gamedata.texts.get(&key).unwrap_or_default();
        match self.kind {
            FriendActivity::RoomEvent => ("${friendbar.notify.event}", self.message.clone()),
            FriendActivity::Achievement => ("${friendbar.notify.achievement}", badge_name(|key| gamedata.texts.get(key), &self.message)),
            FriendActivity::Quest => ("${friendbar.notify.quest}", named(format!("quests.{}.name", self.message))),
            FriendActivity::PlayingGame | FriendActivity::FinishedGame => {
                ("${friendbar.notify.game}", named(format!("gamecenter.{}.name", self.message)))
            }
        }
    }
}

impl Activities {
    pub fn add(&mut self, notification: FriendNotification, now_ms: f64) -> News {
        let FriendNotification { activity: kind, message, .. } = notification;
        let known = self.seen.iter().any(|activity| activity.kind == kind);
        self.seen.retain(|activity| {
            activity.kind != kind && !(kind == FriendActivity::FinishedGame && activity.kind == FriendActivity::PlayingGame)
        });
        if kind != FriendActivity::FinishedGame {
            self.seen.push(Activity { kind, message });
            self.since_ms = now_ms;
        }
        if known { News::Repeated } else { News::Fresh }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Activity> {
        self.seen.iter()
    }

    pub fn game(&self) -> Option<&str> {
        self.seen.iter().find(|activity| activity.kind == FriendActivity::PlayingGame).map(|activity| activity.message.as_str())
    }

    pub fn viewed(&mut self) {
        self.seen.retain(|activity| !activity.is_viewed_once());
    }

    pub fn is_bouncing(&self, now_ms: f64) -> bool {
        !self.seen.is_empty() && now_ms - self.since_ms < BOUNCE_MS + SETTLE_MS
    }

    pub fn offset(&self, now_ms: f64) -> i32 {
        let progress = ((now_ms - self.since_ms) / BOUNCE_MS).clamp(0.0, 1.0);
        drop_bounce(BOUNCE_HEIGHT, progress as f32).round() as i32
    }

    pub fn icons(&self) -> Vec<Node> {
        let mut icons: Vec<&'static str> = Vec::new();
        for icon in self.seen.iter().map(Activity::icon) {
            if !icons.contains(&icon) {
                icons.insert(0, icon);
            }
        }
        icons.into_iter().map(icon).collect()
    }

    pub fn dropping(&self) -> Option<&'static str> {
        self.seen.last().map(Activity::icon)
    }
}

fn icon(asset: &'static str) -> Node {
    let rect = Rect::new(0, 0, ICON_SIZE, ICON_SIZE);
    let mut picture = Node { kind: "static_bitmap".into(), name: asset.into(), rect, ..Node::default() };
    picture.vars.insert("asset_uri".into(), asset.into());
    let (name, params) = if asset == GAME_ICON { (GAME_TOKEN, INPUT_PROCESSOR | PARENT_CONTEXT) } else { ("token", 0) };
    Node { kind: "region".into(), name: name.into(), params, rect, children: vec![picture], ..Node::default() }
}

pub fn piece(template: &Node, activity: &Activity, gamedata: &Gamedata) -> Node {
    let (title, message) = activity.texts(gamedata);
    let mut piece = template.clone();
    if let Some(name) = activity.notice_name() {
        piece.name = name.into();
    }
    if let Some(node) = piece.find_mut("title") {
        node.set_caption(&localize(title, |key| gamedata.texts.get(key)));
    }
    if let Some(node) = piece.find_mut("items").and_then(|items| items.children.iter_mut().find(|child| &*child.name == "message")) {
        node.set_caption(&message);
    }
    piece
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(activity: FriendActivity) -> FriendNotification {
        FriendNotification { friend_id: 1, activity, message: "x".into() }
    }

    #[test]
    fn only_the_notice_and_the_icon_of_a_game_lead_to_the_games() {
        let name = |activity: FriendActivity| {
            let mut activities = Activities::default();
            activities.add(told(activity), 0.0);
            activities.iter().next().and_then(Activity::notice_name)
        };
        assert_eq!((name(FriendActivity::PlayingGame), name(FriendActivity::Quest)), (Some(GAME_NOTICE), None));
        let notice = Node { name: GAME_NOTICE.into(), rect: Rect::new(0, 40, 100, 30), ..Node::default() };
        let window = Window::new(Node { rect: Rect::new(0, 0, 100, 100), children: vec![notice], ..Node::default() });
        assert!(is_on_game(&window, (10, 50), &[]) && !is_on_game(&window, (10, 20), &["pieces".into()]));
        assert!(is_on_game(&window, (10, 20), &["icons".into(), GAME_TOKEN.into()]));
    }

    #[test]
    fn activities_replace_their_kind_and_leave_once_seen() {
        let mut activities = Activities::default();
        assert_eq!(activities.add(told(FriendActivity::Quest), 0.0), News::Fresh);
        assert_eq!(activities.add(told(FriendActivity::Quest), 0.0), News::Repeated);
        activities.add(told(FriendActivity::PlayingGame), 0.0);
        assert_eq!((activities.iter().count(), activities.game(), activities.icons().len()), (2, Some("x"), 2));
        activities.viewed();
        assert_eq!(activities.iter().count(), 1);
        activities.add(told(FriendActivity::FinishedGame), 0.0);
        assert_eq!(activities.iter().count(), 0);
    }

    #[test]
    fn the_icon_drops_onto_the_tab() {
        let mut activities = Activities::default();
        assert!(!activities.is_bouncing(0.0));
        activities.add(told(FriendActivity::RoomEvent), 100.0);
        assert!(activities.is_bouncing(600.0) && !activities.is_bouncing(901.0));
        assert_eq!((activities.offset(100.0), activities.offset(900.0)), (-32, 0));
    }
}
