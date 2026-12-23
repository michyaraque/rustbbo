mod icons;
mod menu;
mod pictures;
mod views;

pub use self::icons::{ToolbarAddition, ToolbarAdditions};
pub use self::menu::{FriendMenu, MenuAdditions, MenuOwner, menu_label};
pub use self::pictures::{PLUGINS_BUTTON_ICON, PLUGINS_ICON, adopt_pictures};
pub use self::views::{AddedTab, AddedTabs, Bitmap, touched};

/// Opens the window of the plugins.
pub const PLUGINS_LINK: &str = "plugins/open";
/// Opens the catalogue of what a plugin can name.
pub const CATALOGUE_LINK: &str = "plugins/catalogue";

/// What the client shows besides its own icons, menu entries and pages and how its bars are painted.
#[derive(Default)]
pub struct Additions {
    pub toolbar: ToolbarAdditions,
    pub menu: MenuAdditions,
    pub friend_menu: MenuAdditions,
    pub settings: AddedTabs,
    pub bar: ui::window::Look,
    /// Whether what is only for those who write plugins is shown.
    pub is_for_developers: bool,
    /// How the plugins are called, where there are plugins.
    pub plugins_title: Option<&'static str>,
}

/// What the user did with something added.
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
