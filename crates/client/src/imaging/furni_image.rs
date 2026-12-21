use assets::furni::Ink;
use assets::gamedata::{Furnidata, Gamedata};
use proto::messages::StuffValues;
use render::{Blend, Quad, TexRect};
use room::furni::{FurniState, GuildData, Layer, Visualizer};

use crate::engine::assets::AssetStore;

const PREVIEW_SIZE: u16 = 64;
const PREVIEW_DIRECTION: i32 = 90;

#[derive(Debug, Clone, Copy)]
pub struct FurniLook<'a> {
    pub class: &'a str,
    pub state: i32,
    pub color: u16,
}

const POSTER_CLASS: &str = "poster";

pub fn item_class(furnidata: &Furnidata, wall: bool, type_id: i32, poster: &str) -> Option<String> {
    let kind = if wall { furnidata.wall(type_id) } else { furnidata.floor(type_id) }?;
    let class = kind.classname.to_string();
    Some(if class == POSTER_CLASS { class + poster } else { class })
}

#[derive(Debug, Clone, Copy)]
pub struct Wrapped {
    pub direction: i32,
    pub frames: (i32, i32),
    pub center: [f32; 2],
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

    pub fn oriented_guild(
        &mut self,
        assets: &mut AssetStore,
        gamedata: &Gamedata,
        look: FurniLook,
        direction: i32,
        values: Option<&StuffValues>,
        badge: Option<TexRect>,
        center: [f32; 2],
        out: &mut Vec<Quad>,
    ) {
        let state = FurniState::new(direction, look.state, look.color);
        self.render_with(assets, gamedata, look.class, &state, values, badge, center, out);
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
        self.render_with(assets, gamedata, class, state, None, None, center, out);
    }

    fn render_with(
        &mut self,
        assets: &mut AssetStore,
        gamedata: &Gamedata,
        class: &str,
        state: &FurniState,
        values: Option<&StuffValues>,
        badge: Option<TexRect>,
        center: [f32; 2],
        out: &mut Vec<Quad>,
    ) {
        let Some(content) = assets.furni(class, gamedata) else { return };
        let Some(sheet) = content.loaded.sheet else { return };
        self.layers.clear();
        self.visualizer.layers_with_guild(
            content.kind,
            &content.loaded.library,
            PREVIEW_SIZE,
            state,
            values,
            badge.map(|image| (image.w as u32, image.h as u32)),
            &mut self.layers,
        );
        self.layers.retain(|l| !l.shadow);
        self.layers.sort_by(|a, b| b.relative_depth.total_cmp(&a.relative_depth));
        let Some(origin) = self.centered(center) else { return };
        out.extend(self.layers.iter().filter_map(|l| layer_quad(sheet, badge, l, origin)));
    }

    pub fn icon(&mut self, assets: &mut AssetStore, gamedata: &Gamedata, class: &str, color: u16, center: [f32; 2], out: &mut Vec<Quad>) {
        self.icon_with(assets, gamedata, class, color, None, center, out);
    }

    pub fn icon_with(
        &mut self,
        assets: &mut AssetStore,
        gamedata: &Gamedata,
        class: &str,
        color: u16,
        guild: Option<&GuildData>,
        center: [f32; 2],
        out: &mut Vec<Quad>,
    ) {
        let Some(content) = assets.furni(class, gamedata) else { return };
        let Some(sheet) = content.loaded.sheet else { return };
        self.visualizer.icon_layers_with(content.kind, &content.loaded.library, color, guild, &mut self.layers);
        let Some(origin) = self.centered(center) else { return };
        out.extend(self.layers.iter().filter_map(|l| layer_quad(sheet, None, l, origin)));
    }
}
