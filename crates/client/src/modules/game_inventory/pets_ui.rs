use proto::messages::{PetData, PetRoom};
use render::Quad;

use super::Inventory;
use super::pets::{Location, MONSTERPLANT, type_label};
use super::model::Overlay;
use super::view::{Category, Menu, PET_PREFIX, Phase, Thumb};
use crate::host::{Ctx, Placement};
use crate::imaging::item_overlay::Mark;
use crate::imaging::pet_image::{self, PetLook};
use crate::session::unseen::UnseenCategory;

pub const FILTER_FIELD: &str = "pet_filter";
const GRID: &str = "grid";
const CONTENT: [&str; 4] = ["options_container", "filter.rarity", "grid", "preview_container"];
const PLACEHOLDER_SIZE: f32 = 30.0;
const PLACEHOLDER_COLOR: u32 = 0xAAAAAA;
const PREVIEW_IMAGE: &str = "preview_image";
const MAX_IMAGE_HEIGHT: i32 = 152;
const BOTTOM_MARGIN: i32 = 4;
const BUTTON_GAP: i32 = 4;
const INFO_GAP: i32 = 5;
const DESCRIPTION_GAP: i32 = 24;
const THUMB_SIZE: f32 = 40.0;
const HORSE: i32 = 15;
const COW: i32 = 35;
const GNOME: i32 = 26;
const LEPRECHAUN: i32 = 27;
const MONSTERPLANT_GROWN_LEVEL: i32 = 7;
const MONSTERPLANT_GROWN: &str = "std";
const MONSTERPLANT_GROWING: &str = "grw";

pub fn thumb(id: i32) -> String {
    format!("{PET_PREFIX}{id}")
}

fn slot(id: i32) -> String {
    format!("{PET_PREFIX}icon_{id}")
}

impl Inventory {
    fn pets_allowed(&self, ctx: &Ctx) -> bool {
        self.pets_allowed.is_some_and(|(room, allowed)| allowed && Self::room_id(ctx) == Some(room))
    }

    fn current_room_of(ctx: &Ctx, pet: &PetData) -> Option<PetRoom> {
        let room = Self::room_id(ctx)?;
        let present = ctx.state.units.map.values().any(|u| u.info.kind == proto::messages::UnitKind::Pet && u.info.web_id == pet.id);
        present.then(|| PetRoom { id: room, name: String::new(), description: String::new() })
    }

    pub(super) fn pets_received(&mut self, ctx: &mut Ctx, mut list: Vec<PetData>) {
        let owner = Self::room_owner(ctx);
        for pet in &mut list {
            if pet.room.is_none() {
                pet.room = Self::current_room_of(ctx, pet);
                if let Some(room) = &pet.room
                    && !owner
                    && pet.type_id() == MONSTERPLANT
                {
                    self.pet_rooms.insert(pet.id, room.clone());
                }
                if pet.room.is_none() {
                    pet.room = self.pet_rooms.get(&pet.id).cloned();
                }
            } else {
                self.pet_rooms.remove(&pet.id);
            }
        }
        self.pet_rooms.retain(|id, _| list.iter().any(|p| p.id == *id));
        if self.pets.update(list) && self.pets.request() {
            ctx.send("GetPetInventory", |_| {});
        }
        self.refresh_pets(ctx);
    }

    pub(super) fn pet_removed(&mut self, ctx: &mut Ctx, id: i32) {
        let room = self.pets.get(id).and_then(|p| Self::current_room_of(ctx, p));
        if let (Some(room), Some(pet)) = (room, self.pets.pets.iter_mut().find(|p| p.id == id)) {
            pet.room = Some(room);
            self.refresh_pets(ctx);
        }
        if self.pets.request() {
            ctx.send("GetPetInventory", |_| {});
        }
    }

