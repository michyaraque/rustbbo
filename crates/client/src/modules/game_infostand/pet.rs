use crate::content::localization::Params;
use proto::messages::{GetPetInfo, PetCommands, PetInfo, RemovePetFromFlat, RespectPet, UnitKind};
use render::Quad;
use ui::window::Window;

use super::pet_view::{self, BAR_SLOTS, BARS, Bar, CLOSE, Content, IMAGE_SLOT};
use super::place;
use super::training::{self, ForPet, Skill, Training};
use crate::host::{Ctx, Event, Frame};
use crate::imaging::pet_image::{PetImages, PetLook, pet_figure};
use crate::modules::game_avatar::moving;
use crate::modules::game_pet::PetRequest;
use crate::windows::WindowPainter;

const UPDATE_INTERVAL: f64 = 3.0;
const MONSTERPLANT: i32 = 16;
const GNOME: i32 = 26;
const HORSE: i32 = 15;
const TREAT_ENERGY_RATIO: f64 = 0.98;
const ROOM_CONTROLLER: i32 = 1;
const MODERATOR: i32 = 5;
const IMAGE_DIRECTION: i32 = 90;
const IMAGE_SCALE: i32 = 64;
const PETS_ACCESSORIES: &str = "pet_accessories";
const RENAME_DEFAULT: &str = "Rename pet";
const BREED_COMMAND: i32 = 46;
const DOG: i32 = 0;
const CAT: i32 = 1;
const PIG: i32 = 5;

#[derive(Default)]
pub struct PetStand {
    window: Option<Window>,
    info: Option<PetInfo>,
    index: i32,
    figure: String,
    respect_left: i32,
    shown: Option<Content>,
    next_update: Option<f64>,
    images: PetImages,
    image: Vec<Quad>,
    image_key: Option<(String, Option<String>)>,
    image_size: Option<(i32, i32)>,
    bars: [Vec<Quad>; BARS.len()],
    placed: Vec<Quad>,
    training: Training,
}

fn texts(ctx: &Ctx, key: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_default()
}

fn flag(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).is_some_and(|v| v == "true" || v == "1")
}

fn pet_type(figure: &str) -> i32 {
    figure.split(' ').next().and_then(|t| t.parse().ok()).unwrap_or(-1)
}

impl PetStand {
    pub fn is_open(&self) -> bool {
        self.window.is_some()
    }

    pub fn info(&mut self, ctx: &mut Ctx, info: PetInfo) -> bool {
        let unit = ctx.state.units.map.values().find(|u| u.info.kind == UnitKind::Pet && u.info.web_id == info.pet_id);
        let Some(unit) = unit else { return false };
        let Some(boot) = ctx.state.boot.as_ref() else { return false };
        (self.index, self.figure) = (unit.info.index, unit.info.figure.clone());
        if self.window.is_none() {
            self.window = Some(pet_view::prepare(&boot.content.ui.pets.view.root));
        }
        self.respect_left = ctx.state.me.as_ref().map_or(0, |m| m.pet_respect_left);
        let own = ctx.state.me.as_ref().is_some_and(|m| m.id == info.owner_id);
        self.info = Some(info);
        self.shown = None;
        self.next_update = Some(ctx.time() + UPDATE_INTERVAL);
        if self.training.visible() && own {
            self.show_training(ctx);
        }
        true
    }

    fn show_training(&mut self, ctx: &mut Ctx) {
        let Some(info) = self.info.as_ref() else { return };
        let lower = training::lower_threshold(info.level, &info.skill_thresholds);
        let upper = training::upper_threshold(info.level, &info.skill_thresholds);
        let progress = f64::from(info.level - lower) + f64::from(info.experience) / f64::from(info.experience_required);
        let name = ctx.state.units.get(self.index).map(|u| u.info.name.clone()).unwrap_or_default();
        let skill = Skill { pet_type: pet_type(&self.figure), progress, span: f64::from(upper - lower) };
        self.training.show_for_pet(ctx, ForPet { id: info.pet_id, name: &name, figure: &self.figure, skill });
    }

    pub fn training(&mut self, ctx: &mut Ctx, open: bool) {
        let Some(id) = self.info.as_ref().map(|i| i.pet_id) else { return };
        if open {
            self.training.show(ctx, true);
            self.show_training(ctx);
        } else if self.training.pet_id() == id {
            self.training.show(ctx, false);
        }
    }

    pub fn stop_training(&mut self) {
        self.training.close();
    }

    pub fn commands(&mut self, ctx: &Ctx, mut commands: PetCommands) {
        let breeding = |key: &str| flag(ctx, key);
        let blocked = match pet_type(&self.figure) {
            DOG => !breeding("nest.breeding.dog.enabled"),
            CAT => !breeding("nest.breeding.cat.enabled"),
            PIG => !breeding("nest.breeding.pig.enabled"),
            _ => false,
        };
        if blocked {
            if let Some(i) = commands.all.iter().position(|&c| c == BREED_COMMAND) {
                commands.all.remove(i);
            }
            if let Some(i) = commands.enabled.iter().position(|&c| c == BREED_COMMAND) {
                commands.enabled.remove(i);
            }
        }
        self.training.set_commands(ctx, commands);
    }

