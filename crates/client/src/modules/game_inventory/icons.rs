use ahash::AHashMap;
use assets::gamedata::{Gamedata, base_class, color_index};
use proto::messages::{InventoryItem, TradeItem};
use render::Quad;
use room::furni::{GuildData, gift};

use super::ICON_CENTER;
use crate::host::Ctx;
use crate::imaging::furni_image::{FurniImages, IconLook};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IconKey {
    type_id: i32,
    wall: bool,
    guild: GuildData,
    extra: i32,
}

impl IconKey {
    pub fn plain(type_id: i32, wall: bool) -> Self {
        Self { type_id, wall, guild: GuildData::default(), extra: 0 }
    }

    pub fn of(item: &InventoryItem) -> Self {
        Self { type_id: item.type_id, wall: item.wall, guild: GuildData::from_values(&item.data.values), extra: item.extra }
    }

    pub fn offered(item: &TradeItem) -> Self {
        Self { type_id: item.type_id, wall: item.wall, guild: GuildData::from_values(&item.data.values), extra: item.extra }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Kept,
    Drawn,
    Pending,
}

#[derive(Default)]
pub struct ItemIcons(AHashMap<IconKey, Vec<Quad>>);

impl ItemIcons {
    pub fn get(&self, key: &IconKey) -> Option<&[Quad]> {
        self.0.get(key).map(Vec::as_slice)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn retain(&mut self, wanted: impl Fn(&IconKey) -> bool) {
        self.0.retain(|key, _| wanted(key));
    }

    pub fn load(&mut self, ctx: &mut Ctx, gamedata: &Gamedata, images: &mut FurniImages, key: &IconKey) -> Progress {
        let kind = if key.wall { gamedata.furnidata.wall(key.type_id) } else { gamedata.furnidata.floor(key.type_id) };
        let Some(kind) = kind else { return Progress::Pending };
        let library = base_class(&kind.classname);
        if self.0.contains_key(key) {
            if ctx.state.assets.pin(library) {
                return Progress::Kept;
            }
            self.0.remove(key);
        }
        crate::imaging::group_badge::ensure(ctx, &key.guild.badge);
        let look = IconLook {
            class: &kind.classname,
            color: color_index(&kind.classname),
            guild: Some(&key.guild),
            wrapping: Some(gift::wrapping(key.extra)),
        };
        let mut quads = Vec::new();
        images.icon_of(&mut ctx.state.assets, gamedata, look, ICON_CENTER, &mut quads);
        let loaded = ctx.state.assets.peek(library).is_some_and(|content| content.sheet.is_some());
        if quads.is_empty() && !loaded {
            return Progress::Pending;
        }
        self.0.insert(key.clone(), quads);
        Progress::Drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presents_of_one_kind_keep_an_icon_per_wrapping() {
        let present = |extra: i32| InventoryItem { type_id: 7, extra, ..InventoryItem::default() };
        assert_eq!(IconKey::of(&present(8010)), IconKey::of(&present(8010)));
        assert_ne!(IconKey::of(&present(8010)), IconKey::of(&present(3007)));
        assert_eq!(IconKey::of(&present(0)), IconKey::plain(7, false));
    }
}