    pub(super) fn place_pet(&mut self, ctx: &mut Ctx, id: i32, drag: bool) -> bool {
        let Some(pet) = self.pets.get(id) else { return false };
        if pet.room.is_some() || ctx.state.room.is_none() || self.holiday.is_leaving(id) {
            return false;
        }
        if Self::room_owner(ctx) {
            ctx.state.placing_unit = Some(crate::host::PlacingUnit {
                kind: proto::messages::UnitKind::Pet,
                figure: pet.figure.figure_string(),
                posture: (pet.type_id() == MONSTERPLANT).then(|| monsterplant_posture(pet)),
            });
            ctx.state.placing = Some(Placement::Pet(id));
            self.visible = false;
            return true;
        }
        let allowed = self.pets_allowed(ctx);
        if allowed && !drag {
            ctx.send("PlacePet", |w| {
                w.int(id).int(0).int(0);
            });
        }
        allowed
    }

    pub(super) fn pet_button(&mut self, ctx: &mut Ctx) {
        let Some(pet) = self.pets.selected_pet() else { return };
        match pet.room.as_ref().map(|r| r.id) {
            Some(room) => {
                self.visible = false;
                ctx.send("GetGuestRoom", |w| {
                    w.int(room).int(0).int(1);
                });
            }
            None => {
                self.place_pet(ctx, pet.id, false);
            }
        }
    }

    pub(super) fn pet_menu_selected(&mut self, ctx: &mut Ctx, menu: Menu) {
        let index = self.view.as_ref().and_then(|v| v.menu(menu)).and_then(ui::dropmenu::selection).unwrap_or(0);
        match menu {
            Menu::PetLocation => self.pets.location = Location::ALL.get(index).copied().unwrap_or_default(),
            Menu::PetType => self.pets.type_filter = self.pets.type_ids().get(index).copied().flatten(),
            Menu::PetRarity => self.pets.rarity_filter = self.pets.rarity_ids().get(index).copied().flatten(),
            _ => {}
        }
        self.refresh_pets(ctx);
    }

    pub(super) fn refresh_pets(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = |k: &str| boot.gamedata.texts.get(k);
        let text = |k: &str, default: &str| texts(k).unwrap_or_else(|| default.to_string());
        self.pets.sync_filters();
        let visible = self.pets.visible(&texts);
        self.pets.fix_visible_selection(&visible);
        let phase = self.phase();
        let holiday = self.holiday_button(ctx);
        let current = self.current() == Category::Pets;
        let (room_id, owner, allowed) = (Self::room_id(ctx), Self::room_owner(ctx), self.pets_allowed(ctx));
        let pets = &self.pets;
        let Some(view) = self.view.as_mut() else { return };
        let type_ids = pets.type_ids();
        let type_labels = type_ids
            .iter()
            .map(|t| match t {
                None => text("inventory.pets.filter.type.all", "All types"),
                Some(id) => type_label(*id, texts),
            })
            .collect();
        view.populate(Menu::PetType, type_labels, type_ids.iter().position(|t| *t == pets.type_filter).unwrap_or(0));
        let rarity_ids = pets.rarity_ids();
        let rarity_labels = rarity_ids
            .iter()
            .map(|r| match r {
                None => texts("inventory.pets.filter.rarity.all").unwrap_or_default(),
                Some(level) => level.to_string(),
            })
            .collect();
        let rarity = if pets.rarity_enabled() { pets.rarity_filter } else { None };
        view.populate(Menu::PetRarity, rarity_labels, rarity_ids.iter().position(|r| *r == rarity).unwrap_or(0));
        view.enable_menu(Menu::PetRarity, pets.rarity_enabled());
        let locations = Location::ALL.iter().map(|l| l.label(texts)).collect();
        view.populate(Menu::PetLocation, locations, Location::ALL.iter().position(|l| *l == pets.location).unwrap_or(0));
        let thumbs: Vec<Thumb> =
            visible.iter().map(|&id| Thumb { name: thumb(id), slot: slot(id), count: None, selected: pets.selected == Some(id), recyclable: false, unseen: ctx.state.unseen.is_unseen(UnseenCategory::Pet, id), overlay: pets.rarity(id).map(|level| Overlay::Item(Mark::Rarity(level))), rent: None }).collect();
        view.set_grid(Category::Pets, GRID, &thumbs);
        let pet = pets.selected_pet();
        view.window.caption("preview_text", pet.map(|p| p.name.clone()).unwrap_or_default());
        if let Some(n) = view.tab_node_mut(Category::Pets, "preview_description") {
            n.caption = pet.map(|p| type_label(p.type_id(), texts)).unwrap_or_default();
        }
        let room = pet.and_then(|p| p.room.as_ref());
        let in_room = text("inventory.pets.inroom", "In room");
        if let Some(info) = view.tab_node_mut(Category::Pets, "preview_info") {
            info.visible = room.is_some();
            info.caption = match room {
                None => String::new(),
                Some(r) if !r.name.is_empty() => r.name.clone(),
                Some(r) if Some(r.id) == room_id => in_room.clone(),
                Some(r) => format!("{in_room} (#{})", r.id),
            };
        }
        if let Some(button) = view.tab_node_mut(Category::Pets, "place_button") {
            button.visible = pet.is_some() && room.is_none_or(|r| Some(r.id) != room_id);
            let caption = if room.is_some() {
                text("inventory.pets.goto.your.pet", "Go to your pet")
            } else {
                text("inventory.pets.placetoroom", "Place in room")
            };
            button.set_caption(&caption);
            let enabled = pet.is_some() && (room.is_some() || owner || allowed);
            button.state = if enabled { ui::skin::State::Default } else { ui::skin::State::Disabled };
        }
        if let Some(button) = view.tab_node_mut(Category::Pets, "retire_pet_button") {
            button.visible = holiday.is_some();
            button.set_caption(&holiday.unwrap_or_default());
        }
        view.set_content(Category::Pets, &CONTENT, phase == Phase::Content);
        if current {
            view.set_phase(phase);
        }
        view.window.arrange();
    }

