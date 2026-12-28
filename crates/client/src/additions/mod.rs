mod icons;
mod menu;
mod pictures;
mod stand;
mod views;

pub use self::icons::{ToolbarAddition, ToolbarAdditions};
pub use self::menu::{FriendMenu, MenuAdditions, MenuOwner, menu_label};
pub use self::pictures::{FLOOR_EDITOR_ICON, PLUGINS_BUTTON_ICON, PLUGINS_ICON, adopt_pictures};
pub use self::stand::{ShownProfile, Stand, StandRoom};
pub use self::views::{AddedTab, AddedTabs, Bitmap, touched};

pub const PLUGINS_LINK: &str = "plugins/open";
pub const CATALOGUE_LINK: &str = "plugins/catalogue";

#[derive(Default)]
pub struct Additions {
    pub toolbar: ToolbarAdditions,
    pub menu: MenuAdditions,
    pub friend_menu: MenuAdditions,
    pub settings: AddedTabs,
    pub stand: StandRoom,
    pub profile: Option<ShownProfile>,
    pub bar: ui::window::Look,
    pub is_for_developers: bool,
    pub plugins_title: Option<&'static str>,
    pub is_without_floor_editor: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdditionUse {
    Icon(u32),
    MenuChanged(MenuOwner),
    MenuEntry(usize),
    FriendMenuAsked(FriendMenu),
    FriendEntry(usize),
    TabTurned,
    Pressed { name: String, at: ui::skin::Rect, x: i32 },
    Clicked { name: String, at: ui::skin::Rect },
}
