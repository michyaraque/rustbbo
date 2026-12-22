use avatar::figure::FigureData;
use render::{Blend, DrawList, Quad};
use ui::desktop::Pointer;
use ui::skin::Rect;

use super::Target;
use super::art::{BOY, CHIP, CHIP_FRAMES, DICE, GIRL, GLOW, Picture, ROUND, ROUND_EDITED, ROUND_OVER, ROUND_PRESSED};
use super::clouds::Clouds;
use super::green::GreenButton;
use super::ink::{self, BODY, WHITE};
use super::look::{COLOR_COLUMNS, Gender, Look, Mark, Swatch, Thumb};
use super::pad::{Pad, Touch};
use super::portraits::Portraits;
use crate::engine::assets::AssetStore;
use crate::engine::text::{FontFace, Style, TextCache};
use crate::host::State;

const LEFT: f32 = 35.0;
const NAME_AREA: (f32, f32) = (535.0, 400.0);
const NAME_AREA_OFFSET: f32 = 125.0;
const FIGURE_AT: (f32, f32) = (750.0, 90.0);
pub const HALO_AT: (f32, f32) = (785.0, 290.0);
const GLOW_AT: (f32, f32) = (695.0, 90.0);
const TITLE_STYLE: Style = ink::heading(24, BODY);
const TITLE_WIDTH: f32 = 300.0;
const TITLES: [(&str, &str, f32); 3] = [
    ("onboarding.your.looks", "Choose looks", 35.0),
    ("onboarding.your.colour", "Choose colour", 370.0),
    ("onboarding.this.is.your.habbo", "This is your Habbo", 650.0),
];
const TITLE_TOP: f32 = 5.0;
const HINT_STYLE: Style = Style::new(FontFace::UbuntuBold, 12, WHITE);
const HINT_AT: (f32, f32) = (715.0, 380.0);
const HINT_WIDTH: f32 = 300.0;
const GENDERS_AT: (f32, f32) = (NAME_AREA.0 + 120.0, 105.0);
const GENDER_STYLE: Style = Style::new(FontFace::UbuntuBoldItalic, 20, 15_201_722);
const GENDER_ALPHA: u8 = 179;
const UNSELECTED_COLOR: u32 = 8_231_575;
const UNSELECTED_ALPHA: u8 = 153;
const MARK_ALPHA: u8 = 204;
const MARK_GAP: f32 = 6.0;
const GENDER_GAP: f32 = 60.0;
const DICE_GAP: f32 = 30.0;
const DICE_TOP: f32 = -10.0;
const DICE_SIZE: (i32, i32) = (50, 52);
const SAVE_TOP: f32 = 435.0;
const SAVE_SHIFT: f32 = 20.0;
const GRID_AT: (f32, f32) = (40.0, 50.0);
const THUMB_SIZE: (i32, i32) = (50, 53);
const THUMB_STRIDE: (f32, f32) = (60.0, 63.0);
const CHIPS_AT: (f32, f32) = (375.0, 50.0);
const CHIP_SIZE: (i32, i32) = (44, 46);
const CHIP_STRIDE: (f32, f32) = (52.0, 63.0);

pub struct Editor {
    look: Look,
    portraits: Portraits,
    clouds: Option<Clouds>,
    save: GreenButton,
    pub save_visible: bool,
    titles: [String; 3],
    hint: String,
    genders: [String; 2],
}

struct GenderRow {
    girl: f32,
    dice: f32,
}

fn data(state: &State) -> Option<&FigureData> {
    state.boot.as_ref().map(|boot| &boot.content.avatar.figure)
}

impl Editor {
    pub fn new(state: &State) -> Option<Self> {
        let mut editor = Self {
            look: Look::new(data(state)?),
            portraits: Portraits::default(),
            clouds: None,
            save: GreenButton::new(ink::text(state, "onboarding.button.ready", "I'm ready")),
            save_visible: true,
            titles: TITLES.map(|(key, fallback, _)| ink::text(state, key, fallback)),
            hint: ink::text(state, "onboarding.cant.decide", "Can't decide? Don't worry, you can change your clothes later!"),
            genders: [ink::text(state, "gender.male", "Male"), ink::text(state, "gender.female", "Female")],
        };
        editor.randomize(state);
        Some(editor)
    }

    pub fn look(&self) -> &Look {
        &self.look
    }

