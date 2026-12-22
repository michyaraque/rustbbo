mod bundle;
pub mod club;
pub mod dates;
pub mod deferred;
mod feature_layouts;
mod figures;
mod fonts;
pub mod furni_dialogs;
mod game;
pub mod help;
mod includes;
mod interface;
pub mod laps;
pub mod layouts;
mod loading;
pub mod localization;
pub mod pet_names;
pub mod pets;
mod sprites;

use assets::fetch::Http;
use assets::gamedata::Gamedata;
use assets::products::Products;
use game::GameContent;
use platform::task;
use room::materials::{RoomAssets, RoomMaterials};

pub use crate::chat::skins::{BubbleSkin, ChatSkins, StyleFlags};
use crate::views::{Library, ViewLayouts};
pub use bundle::Bundle;
pub use feature_layouts::{
    AchievementLayouts, CATALOG_PAGE_LAYOUTS, CatalogLayouts, DoorbellLayouts, FriendListLayouts, GroupLayouts, MessengerLayouts,
    QuestLayouts, RoomToolsLayouts, WiredStyleLayouts, WiredUiLayouts,
};
pub use figures::AvatarContent;
pub use fonts::{load_deferred_font, load_fonts};
pub use includes::Include;
pub use interface::{LayoutSource, Skinning, UiContent};
pub use sprites::{Sprite, Sprites};

pub const DEFAULT_CLIENT_ASSETS: &str = "https://images.habbo.com/habbo-clients/classic-js/prod/147_classic-js-0922c19fdb53/generated";
const GROUPS_BUNDLE: &str = "groups-com";
const LOADERS: usize = 8;

pub struct ClientContent {
    pub room: Bundle,
    pub materials: RoomMaterials,
    pub room_assets: RoomAssets,
    pub avatar: AvatarContent,
    pub chat: ChatSkins,
    pub ui: UiContent,
    pub includes: Vec<Include>,
    pub sound: Bundle,
    pub products: Products,
}

impl ClientContent {
    pub async fn load(http: &Http, root: &str, gamedata: &Gamedata, views: &Library) -> Result<Self, String> {
        let interface = async || {
            let source = ViewLayouts { library: views, shared: crate::views::components(), texts: &gamedata.texts };
            UiContent::load(http, root, &gamedata.variables, &source).await
        };
        let (ui, game) = task::both(interface, async || GameContent::load(http, root, gamedata).await).await;
        let GameContent { room, materials, room_assets, avatar, chat, includes, sound, products } = game?;
        Ok(Self { room, materials, room_assets, avatar, chat, ui: ui?, includes, sound, products })
    }
}
