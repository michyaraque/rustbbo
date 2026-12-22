use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use avatar::kind;
use render::{Quad, TexRect};

use crate::host::{Boot, State};
use crate::imaging::image_box;
use crate::imaging::portrait::{Crop, Faces};

const SHIRT: avatar::kind::PartKind = kind!("ch");
const COAT: avatar::kind::PartKind = kind!("cc");
const FIRST_TEAM_SHIRT: u32 = 20000;
const SECOND_TEAM_SHIRT: u32 = 20001;
const SHIRT_COLOR: u32 = 1;
const SECOND_TEAM: i32 = 2;
const HEAD_DIRECTION: u8 = 2;
const HALF: i32 = 2;
const STARS: i32 = 10;
const MAXIMUM_LEVEL: i32 = 30;
const STAR_STEP: i32 = 15;
const EMPTY_STAR: &str = "star_empty";
const FILLED_STARS: [&str; 3] = ["star_filled_bronze", "star_filled_silver", "star_filled_gold"];

pub fn team_outfit(figure: &str, team: i32) -> Vec<FigureEntry> {
    let set = if team == SECOND_TEAM { SECOND_TEAM_SHIRT } else { FIRST_TEAM_SHIRT };
    let shirt = FigureEntry { kind: SHIRT, set, colors: vec![SHIRT_COLOR] };
    let mut entries = parse_figure(figure);
    entries.retain(|entry| entry.kind != COAT);
    match entries.iter_mut().find(|entry| entry.kind == SHIRT) {
        Some(worn) => *worn = shirt,
        None => entries.push(shirt),
    }
    entries
}

pub fn facing(team: i32) -> u8 {
    if team == SECOND_TEAM { 4 } else { 2 }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Image {
    Head(Vec<FigureEntry>),
    Player { outfit: Vec<FigureEntry>, direction: u8 },
    Skill { level: i32, team: i32 },
}

struct Slot {
    name: Box<str>,
    image: Image,
    area: (i32, i32),
    quads: Vec<Quad>,
    composed: Option<TexRect>,
    settled: Option<u64>,
}

#[derive(Default)]
pub struct Slots {
    composer: Composer,
    entries: Vec<Slot>,
}

impl Slots {
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn add(&mut self, name: impl Into<Box<str>>, area: (i32, i32), image: Image) {
        self.entries.push(Slot { name: name.into(), image, area, quads: Vec::new(), composed: None, settled: None });
    }

    pub fn update(&mut self, state: &mut State) {
        let Some(boot) = state.boot.clone() else { return };
        for slot in &mut self.entries {
            slot.update(&mut self.composer, state, &boot);
        }
    }

    pub fn first(&self) -> &[Quad] {
        self.entries.first().map_or(&[], |slot| slot.quads.as_slice())
    }

    pub fn bitmaps(&self) -> Vec<(&str, &[Quad])> {
        self.entries.iter().map(|slot| (&*slot.name, slot.quads.as_slice())).collect()
    }
}

impl Slot {
    fn update(&mut self, composer: &mut Composer, state: &mut State, boot: &Boot) {
        let epoch = state.assets.epoch();
        if self.settled == Some(epoch) && self.composed.is_none_or(|image| state.compositions.hold(image)) {
            return;
        }
        let is_complete = match &self.image {
            Image::Head(figure) => {
                let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
                let portrait = Portrait { scale: Scale::Large, dir: HEAD_DIRECTION, head_only: true };
                faces.at_origin(composer, figure, portrait, &mut self.quads);
                faces.pin(composer, figure)
            }
            Image::Player { outfit, direction } => {
                let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
                let portrait = Portrait { scale: Scale::Large, dir: *direction, head_only: false };
                faces.canvas(composer, outfit, portrait, &mut self.quads);
                let crop = image_box::extent(&self.quads).map(halved);
                let image = crop.and_then(|crop| faces.avatar_image(composer, &mut state.compositions, outfit, portrait, true, Some(crop)));
                self.composed = image.filter(|image| image.page != crate::engine::compose::PENDING_PAGE);
                self.quads.clear();
                self.quads.extend(image.map(|image| Quad::sprite(image, 0.0, 0.0, false)));
                faces.pin(composer, outfit) && self.composed.is_some()
            }
            &Image::Skill { level, team } => {
                self.quads.clear();
                draw_stars(state, boot, level, team, &mut self.quads)
            }
        };
        if !matches!(self.image, Image::Skill { .. }) {
            image_box::centre(&mut self.quads, self.area);
        }
        self.settled = (is_complete && !self.quads.is_empty()).then(|| state.assets.epoch());
    }
}

fn halved([left, top, right, bottom]: [f32; 4]) -> Crop {
    let (x, y) = ((left as i32).div_euclid(HALF), (top as i32).div_euclid(HALF));
    let (right, bottom) = ((right as i32 + HALF - 1).div_euclid(HALF), (bottom as i32 + HALF - 1).div_euclid(HALF));
    Crop { x, y, width: right - x, height: bottom - y }
}

fn star(level: i32, index: i32) -> &'static str {
    let level = level.min(MAXIMUM_LEVEL);
    if level <= 0 {
        return EMPTY_STAR;
    }
    let (tier, filled) = ((level - 1) / STARS, (level - 1) % STARS + 1);
    if index < filled { FILLED_STARS[tier as usize] } else { EMPTY_STAR }
}

fn draw_stars(state: &mut State, boot: &Boot, level: i32, team: i32, out: &mut Vec<Quad>) -> bool {
    let mut is_complete = true;
    for index in 0..STARS {
        let asset = star(level, index);
        let position = if team == SECOND_TEAM { STARS - 1 - index } else { index };
        match state.assets.peek_image(asset) {
            Some(image) => out.push(Quad::sprite(image, (position * STAR_STEP) as f32, 0.0, false)),
            None => {
                is_complete = false;
                state.assets.request_image(asset, || boot.content.ui.url(asset));
            }
        }
    }
    is_complete
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teams_wear_their_own_shirt_and_no_coat() {
        let outfit = team_outfit("hr-100-42.ch-210-66.cc-300-10.lg-270-82", 2);
        let sets: Vec<_> = outfit.iter().map(|entry| (entry.kind.to_string(), entry.set)).collect();
        assert_eq!(sets, [("hr".into(), 100), ("ch".into(), SECOND_TEAM_SHIRT), ("lg".into(), 270)]);
        assert_eq!(team_outfit("hr-100-42", 3).last().map(|entry| entry.set), Some(FIRST_TEAM_SHIRT));
    }

    #[test]
    fn stars_fill_by_tens_and_change_their_metal() {
        assert_eq!((star(0, 0), star(3, 2), star(3, 3)), (EMPTY_STAR, "star_filled_bronze", EMPTY_STAR));
        assert_eq!((star(10, 9), star(11, 0), star(11, 1)), ("star_filled_bronze", "star_filled_silver", EMPTY_STAR));
        assert_eq!((star(21, 0), star(99, 9)), ("star_filled_gold", "star_filled_gold"));
    }

    #[test]
    fn halved_images_cover_odd_edges() {
        assert_eq!(halved([3.0, 5.0, 10.0, 12.0]), Crop { x: 1, y: 2, width: 4, height: 4 });
    }
}