    pub fn randomize(&mut self, state: &State) {
        let Some(data) = data(state) else { return };
        self.look.randomize(data, super::random());
        self.portraits.dress(&self.look, data);
        self.clouds = Some(Clouds::start(super::random()));
    }

    pub fn choose(&mut self, state: &State, gender: Gender) {
        if self.look.gender != gender {
            self.look.gender = gender;
            self.randomize(state);
        }
    }

    pub fn pick(&mut self, state: &State, thumb: Thumb) {
        self.look.pick(thumb);
        if let Some(data) = data(state) {
            self.portraits.dress(&self.look, data);
        }
    }

    pub fn paint(&mut self, state: &State, index: usize) {
        let (Some(swatch), Some(data)) = (self.look.shown_swatches().get(index).copied(), data(state)) else { return };
        self.look.paint(data, swatch);
        self.portraits.dress(&self.look, data);
    }

    pub fn advance(&mut self, dt: f64) {
        if let Some(clouds) = self.clouds.as_mut() {
            clouds.advance(dt, super::random);
        }
        if self.clouds.as_ref().is_some_and(Clouds::is_over) {
            self.clouds = None;
        }
    }

    pub fn refresh(&mut self, state: &mut State) {
        self.portraits.refresh(state);
    }

    fn gender_row(&self, cache: &mut TextCache, assets: &AssetStore) -> GenderRow {
        let mut width = |picture: Picture, caption: &str| {
            let mark = picture.texture(assets).map_or(0.0, |tex| f32::from(tex.w));
            mark + MARK_GAP + ink::field_width(cache, GENDER_STYLE, caption)
        };
        let girl = width(BOY[0], &self.genders[0]) + GENDER_GAP;
        GenderRow { girl, dice: girl + width(GIRL[0], &self.genders[1]) + DICE_GAP }
    }

    fn right(&self, cache: &mut TextCache, assets: &AssetStore) -> f32 {
        let dice = GENDERS_AT.0 + self.gender_row(cache, assets).dice + DICE_SIZE.0 as f32;
        dice.max(HINT_AT.0 + HINT_WIDTH)
    }

    pub fn width(&self, cache: &mut TextCache, assets: &AssetStore) -> f32 {
        self.right(cache, assets) - LEFT
    }

    pub fn name_area(&self, cache: &mut TextCache, assets: &AssetStore) -> f32 {
        self.width(cache, assets) - NAME_AREA_OFFSET
    }

    pub fn draw(&self, out: &mut DrawList, cache: &mut TextCache, assets: &AssetStore, (x, y): (f32, f32), pad: &mut Pad<Target>) {
        if let Some(tex) = GLOW.texture(assets) {
            out.push(Quad::sprite(tex, x + GLOW_AT.0, y + GLOW_AT.1, false).blend(Blend::Add));
        }
        let figure = (x + FIGURE_AT.0, y + FIGURE_AT.1);
        self.portraits.draw_figure(out, figure);
        if let Some(clouds) = &self.clouds {
            clouds.draw(out, assets, figure);
        }
        for (title, (_, _, left)) in self.titles.iter().zip(TITLES) {
            ink::wrapped(cache, out, TITLE_STYLE, title, (x + left, y + TITLE_TOP), TITLE_WIDTH);
        }
        self.draw_genders(out, cache, assets, (x + GENDERS_AT.0, y + GENDERS_AT.1), pad);
        if self.save_visible {
            let left = NAME_AREA.0 + ((NAME_AREA.1 - self.save.width(cache)) / 2.0).trunc() + SAVE_SHIFT;
            self.save.draw(out, cache, assets, (x + left, y + SAVE_TOP), (Target::Save, pad));
        }
        ink::wrapped(cache, out, HINT_STYLE, &self.hint, (x + HINT_AT.0, y + HINT_AT.1), HINT_WIDTH);
        self.draw_thumbs(out, assets, (x + GRID_AT.0, y + GRID_AT.1), pad);
        self.draw_chips(out, assets, (x + CHIPS_AT.0, y + CHIPS_AT.1), pad);
    }

