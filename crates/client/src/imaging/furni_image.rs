use std::borrow::Cow;

use assets::furni::{Ink, Visualization};
use assets::library::Library;
use assets::gamedata::{Furnidata, Gamedata, base_class};
use proto::messages::StuffValues;
use render::{Blend, Quad, TexRect};
use room::furni::{FurniState, GuildData, Layer, StillExtras, Visualizer};

use crate::engine::assets::AssetStore;

const PREVIEW_SIZE: u16 = 64;
const SMALL_SIZE: u16 = 32;
const PREVIEW_DIRECTION: i32 = 90;

#[derive(Debug, Clone, Copy)]
pub struct FurniLook<'a> {
    pub class: &'a str,
    pub state: i32,
    pub color: u16,
}

const POSTER_CLASS: &str = "poster";
const POST_IT: &str = "post.it";
const POST_IT_VD: &str = "post.it.vd";

pub fn item_class(furnidata: &Furnidata, wall: bool, type_id: i32, poster: &str) -> Option<String> {
    item_class_name(furnidata, wall, type_id, poster).map(Cow::into_owned)
}

pub fn item_class_name<'a>(furnidata: &'a Furnidata, wall: bool, type_id: i32, poster: &str) -> Option<Cow<'a, str>> {
    let kind = if wall { furnidata.wall(type_id) } else { furnidata.floor(type_id) }?;
    Some(match &*kind.classname {
        POSTER_CLASS => format!("{POSTER_CLASS}{poster}").into(),
        POST_IT if wall => "post_it".into(),
        POST_IT_VD if wall => "post_it_vd".into(),
        class => class.into(),
    })
}

#[derive(Debug, Clone, Copy)]
pub struct Wrapped {
    pub direction: i32,
    pub frames: (i32, i32),
    pub center: [f32; 2],
}

#[derive(Debug, Clone, Copy)]
pub struct Posed<'a> {
    pub look: FurniLook<'a>,
    pub direction: i32,
    pub values: Option<&'a StuffValues>,
    pub badge: Option<TexRect>,
}

#[derive(Debug, Clone, Copy)]
pub struct IconLook<'a> {
    pub class: &'a str,
    pub color: u16,
    pub guild: Option<&'a GuildData>,
    pub wrapping: Option<(i32, i32)>,
}

pub fn is_loaded(assets: &AssetStore, class: &str) -> bool {
    assets.peek(base_class(class)).is_some_and(|content| content.sheet.is_some())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconSource {
    Library,
    Loose(String),
}

fn is_gift(library: &Library) -> bool {
    library.furni.as_ref().is_some_and(|furni| matches!(furni.visualization, Visualization::GiftWrapped | Visualization::GiftWrappedFireworks))
}

fn is_blank(layer: &Layer) -> bool {
    layer.frame.w <= 1 && layer.frame.h <= 1
}

struct Dressed<'a> {
    class: &'a str,
    state: &'a FurniState,
    values: Option<&'a StuffValues>,
    badge: Option<TexRect>,
}

#[derive(Default)]
pub struct FurniImages {
    visualizer: Visualizer,
    layers: Vec<Layer>,
}

fn layer_quad(sheet: TexRect, image: Option<TexRect>, l: &Layer, origin: [f32; 2]) -> Option<Quad> {
    let sheet = if l.external { image? } else { sheet };
    let tex = sheet.sub(l.frame.x, l.frame.y, l.frame.w, l.frame.h)?;
    let quad = Quad::sprite(tex, origin[0] + l.x as f32, origin[1] + l.y as f32, l.frame.flip_h);
    Some(if l.ink == Ink::Add { quad.blend(Blend::Add).tint(0xFFFFFF, l.alpha) } else { quad.tint(l.color, l.alpha) })
}

pub fn thumbnail(assets: &mut AssetStore, gamedata: &Gamedata, class: &str, center: [f32; 2], out: &mut Vec<Quad>) {
    loose_icon(assets, gamedata, class, center, out);
}

fn loose_icon(
    assets: &mut AssetStore,
    gamedata: &Gamedata,
    class: &str,
    center: [f32; 2],
    out: &mut Vec<Quad>,
) -> Option<IconSource> {
    let url = gamedata.furni_icon_url(class, &assets.aliases)?;
    let image = assets.image(&url, || Some(url.clone()))?;
    let x = (center[0] - f32::from(image.w) / 2.0).floor();
    let y = (center[1] - f32::from(image.h) / 2.0).floor();
    out.push(Quad::sprite(image, x, y, false));
    Some(IconSource::Loose(url))
}

