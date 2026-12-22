use ahash::AHashMap;
use assets::gamedata::{Gamedata, base_class, color_index};
use proto::messages::{InventoryItem, StuffData, TradeItem};
use render::{Quad, TexRect};
use room::furni::{GuildData, gift};

use super::ICON_CENTER;
use super::model::POSTER;
use crate::host::Ctx;
use crate::imaging::furni_image::{FurniImages, IconLook, IconSource, item_class_name};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IconKey {
    type_id: i32,
    wall: bool,
    guild: GuildData,
    extra: i32,
    poster: Box<str>,
}

fn poster(category: i32, data: &StuffData) -> Box<str> {
    if category == POSTER { data.state.as_str().into() } else { Box::default() }
}

impl IconKey {
    pub fn guild(&self) -> &GuildData {
        &self.guild
    }

    pub fn plain(type_id: i32, wall: bool) -> Self {
        Self { type_id, wall, guild: GuildData::default(), extra: 0, poster: Box::default() }
    }

    pub fn of(item: &InventoryItem) -> Self {
        Self {
            type_id: item.type_id,
            wall: item.wall,
            guild: GuildData::from_values(&item.data.values),
            extra: item.extra,
            poster: poster(item.category, &item.data),
        }
    }

    pub fn offered(item: &TradeItem) -> Self {
        Self {
            type_id: item.type_id,
            wall: item.wall,
            guild: GuildData::from_values(&item.data.values),
            extra: item.extra,
            poster: poster(item.category, &item.data),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconSlot {
    pub name: String,
    pub key: IconKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Kept,
    Drawn,
    Pending,
}

struct Icon {
    quads: Vec<Quad>,
    source: IconSource,
    sheet: TexRect,
}

#[derive(Default)]
pub struct ItemIcons(AHashMap<IconKey, Icon>);

fn sheet_of(ctx: &Ctx, source: &IconSource, library: &str) -> Option<TexRect> {
    match source {
        IconSource::Library => ctx.state.assets.peek(library)?.sheet,
        IconSource::Loose(url) => ctx.state.assets.peek_image(url),
    }
}

impl ItemIcons {
    pub fn get(&self, key: &IconKey) -> Option<&[Quad]> {
        self.0.get(key).map(|icon| icon.quads.as_slice())
    }

    pub fn retain(&mut self, wanted: impl Fn(&IconKey) -> bool) {
        self.0.retain(|key, _| wanted(key));
    }

    pub fn load(&mut self, ctx: &mut Ctx, gamedata: &Gamedata, images: &mut FurniImages, key: &IconKey) -> Progress {
        let Some(class) = item_class_name(&gamedata.furnidata, key.wall, key.type_id, &key.poster) else { return Progress::Pending };
        let library = base_class(&class);
        if let Some(icon) = self.0.get(key) {
            if sheet_of(ctx, &icon.source, library) == Some(icon.sheet) {
                return Progress::Kept;
            }
            self.0.remove(key);
        }
        crate::imaging::group_badge::ensure(ctx, &key.guild.badge);
        let look = IconLook {
            class: &class,
            color: color_index(&class),
            guild: Some(&key.guild),
            wrapping: Some(gift::wrapping(key.extra)),
        };
        let mut quads = Vec::new();
        let source = images.icon_of(&mut ctx.state.assets, gamedata, look, ICON_CENTER, &mut quads);
        let Some((source, sheet)) = source.and_then(|source| sheet_of(ctx, &source, library).map(|sheet| (source, sheet))) else {
            return Progress::Pending;
        };
        self.0.insert(key.clone(), Icon { quads, source, sheet });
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

    #[test]
    fn posters_of_one_kind_keep_an_icon_per_picture() {
        let item = |category: i32, state: &str| InventoryItem {
            type_id: 7,
            category,
            data: StuffData { state: state.into(), ..StuffData::default() },
            ..InventoryItem::default()
        };
        assert_ne!(IconKey::of(&item(POSTER, "500")), IconKey::of(&item(POSTER, "501")));
        assert_eq!(IconKey::of(&item(1, "0")), IconKey::of(&item(1, "1")), "the state of other furni does not change their icon");
    }
}