    fn draw_genders(&self, out: &mut DrawList, cache: &mut TextCache, assets: &AssetStore, (x, y): (f32, f32), pad: &mut Pad<Target>) {
        let row = self.gender_row(cache, assets);
        let height = ink::field_height(cache, GENDER_STYLE);
        let buttons = [(Gender::Male, BOY, &self.genders[0], 0.0), (Gender::Female, GIRL, &self.genders[1], row.girl)];
        for (gender, [off, on], caption, left) in buttons {
            let chosen = self.look.gender == gender;
            let Some(mark) = off.texture(assets) else { continue };
            let top = y + ((height - f32::from(mark.h)) / 2.0).trunc();
            ink::picture(out, if chosen { on } else { off }.texture(assets), (x + left, top), MARK_ALPHA);
            let (color, alpha) = if chosen { (GENDER_STYLE.color, GENDER_ALPHA) } else { (UNSELECTED_COLOR, UNSELECTED_ALPHA) };
            let text_left = left + f32::from(mark.w) + MARK_GAP;
            ink::line(cache, out, Style { color, alpha, ..GENDER_STYLE }, caption, (x + text_left, y));
            let width = text_left - left + ink::field_width(cache, GENDER_STYLE, caption);
            pad.place(Rect::new((x + left) as i32, y as i32, width as i32, height as i32), Target::Gender(gender), Pointer::Hand);
        }
        let dice = (x + row.dice, y + DICE_TOP);
        ink::picture(out, DICE.texture(assets), dice, u8::MAX);
        pad.place(Rect::new(dice.0 as i32, dice.1 as i32, DICE_SIZE.0, DICE_SIZE.1), Target::Dice, Pointer::Hand);
    }

    fn draw_thumbs(&self, out: &mut DrawList, assets: &AssetStore, (x, y): (f32, f32), pad: &mut Pad<Target>) {
        for tile in &self.portraits.tiles {
            let at = (x + tile.column as f32 * THUMB_STRIDE.0, y + tile.row as f32 * THUMB_STRIDE.1);
            let target = Target::Thumb(tile.thumb);
            pad.place(Rect::new(at.0 as i32, at.1 as i32, THUMB_SIZE.0, THUMB_SIZE.1), target, Pointer::Hand);
            ink::picture(out, thumb_picture(self.look.mark(tile.thumb), pad.touch(target)).texture(assets), at, u8::MAX);
            tile.draw(out, at);
        }
    }

    fn draw_chips(&self, out: &mut DrawList, assets: &AssetStore, (x, y): (f32, f32), pad: &mut Pad<Target>) {
        for (index, swatch) in self.look.shown_swatches().iter().enumerate() {
            let at = (x + (index % COLOR_COLUMNS) as f32 * CHIP_STRIDE.0, y + (index / COLOR_COLUMNS) as f32 * CHIP_STRIDE.1);
            let target = Target::Color(index);
            pad.place(Rect::new(at.0 as i32, at.1 as i32, CHIP_SIZE.0, CHIP_SIZE.1), target, Pointer::Hand);
            if let Some(tex) = CHIP.texture(assets) {
                out.push(Quad::sprite(tex, at.0, at.1, false).tint(0, u8::MAX).brighten(swatch.rgb));
            }
            ink::picture(out, self.chip_frame(*swatch, pad.touch(target)).texture(assets), at, u8::MAX);
        }
    }

    fn chip_frame(&self, swatch: Swatch, touch: Touch) -> Picture {
        let [plain, over, selected] = CHIP_FRAMES;
        match (self.look.is_marked(swatch), touch) {
            (true, _) | (_, Touch::Pressed) => selected,
            (false, Touch::Over) => over,
            (false, Touch::Idle) => plain,
        }
    }
}

fn thumb_picture(mark: Mark, touch: Touch) -> Picture {
    match (mark, touch) {
        (Mark::Edited, _) => ROUND_EDITED,
        (Mark::Selected, _) | (Mark::Plain, Touch::Pressed) => ROUND_PRESSED,
        (Mark::Plain, Touch::Over) => ROUND_OVER,
        (Mark::Plain, Touch::Idle) => ROUND,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbs_show_what_is_edited_before_what_is_worn() {
        assert_eq!(thumb_picture(Mark::Edited, Touch::Over), ROUND_EDITED);
        assert_eq!(thumb_picture(Mark::Selected, Touch::Over), ROUND_PRESSED);
        assert_eq!(
            [Touch::Idle, Touch::Over, Touch::Pressed].map(|touch| thumb_picture(Mark::Plain, touch)),
            [ROUND, ROUND_OVER, ROUND_PRESSED]
        );
    }
}