impl FurniImages {
    fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for l in &self.layers {
            (x0, y0) = (x0.min(l.x), y0.min(l.y));
            (x1, y1) = (x1.max(l.x + l.frame.w as i32), y1.max(l.y + l.frame.h as i32));
        }
        (!self.layers.is_empty()).then_some((x0, y0, x1, y1))
    }

    fn centered(&self, center: [f32; 2]) -> Option<[f32; 2]> {
        let (x0, y0, x1, y1) = self.bounds()?;
        Some([(center[0] - ((x0 + x1) / 2) as f32).round(), (center[1] - ((y0 + y1) / 2) as f32).round()])
    }

    fn box_centered(&mut self, center: [f32; 2]) -> Option<[f32; 2]> {
        self.layers.retain(|layer| !is_blank(layer));
        let [_, y] = self.centered(center)?;
        Some([center[0].round(), y])
    }

    pub fn preview(&mut self, assets: &mut AssetStore, gamedata: &Gamedata, look: FurniLook, center: [f32; 2], out: &mut Vec<Quad>) {
        let state = FurniState::new(PREVIEW_DIRECTION, look.state, look.color);
        self.render(assets, gamedata, look.class, &state, center, out);
    }

    pub fn preview_size(&self) -> Option<(i32, i32)> {
        self.bounds().map(|(x0, y0, x1, y1)| (x1 - x0, y1 - y0))
    }

    pub fn oriented(
        &mut self,
        assets: &mut AssetStore,
        gamedata: &Gamedata,
        look: FurniLook,
        direction: i32,
        center: [f32; 2],
        out: &mut Vec<Quad>,
    ) {
        let state = FurniState::new(direction, look.state, look.color);
        self.render(assets, gamedata, look.class, &state, center, out);
    }

    pub fn posed(&mut self, assets: &mut AssetStore, gamedata: &Gamedata, furni: Posed, center: [f32; 2], out: &mut Vec<Quad>) {
        let Posed { look, direction, values, badge } = furni;
        let state = FurniState::new(direction, look.state, look.color);
        self.render_dressed(assets, gamedata, Dressed { class: look.class, state: &state, values, badge }, center, out);
    }

    pub fn wrapped(&mut self, assets: &mut AssetStore, gamedata: &Gamedata, look: FurniLook, gift: Wrapped, out: &mut Vec<Quad>) {
        let mut state = FurniState::new(gift.direction, look.state, look.color);
        state.wrapping = Some(gift.frames);
        self.render(assets, gamedata, look.class, &state, gift.center, out);
    }

    fn render(
        &mut self,
        assets: &mut AssetStore,
        gamedata: &Gamedata,
        class: &str,
        state: &FurniState,
        center: [f32; 2],
        out: &mut Vec<Quad>,
    ) {
        self.render_dressed(assets, gamedata, Dressed { class, state, values: None, badge: None }, center, out);
    }

    fn still(&mut self, kind: &str, library: &Library, size: u16, state: &FurniState, extras: StillExtras) {
        self.layers.clear();
        self.visualizer.layers_with(kind, library, size, state, extras, &mut self.layers);
        self.layers.retain(|l| !l.shadow);
        self.layers.sort_by(|a, b| b.relative_depth.total_cmp(&a.relative_depth));
    }

    fn render_dressed(&mut self, assets: &mut AssetStore, gamedata: &Gamedata, furni: Dressed, center: [f32; 2], out: &mut Vec<Quad>) {
        let Dressed { class, state, values, badge } = furni;
        let Some(content) = assets.furni(class, gamedata) else { return };
        let Some(sheet) = content.loaded.sheet else { return };
        let extras = StillExtras { values, image: badge.map(|image| (image.w as u32, image.h as u32)) };
        self.still(content.kind, &content.loaded.library, PREVIEW_SIZE, state, extras);
        let Some(origin) = self.centered(center) else { return };
        out.extend(self.layers.iter().filter_map(|l| layer_quad(sheet, badge, l, origin)));
    }

    pub fn icon(&mut self, assets: &mut AssetStore, gamedata: &Gamedata, class: &str, color: u16, center: [f32; 2], out: &mut Vec<Quad>) {
        self.icon_of(assets, gamedata, IconLook { class, color, guild: None, wrapping: None }, center, out);
    }

    pub fn icon_of(
        &mut self,
        assets: &mut AssetStore,
        gamedata: &Gamedata,
        furni: IconLook,
        center: [f32; 2],
        out: &mut Vec<Quad>,
    ) -> Option<IconSource> {
        let IconLook { class, color, guild, wrapping } = furni;
        let content = assets.furni(class, gamedata)?;
        let Some(sheet) = content.loaded.sheet else { return loose_icon(assets, gamedata, class, center, out) };
        let origin = match wrapping.filter(|_| is_gift(&content.loaded.library)) {
            Some(frames) => {
                let state = FurniState { wrapping: Some(frames), ..FurniState::new(PREVIEW_DIRECTION, 0, color) };
                self.still(content.kind, &content.loaded.library, SMALL_SIZE, &state, StillExtras { values: None, image: None });
                self.box_centered(center)
            }
            None => {
                self.visualizer.icon_layers_with(content.kind, &content.loaded.library, color, guild, &mut self.layers);
                self.centered(center)
            }
        };
        let Some(origin) = origin else { return loose_icon(assets, gamedata, class, center, out) };
        out.extend(self.layers.iter().filter_map(|l| layer_quad(sheet, None, l, origin)));
        Some(IconSource::Library)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_items_use_the_class_of_their_content() {
        let furnidata = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":1,"classname":"chair*2"}]},
                "wallitemtypes":{"furnitype":[{"id":1,"classname":"post.it"},{"id":2,"classname":"post.it.vd"},{"id":3,"classname":"poster"}]}}"#,
        )
        .unwrap();
        let class = |wall: bool, id: i32, poster: &str| item_class(&furnidata, wall, id, poster);
        assert_eq!(class(false, 1, "5").as_deref(), Some("chair*2"));
        assert_eq!(class(true, 1, "").as_deref(), Some("post_it"));
        assert_eq!(class(true, 2, "").as_deref(), Some("post_it_vd"));
        assert_eq!(class(true, 3, "5").as_deref(), Some("poster5"));
        assert_eq!(class(true, 4, ""), None);
    }
}
