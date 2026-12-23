use plugins::windows::Page;
use ui::window::{Roll, WindowId};

use crate::host::{CameraOrigin, Event, FriendListAction, MessengerAction, ProgressionItem, ToolbarIcon};
use crate::modules::game_chat::history::WINDOW;
use crate::modules::game_room::chooser::Kind;
use crate::session::notification::HelpRequest;

/// The links of the client that open a window. The first one of each page is the one that opens it.
const LINKS: &[(Page, &str)] = &[
    (Page::DailyTasks, "dailytasks/open"),
    (Page::RewardTrack, "reward_track/open/introduction"),
    (Page::Leaderboards, "badge_leaderboard/0/-1/0"),
    (Page::Calendar, "openView/calendar"),
    (Page::Earnings, "habboUI/open/vault"),
    (Page::Club, "habboUI/open/hccenter"),
    (Page::Collectibles, "collectibles/open"),
    (Page::Groups, "groups/open"),
    (Page::Forums, "groupforum/list/my"),
    (Page::Quests, "questengine/quests"),
    (Page::Achievements, "questengine/achievements"),
    (Page::LookEditor, "avatareditor/open"),
    (Page::Inventory, "inventory/open"),
    (Page::Catalog, "catalog/open"),
];

/// The event that opens a window of the client. Some of them close it when it is already open.
pub fn opening(page: Page) -> Option<Event> {
    Some(match page {
        Page::Settings => Event::ToggleSettings,
        Page::Inventory => Event::Toolbar(ToolbarIcon::Inventory),
        Page::Catalog => Event::Toolbar(ToolbarIcon::Catalogue),
        Page::Navigator => Event::Toolbar(ToolbarIcon::Navigator),
        Page::Friends => Event::FriendList(FriendListAction::Toggle),
        Page::Messages => Event::Messenger(MessengerAction::Toggle),
        Page::LookEditor => Event::OpenAvatarEditor,
        Page::Achievements => Event::Progression(ProgressionItem::Achievements),
        Page::Quests => Event::Progression(ProgressionItem::Quests),
        Page::Help => Event::Help(HelpRequest::Toggle),
        Page::Camera => Event::ToggleCamera(CameraOrigin::Toolbar),
        Page::ChatHistory => Event::ToggleChatHistory,
        Page::RoomInfo => Event::ToggleRoomInfo,
        Page::FloorEditor => Event::OpenFloorPlanEditor,
        Page::FurniList => Event::OpenChooser(Kind::Furni),
        Page::UserList => Event::OpenChooser(Kind::Users),
        Page::WiredMenu => Event::Toolbar(ToolbarIcon::WiredMenu),
        Page::SafetyBook => Event::Help(HelpRequest::SafetyBooklet),
        Page::RuleBook => Event::Help(HelpRequest::Way),
        _ => Event::ClientLink(LINKS.iter().find(|(linked, _)| *linked == page)?.1.to_owned()),
    })
}

pub fn reward_track(track: &str) -> Event {
    Event::ClientLink(format!("reward_track/open/{track}"))
}

fn linked(link: &str) -> Option<Page> {
    let is_same = |known: &str| match known.split('/').next() {
        Some(kind @ ("reward_track" | "badge_leaderboard" | "groupforum")) => link.split('/').next() == Some(kind),
        _ => link.strip_prefix(known).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')),
    };
    LINKS.iter().find(|(_, known)| is_same(known)).map(|(page, _)| *page)
}

/// Which window an event is about to open.
pub fn opened_by(event: &Event) -> Option<Page> {
    Some(match event {
        Event::ToggleSettings => Page::Settings,
        Event::Toolbar(ToolbarIcon::Inventory) => Page::Inventory,
        Event::Toolbar(ToolbarIcon::Catalogue)
        | Event::OpenCatalogPage(_)
        | Event::OpenCatalogPageById { .. }
        | Event::OpenCatalogOffer { .. } => Page::Catalog,
        Event::Toolbar(ToolbarIcon::Navigator)
        | Event::OpenNavigator { .. }
        | Event::NavigatorSearch { .. }
        | Event::NavigatorSearchFilter { .. } => Page::Navigator,
        Event::FriendList(FriendListAction::Toggle | FriendListAction::OpenSearch) => Page::Friends,
        Event::Messenger(MessengerAction::Toggle | MessengerAction::Start(_)) => Page::Messages,
        Event::OpenAvatarEditor | Event::OpenAvatarEffects => Page::LookEditor,
        Event::Progression(ProgressionItem::Achievements) | Event::ShowAchievements { .. } => Page::Achievements,
        Event::Progression(ProgressionItem::Quests) => Page::Quests,
        Event::Progression(ProgressionItem::DailyTasks) => Page::DailyTasks,
        Event::Progression(ProgressionItem::Leaderboards) => Page::Leaderboards,
        Event::Progression(ProgressionItem::Introduction) => Page::RewardTrack,
        Event::Toolbar(ToolbarIcon::WiredMenu) | Event::WiredMenu(_) => Page::WiredMenu,
        Event::Help(HelpRequest::SafetyBooklet) => Page::SafetyBook,
        Event::Help(HelpRequest::Way) => Page::RuleBook,
        Event::ClientLink(link) => return linked(link),
        Event::Help(HelpRequest::Toggle) => Page::Help,
        Event::ToggleCamera(_) | Event::Toolbar(ToolbarIcon::Camera) => Page::Camera,
        Event::ToggleChatHistory => Page::ChatHistory,
        Event::ToggleRoomInfo => Page::RoomInfo,
        Event::OpenFloorPlanEditor => Page::FloorEditor,
        Event::OpenChooser(Kind::Furni) => Page::FurniList,
        Event::OpenChooser(Kind::Users) => Page::UserList,
        _ => return None,
    })
}

