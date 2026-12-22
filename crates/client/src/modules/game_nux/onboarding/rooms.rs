use render::{DrawList, Quad};
use ui::desktop::Pointer;
use ui::skin::Rect;

use super::Target;
use super::art::{BALLOON, ROOM_CHOSEN};
use super::green::GreenButton;
use super::ink::{self, BODY, WHITE};
use super::pad::Pad;
use crate::engine::assets::AssetStore;
use crate::engine::text::{FontFace, Style, TextCache};
use crate::host::State;
use crate::windows::slices::NineSplit;

const TYPES: &str = "new.user.flow.roomTypes";
const DEFAULT_TYPES: &str = "10,11,12";
const PICTURES: &str = "https://images.habbo.com/c_images/nux/nux_room_";
const PICTURE_SUFFIX: &str = "_round.png";
const TITLE_STYLE: Style = ink::heading(24, BODY);
const TITLE_AT: (f32, f32) = (25.0, -70.0);
const TITLE_WIDTH: f32 = 500.0;
const GAP: f32 = 30.0;
const STRIDE: f32 = 280.0;
const TOP: f32 = 10.0;
const PANEL_SLICES: NineSplit = NineSplit { widths: [5, 4, 5], heights: [11, 1, 5] };
const PANEL_COLOR: u32 = 995_918;
const PANEL_SIZE: (f32, f32) = (640.0, 100.0);
const PANEL_GAP: f32 = 20.0;
const NAME_STYLE: Style = Style::new(FontFace::Ubuntu, 20, WHITE);
const NAME_GAP: f32 = 30.0;
const DESCRIPTION_STYLE: Style = Style::new(FontFace::Ubuntu, 18, BODY);
const DESCRIPTION_GAP: f32 = 55.0;
const TEXT_LEFT: f32 = 50.0;
const TEXT_WIDTH: f32 = 260.0;
const BUTTON_AT: (f32, f32) = (725.0, 360.0);

struct Room {
    kind: String,
    picture: String,
    name: String,
    description: String,
}

pub struct Rooms {
    rooms: Vec<Room>,
    title: String,
    select: GreenButton,
    chosen: usize,
    arrived: bool,
}

fn left(index: usize) -> f32 {
    (index + 1) as f32 * GAP + index as f32 * STRIDE
}

impl Rooms {
    pub fn new(state: &State) -> Self {
        let types = state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(TYPES)).filter(|types| !types.is_empty());
        let room = |kind: &str| Room {
            kind: kind.to_owned(),
            picture: format!("{PICTURES}{kind}{PICTURE_SUFFIX}"),
            name: ink::text(state, &format!("room.name.{kind}"), &format!("Room {kind}")),
            description: ink::text(state, &format!("room.description.{kind}"), "\nTwo-line description"),
        };
        let fallback = "Choose your first room. This room gets you started. You can create more free rooms later, if you like.";
        Self {
            rooms: types.as_deref().unwrap_or(DEFAULT_TYPES).split(',').map(room).collect(),
            title: ink::text(state, "onboarding.room.information", fallback),
            select: GreenButton::new(ink::text(state, "room.select", "Select")),
            chosen: 0,
            arrived: false,
        }
    }

    pub fn request(&mut self, assets: &mut AssetStore) -> bool {
        if self.arrived {
            return false;
        }
        let mut ready = true;
        for room in &self.rooms {
            ready &= assets.image(&room.picture, || Some(room.picture.clone())).is_some() || assets.is_failed(&room.picture);
        }
        self.arrived = ready;
        ready
    }

    pub fn choose(&mut self, index: usize) {
        self.chosen = index;
    }

    pub fn chosen(&self) -> Option<&str> {
        self.rooms.get(self.chosen).map(|room| room.kind.as_str())
    }

    fn size(&self, assets: &AssetStore, index: usize) -> (f32, f32) {
        let picture = self.rooms.get(index).and_then(|room| assets.peek_image(&room.picture));
        picture.map_or((STRIDE, STRIDE), |tex| (f32::from(tex.w), f32::from(tex.h)))
    }

    fn bottom(&self, assets: &AssetStore) -> f32 {
        TOP + self.size(assets, self.rooms.len().saturating_sub(1)).1
    }

    pub fn width(&self, assets: &AssetStore, cache: &mut TextCache) -> f32 {
        if !self.arrived {
            return 0.0;
        }
        let pictures = (0..self.rooms.len()).map(|index| left(index) + self.size(assets, index).0);
        let description = self.rooms.get(self.chosen).map_or(0.0, |room| ink::field_width(cache, DESCRIPTION_STYLE, &room.description));
        let button = BUTTON_AT.0 + self.select.width(cache);
        let fixed = [TITLE_AT.0 + TITLE_WIDTH, GAP + PANEL_SIZE.0, TEXT_LEFT + description, button];
        pictures.chain(fixed).fold(0.0, f32::max) - TITLE_AT.0
    }

    pub fn draw(&self, out: &mut DrawList, cache: &mut TextCache, assets: &AssetStore, (x, y): (f32, f32), pad: &mut Pad<Target>) {
        if !self.arrived {
            return;
        }
        ink::wrapped(cache, out, TITLE_STYLE, &self.title, (x + TITLE_AT.0, y + TITLE_AT.1), TITLE_WIDTH);
        for (index, room) in self.rooms.iter().enumerate() {
            let at = (x + left(index), y + TOP);
            let size = self.size(assets, index);
            match assets.peek_image(&room.picture) {
                Some(tex) => out.push(Quad::sprite(tex, at.0, at.1, false)),
                None => ink::wrapped(cache, out, NAME_STYLE, &room.name, (at.0, at.1 + (size.1 / 2.0).trunc()), size.0),
            }
            pad.place(Rect::new(at.0 as i32, at.1 as i32, size.0 as i32, size.1 as i32), Target::Room(index), Pointer::Arrow);
        }
        let bottom = y + self.bottom(assets);
        let start = out.quads.len();
        if let Some(tex) = BALLOON.texture(assets) {
            PANEL_SLICES.draw(out, tex, x + GAP, bottom + PANEL_GAP, PANEL_SIZE.0, PANEL_SIZE.1);
        }
        out.quads[start..].iter_mut().for_each(|quad| *quad = quad.tint(PANEL_COLOR, u8::MAX));
        if let Some(room) = self.rooms.get(self.chosen) {
            ink::line(cache, out, DESCRIPTION_STYLE, &room.description, (x + TEXT_LEFT, bottom + DESCRIPTION_GAP));
            ink::wrapped(cache, out, NAME_STYLE, &room.name, (x + TEXT_LEFT, bottom + NAME_GAP), TEXT_WIDTH);
        }
        if let Some(tex) = ROOM_CHOSEN.texture(assets) {
            let height = self.size(assets, self.chosen).1;
            ink::picture(out, Some(tex), (x + left(self.chosen), y + TOP + height - f32::from(tex.h)), u8::MAX);
        }
        self.select.draw(out, cache, assets, (x + BUTTON_AT.0, y + BUTTON_AT.1), (Target::Select, pad));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_stand_side_by_side() {
        assert_eq!([left(0), left(1), left(2)], [30.0, 340.0, 650.0]);
    }
}