    pub(super) fn layout_pet_preview(&mut self, ctx: &mut Ctx) {
        let white = ctx.state.text.white;
        self.placeholders.clear();
        let Some(view) = self.view.as_mut() else { return };
        let Some(container) = view.tab_node_mut(Category::Pets, "preview_container") else { return };
        let end = container.rect.h - BOTTOM_MARGIN;
        let rect = |c: &ui::layout::Node, name: &str| c.find(name).map(|n| (n.rect, n.visible));
        let (Some((retire, retire_on)), Some((place, place_on)), Some((info, info_on))) =
            (rect(container, "retire_pet_button"), rect(container, "place_button"), rect(container, "preview_info"))
        else {
            return;
        };
        let retire_y = end - retire.h;
        let place_y = if retire_on { retire_y - BUTTON_GAP } else { end } - place.h;
        let reference = if place_on { place_y } else { end };
        let info_y = reference - INFO_GAP - info.h;
        let description_y = reference - DESCRIPTION_GAP - if info_on { info.h } else { 0 };
        let set_y = |c: &mut ui::layout::Node, name: &str, y: i32| {
            if let Some(n) = c.find_mut(name) {
                n.rect.y = y;
            }
        };
        set_y(container, "retire_pet_button", retire_y);
        set_y(container, "place_button", place_y);
        set_y(container, "preview_info", info_y);
        set_y(container, "preview_description", description_y);
        let mut image = None;
        if let Some(n) = container.find_mut(PREVIEW_IMAGE) {
            n.rect.h = MAX_IMAGE_HEIGHT.min((description_y - n.rect.y).max(1));
            image = Some(n.rect);
        }
        let square = |x: f32, y: f32, scale: f32| {
            Quad::sprite(white, x, y, false).scaled(PLACEHOLDER_SIZE * scale, PLACEHOLDER_SIZE * scale).tint(PLACEHOLDER_COLOR, 255)
        };
        let offset = ((THUMB_SIZE - PLACEHOLDER_SIZE) / 2.0).floor();
        let Some(boot) = ctx.state.boot.clone() else { return };
        let assets = &mut ctx.state.assets;
        let mut visible: Vec<i32> = Vec::new();
        view.visible_ids(Category::Pets, GRID, PET_PREFIX, &mut visible);
        self.pet_thumbs.retain(|id, _| self.pets.pets.iter().any(|p| p.id == *id));
        self.pet_assets.retain(|id, _| self.pets.pets.iter().any(|p| p.id == *id));
        for id in visible {
            let Some(p) = self.pets.pets.iter().find(|p| p.id == id) else { continue };
            if self.pet_thumbs.contains_key(&id) {
                let loaded = self.pet_assets.get(&id).is_some_and(|keys| keys.iter().all(|k| assets.pin(k)));
                if !loaded {
                    self.pet_thumbs.remove(&id);
                    self.pet_assets.remove(&id);
                }
            }
            if !self.pet_thumbs.contains_key(&id) {
                let mut quads = Vec::new();
                if let Some(size) = self.pet_images.render(assets, &boot.gamedata, thumb_look(p).look(), &mut quads) {
                    let center = |side: i32| (THUMB_SIZE / 2.0 - side as f32 / 2.0) as i32 as f32;
                    pet_image::place(&mut quads, center(size.w), center(size.h), 1.0);
                    let keys = self.pet_images.used().to_vec();
                    self.pet_thumbs.insert(id, quads);
                    self.pet_assets.insert(id, keys);
                }
            }
            let quads = self.pet_thumbs.get(&id).cloned().unwrap_or_else(|| vec![square(offset, offset, 1.0)]);
            self.placeholders.push((slot(id), quads));
        }
        if let (Some(image), Some(pet)) = (image, self.pets.selected_pet()) {
            let (w, h) = (image.w as f32, image.h as f32);
            let mut quads = Vec::new();
            match self.pet_images.render(assets, &boot.gamedata, preview_look(pet).look(), &mut quads) {
                Some(size) => {
                    let scale = (w / size.w as f32).min(h / size.h as f32).min(1.0);
                    let x = ((w - size.w as f32 * scale) / 2.0).floor();
                    let y = ((h - size.h as f32 * scale) / 2.0).floor();
                    pet_image::place(&mut quads, x, y, scale);
                }
                None => {
                    let scale = (w / PLACEHOLDER_SIZE).min(h / PLACEHOLDER_SIZE).min(1.0);
                    let x = ((w - PLACEHOLDER_SIZE * scale) / 2.0).floor();
                    let y = ((h - PLACEHOLDER_SIZE * scale) / 2.0).floor();
                    quads.push(square(x, y, scale));
                }
            }
            self.placeholders.push((PREVIEW_IMAGE.to_string(), quads));
        }
    }
}