    pub fn press(&mut self, ctx: &Ctx, x: i32, y: i32) -> bool {
        self.training.press(ctx, x, y)
    }

    pub fn release(&mut self) {
        self.training.release();
    }

    pub fn training_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        self.training.click(ctx, x, y)
    }

    pub fn renamed(&mut self, ctx: &mut Ctx, pet_id: i32) {
        if self.is_open() && self.info.as_ref().is_some_and(|info| info.pet_id == pet_id) {
            ctx.post(&GetPetInfo(pet_id));
            ctx.emit(Event::PetUpdateRequested { pet_id });
        }
    }

    pub fn close(&mut self) {
        self.window = None;
        self.next_update = None;
    }

    fn update(&mut self, ctx: &mut Ctx) {
        let Some(due) = self.next_update.filter(|&t| ctx.time() >= t) else { return };
        self.next_update = Some(due + UPDATE_INTERVAL);
        let Some(pet_id) = self.info.as_ref().map(|i| i.pet_id) else { return };
        if ctx.state.units.map.values().any(|u| u.info.kind == UnitKind::Pet && u.info.web_id == pet_id) {
            ctx.post(&GetPetInfo(pet_id));
        }
        ctx.emit(Event::PetUpdateRequested { pet_id });
    }

    fn can_remove(&self, ctx: &Ctx, own: bool) -> bool {
        let room = ctx.state.room.as_ref();
        own || room.is_some_and(|r| r.rights.owner)
            || ctx.state.controller_level() >= ROOM_CONTROLLER
            || ctx.state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR)
    }

    fn content(&self, ctx: &Ctx) -> Option<Content> {
        let info = self.info.as_ref()?;
        let unit = ctx.state.units.get(self.index)?;
        let kind = pet_type(&self.figure);
        let plant = kind == MONSTERPLANT;
        let own = ctx.state.me.as_ref().is_some_and(|m| m.id == info.owner_id);
        let can_remove = self.can_remove(ctx, own);
        let any_controller = ctx.state.me.as_ref().is_some_and(|m| m.security_level >= MODERATOR);
        let controller = ctx.state.controller_level() >= ROOM_CONTROLLER;
        let manipulate = !ctx.state.is_play_testing() && (controller || own || any_controller);
        let mut buttons = Vec::new();
        let mut show = |name: &'static str, visible: bool| {
            if visible {
                buttons.push(name);
            }
        };
        let mut bars: [Option<Bar>; BARS.len()] = Default::default();
        let ratio = |v: i32, m: i32| f64::from(v) / f64::from(m);
        if plant {
            let remaining = info.remaining_well_being_seconds;
            let text = pet_view::format_seconds(remaining);
            bars[3] = Some(Bar { value: remaining, max: info.max_well_being_seconds, text });
            show("pettreat", info.energy > 0 && info.max_energy > 0 && ratio(info.energy, info.max_energy) < TREAT_ENERGY_RATIO);
            show("pick", can_remove);
        } else {
            let bar = |value: i32, max: i32| Some(Bar { value, max, text: format!("{value}/{max}") });
            bars[0] = bar(info.nutrition, info.max_nutrition);
            bars[1] = bar(info.experience, info.experience_required);
            bars[2] = bar(info.energy, info.max_energy);
            show("petrespect", self.respect_left > 0);
            show("train", own);
            show("pick", own);
            show("buy_food", true);
            show("kick", can_remove);
        }
        show("rename", own && (!plant || !info.can_revive));
        show("move", manipulate && plant);
        show("rotate", manipulate && plant);
        let skill = (flag(ctx, "pet.enhancements.enabled") && kind == HORSE)
            .then(|| (texts(ctx, &format!("infostand.pet.text.skill.{kind}")), pet_view::skill_level(info.level, &info.skill_thresholds)));
        let rarity = matches!(kind, MONSTERPLANT | GNOME).then(|| {
            let level = texts(ctx, &format!("infostand.pet.raritylevel.{}", info.rarity_level));
            texts(ctx, "infostand.pet.text.raritylevel").fill_param("level", &level)
        });
        let rename = ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get("infostand.pet.rename.title"));
        Some(Content {
            name: unit.info.name.clone(),
            breed: texts(ctx, &format!("pet.breed.{kind}.{}", info.breed_id)),
            level: (!plant).then(|| {
                texts(ctx, "pet.level").fill_param("level", &info.level.to_string()).fill_param("maxlevel", &info.max_level.to_string())
            }),
            skill,
            monster_plant: plant,
            bars,
            rarity,
            growth: Some(info.remaining_growing_seconds).filter(|&seconds| plant && seconds > 0),
            rarity_level: Some(info.rarity_level).filter(|&level| plant && level >= 0),
            respect: (!plant).then(|| texts(ctx, "infostand.text.petrespect").fill_param("count", &info.respect.to_string())),
            age: texts(ctx, "pet.age").fill_param("age", &info.age.to_string()),
            owner: texts(ctx, "infostand.text.petowner").fill_param("name", &info.owner_name),
            buttons,
            respect_button: texts(ctx, "infostand.button.petrespect").fill_param("count", &self.respect_left.to_string()),
            rename_button: rename.unwrap_or_else(|| RENAME_DEFAULT.into()),
        })
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        self.training.hover(x, y);
        if let Some(w) = self.window.as_mut() {
            w.hover(x, y, false);
        }
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(path) = self.window.as_ref().and_then(|w| w.hit(x, y)) else { return };
        let Some(id) = self.info.as_ref().map(|i| i.pet_id) else { return };
        let has = |name: &str| path.iter().any(|p| p == name);
        if has(CLOSE) {
            self.close();
            ctx.emit(Event::Pet(PetRequest::CancelRename));
        } else if has("btn_rename") {
            let name = ctx.state.units.get(self.index).map(|u| u.info.name.clone()).unwrap_or_default();
            ctx.emit(Event::Pet(PetRequest::Rename { pet_id: id, name }));
        } else if has("btn_move") {
            moving::start_move(ctx, self.index);
        } else if has("btn_rotate") {
            moving::rotate(ctx, self.index);
        } else if has("btn_pick") || has("btn_kick") {
            ctx.post(&RemovePetFromFlat(id));
            self.training(ctx, false);
        } else if has("btn_train") {
            self.training(ctx, true);
        } else if has("btn_buy_food") {
            ctx.emit(Event::OpenCatalogPage(PETS_ACCESSORIES.into()));
        } else if has("btn_petrespect") {
            self.respect_left -= 1;
            self.shown = None;
            if let Some(me) = ctx.state.me.as_mut().filter(|m| id >= 0 && m.pet_respect_left > 0) {
                me.pet_respect_left -= 1;
                ctx.post(&RespectPet(id));
            }
        } else if has("btn_pettreat") {
            ctx.post(&RespectPet(id));
        }
    }

    fn refresh_image(&mut self, ctx: &mut Ctx) {
        let Some(info) = self.info.as_ref() else { return };
        let posture = (pet_type(&self.figure) == MONSTERPLANT).then(|| format!("grw{}", info.level));
        let key = (self.figure.clone(), posture);
        if self.image_key.as_ref() == Some(&key) && self.image_size.is_some() {
            return;
        }
        let figure = pet_figure(&key.0);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let look = PetLook { figure: &figure, direction: IMAGE_DIRECTION, scale: IMAGE_SCALE, full_body: true, posture: key.1.as_deref() };
        self.image_size = self.images.render(&mut state.assets, &boot.gamedata, look, &mut self.image).map(|s| (s.w, s.h));
        self.image_key = Some(key);
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_stand(ctx, frame);
        self.training.draw(ctx, frame);
    }

    fn draw_stand(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.window.is_none() {
            return;
        }
        if ctx.state.units.get(self.index).is_none() {
            self.close();
            return;
        }
        self.update(ctx);
        self.refresh_image(ctx);
        let content = if self.shown.is_none() { self.content(ctx) } else { None };
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.clone() else { return };
        let Some(window) = self.window.as_mut() else { return };
        if let Some(content) = content {
            let texts = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
            pet_view::apply(window, &content, &boot.content.ui, &mut state.text, texts);
            pet_view::fit(window);
            let colors = [pet_view::HAPPINESS, pet_view::EXPERIENCE, pet_view::ENERGY, pet_view::WELLBEING];
            for ((out, bar), colors) in self.bars.iter_mut().zip(&content.bars).zip(colors) {
                match bar {
                    Some(bar) => pet_view::bar(f64::from(bar.value), f64::from(bar.max), colors, state.text.white, out),
                    None => out.clear(),
                }
            }
            self.shown = Some(content);
        }
        state.hud.infostand = Some(place(window, &state.screen));
        self.placed.clear();
        if let (Some(rect), Some((w, h))) = (window.root.find(IMAGE_SLOT).map(|n| n.rect), self.image_size) {
            let (x, y) = (((rect.w - w) as f32 / 2.0).round(), ((rect.h - h) as f32 / 2.0).round());
            let clip = render::Clip::Rect { x: 0.0, y: 0.0, w: rect.w as f32, h: rect.h as f32 };
            self.placed.extend(self.image.iter().map(|q| q.translated(x, y).clip(clip)));
        }
        let [happiness, experience, energy, wellbeing] = &self.bars;
        let slots: [(&str, &[Quad]); BARS.len() + 1] = [
            (IMAGE_SLOT, &self.placed),
            (BAR_SLOTS[0], happiness),
            (BAR_SLOTS[1], experience),
            (BAR_SLOTS[2], energy),
            (BAR_SLOTS[3], wellbeing),
        ];
        window.lets_clicks_through = state.placing.is_some();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(window, &mut state.ui);
    }
}
