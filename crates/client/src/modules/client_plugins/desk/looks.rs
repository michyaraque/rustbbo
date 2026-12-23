use avatar::figure::{FigureSet, SetGender};
use avatar::kind::PartKind;
use plugins::api::LooksHost;
use plugins::color::Color;
use plugins::events::EventKind;
use plugins::objects::{GarmentChoice, GarmentColor, Gender, Look, LookPart};
use proto::messages::{GetWardrobe, SaveWardrobeOutfit};

use super::Desk;
use crate::host::Event;
use crate::modules::client_plugins::people::gender_code;
use crate::modules::client_plugins::translate::answers::MINE;

const CLUB_PLACES: u32 = 5;
const PLACES: u32 = 10;

fn colors(set: &FigureSet) -> u32 {
    if set.colorable { set.parts.iter().map(|part| u32::from(part.color_index)).max().unwrap_or_default() } else { 0 }
}

fn fits(set: &FigureSet, gender: Gender) -> bool {
    match set.gender {
        SetGender::Unisex => true,
        SetGender::Male => gender == Gender::Male,
        SetGender::Female => gender == Gender::Female,
    }
}

impl LooksHost for Desk<'_, '_> {
    fn garments(&mut self, part: LookPart, gender: Gender) -> Vec<GarmentChoice> {
        let Some(boot) = self.ctx.state.boot.as_ref() else { return Vec::new() };
        let Some(kind) = PartKind::new(part.code()).and_then(|kind| boot.content.avatar.figure.set_type(kind)) else { return Vec::new() };
        let sets = kind.ordered().filter(|(_, set)| set.selectable && fits(set, gender));
        sets.map(|(number, set)| GarmentChoice { number, colors: colors(set), needs_club: set.club > 0, is_sold: set.sellable }).collect()
    }

    fn colors(&mut self, part: LookPart) -> Vec<GarmentColor> {
        let Some(boot) = self.ctx.state.boot.as_ref() else { return Vec::new() };
        let figure = &boot.content.avatar.figure;
        let Some(kind) = PartKind::new(part.code()).and_then(|kind| figure.set_type(kind)) else { return Vec::new() };
        let colors = figure.palette_colors(kind.palette).iter().filter(|color| color.selectable);
        colors.map(|color| GarmentColor { number: color.id, color: Color::of(color.rgb), needs_club: color.club > 0 }).collect()
    }

    fn ask_wardrobe(&mut self) {
        self.await_answer(EventKind::Wardrobe, MINE);
        self.ctx.post(&GetWardrobe);
    }

    fn save(&mut self, place: u32, look: &Look) {
        let Some(me) = self.ctx.state.me.as_ref() else { return };
        let is_allowed = if place <= CLUB_PLACES { me.has_club() } else { me.has_vip() };
        if is_allowed && (1..=PLACES).contains(&place) {
            let gender = gender_code(look.gender).to_owned();
            self.ctx.post(&SaveWardrobeOutfit { slot: place as i32, figure: look.figure.clone(), gender });
        }
    }

    fn open(&mut self) {
        self.ctx.emit(Event::OpenAvatarEditor);
    }
}