fn monsterplant_posture(pet: &PetData) -> String {
    if pet.level >= MONSTERPLANT_GROWN_LEVEL { MONSTERPLANT_GROWN.to_string() } else { format!("{MONSTERPLANT_GROWING}{}", pet.level) }
}

fn thumb_look(pet: &PetData) -> PetThumb<'_> {
    let (scale, direction, full_body) = match pet.type_id() {
        HORSE | MONSTERPLANT => (32, 2, true),
        COW => (64, 3, true),
        GNOME | LEPRECHAUN => (32, 3, true),
        _ => (64, 3, false),
    };
    let posture = (pet.type_id() == MONSTERPLANT).then(|| monsterplant_posture(pet));
    PetThumb { figure: &pet.figure, direction, scale, full_body, posture }
}

fn preview_look(pet: &PetData) -> PetThumb<'_> {
    let monsterplant = pet.type_id() == MONSTERPLANT;
    let direction = if monsterplant { 2 } else { 4 };
    PetThumb { figure: &pet.figure, direction, scale: 64, full_body: true, posture: monsterplant.then(|| monsterplant_posture(pet)) }
}

struct PetThumb<'a> {
    figure: &'a proto::messages::PetFigure,
    direction: i32,
    scale: i32,
    full_body: bool,
    posture: Option<String>,
}

impl PetThumb<'_> {
    fn look(&self) -> PetLook<'_> {
        PetLook {
            figure: self.figure,
            direction: self.direction * 45,
            scale: self.scale,
            full_body: self.full_body,
            posture: self.posture.as_deref(),
        }
    }
}
