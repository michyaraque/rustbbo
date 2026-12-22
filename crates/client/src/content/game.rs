use assets::fetch::Http;
use assets::gamedata::Gamedata;
use assets::products::Products;
use room::materials::{RoomAssets, RoomMaterials};

use super::bundle::Bundle;
use super::figures::AvatarContent;
use super::includes::Include;
use super::laps::Laps;
use crate::chat::skins::ChatSkins;

const INCLUDES: [&str; 2] = ["TileCursor", "SelectionArrow"];
const PRODUCT_DATA: &str = "productdata";

pub(super) struct GameContent {
    pub(super) room: Bundle,
    pub(super) materials: RoomMaterials,
    pub(super) room_assets: RoomAssets,
    pub(super) avatar: AvatarContent,
    pub(super) chat: ChatSkins,
    pub(super) includes: Vec<Include>,
    pub(super) sound: Bundle,
    pub(super) products: Products,
}

impl GameContent {
    pub(super) async fn load(http: &Http, root: &str, gamedata: &Gamedata) -> Result<Self, String> {
        let mut laps = Laps::start();
        let room = Bundle::load(http, root, "room-content").await?;
        let materials = RoomMaterials::parse(&room.text(http, "room_visualization").await?).map_err(|e| e.to_string())?;
        let room_assets = RoomAssets::parse(&room.text(http, "room_assets").await?).map_err(|e| e.to_string())?;
        laps.lap("room content");
        let avatar = AvatarContent::load(http, root, gamedata).await?;
        laps.lap("avatar content");
        let chat = ChatSkins::load(http, root).await?;
        let mut includes = Vec::with_capacity(INCLUDES.len());
        for name in INCLUDES {
            match Include::load(http, root, name).await {
                Ok(include) => includes.push(include),
                Err(e) => log::warn!("{name}: {e}"),
            }
        }
        let sound = Bundle::load(http, root, crate::modules::game_sound::generic::BUNDLE).await?;
        let products = load_products(http, gamedata).await;
        laps.lap("chat skins, sounds and products");
        Ok(Self { room, materials, room_assets, avatar, chat, includes, sound, products })
    }
}

async fn load_products(http: &Http, gamedata: &Gamedata) -> Products {
    let Some(url) = gamedata.resources.get(PRODUCT_DATA) else { return Products::default() };
    let parsed = http.get(url).await.map_err(|e| e.to_string()).and_then(|json| Products::parse(&json).map_err(|e| e.to_string()));
    parsed.unwrap_or_else(|e| {
        log::warn!("product data: {e}");
        Products::default()
    })
}