/// The element that only the window of this page has.
fn mark(page: Page) -> &'static str {
    match page {
        Page::Settings => "settings_window",
        Page::Inventory => "inventoryBase",
        Page::Catalog => "catalog_main_container",
        Page::Navigator => "random_room_border",
        Page::Friends => "friendlist_window",
        Page::Messages => "habbicon_button",
        Page::LookEditor => "clothes_frame",
        Page::Achievements => "achievements_list",
        Page::Quests => "quest_list",
        Page::Help => "reports_status_bitmap",
        Page::Camera => "camera_crosshair",
        Page::ChatHistory => WINDOW,
        Page::RoomInfo => "public_space_details",
        Page::FloorEditor => "heightmap_border",
        Page::FurniList => "username_dropdown",
        Page::UserList => "type_dropdown",
        Page::DailyTasks => "dailytasks_frame",
        Page::RewardTrack => "cutout",
        Page::Leaderboards => "ranking_list",
        Page::Calendar => "calendar_itemlist",
        Page::Earnings => "VaultBase",
        Page::Club => "hc_center",
        Page::Collectibles => "CollectorHub",
        Page::Groups => "groups_window",
        Page::Forums => "shortcuts",
        Page::WiredMenu => "wiredmenu_frame",
        Page::SafetyBook => "safety_image",
        Page::RuleBook => "dove_image",
        _ => "",
    }
}

pub fn window_of(roll: &Roll, page: Page) -> Option<WindowId> {
    roll.find(mark(page))
}

/// The pages that are open, looked at again only when a window appears or goes away.
#[derive(Default)]
pub struct OpenPages {
    seen: u64,
    open: Vec<Page>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Turned {
    pub opened: Vec<Page>,
    pub closed: Vec<Page>,
}

impl OpenPages {
    pub fn follow(&mut self, roll: &Roll) -> Turned {
        if self.seen == roll.changes() {
            return Turned::default();
        }
        self.seen = roll.changes();
        let open: Vec<Page> = Page::ALL.iter().copied().filter(|&page| window_of(roll, page).is_some()).collect();
        let before = std::mem::replace(&mut self.open, open);
        Turned {
            opened: self.open.iter().copied().filter(|page| !before.contains(page)).collect(),
            closed: before.into_iter().filter(|page| !self.open.contains(page)).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_opens_and_is_known_by_what_opens_it() {
        for &page in Page::ALL {
            let event = opening(page).expect("an event");
            assert_eq!(opened_by(&event), Some(page));
            assert!(!mark(page).is_empty(), "{page:?} has no window");
        }
    }

    #[test]
    fn a_link_opens_its_window_with_whatever_follows() {
        let page = |link: &str| opened_by(&Event::ClientLink(link.into()));
        assert_eq!((page("inventory/open/badges"), page("groupforum/12/3")), (Some(Page::Inventory), Some(Page::Forums)));
        assert_eq!((page("groups/openly"), page("help/tour")), (None, None));
    }

    #[test]
    fn a_page_opens_and_closes_once() {
        let (mut roll, mut pages, id) = (Roll::default(), OpenPages::default(), WindowId::next());
        roll.note_named(id, "inventoryBase");
        assert_eq!(pages.follow(&roll), Turned { opened: vec![Page::Inventory], closed: Vec::new() });
        assert_eq!(pages.follow(&roll), Turned::default());
        roll.turn();
        roll.turn();
        assert_eq!(pages.follow(&roll), Turned { opened: Vec::new(), closed: vec![Page::Inventory] });
    }
}
