use assets::gamedata::FurniType;
use proto::messages::{
    CompostPlant, GetExtendedProfile, HarvestPet, MountPet, PassCarryItemToPet, PetInfo, PetLevelUpdate, PetStatusUpdate, RemovePetFromFlat,
    RemoveSaddleFromPet, RespectPet, TogglePetBreedingPermission, TogglePetRidingPermission, UnitKind,
};

use super::pet::{self, Action, Breeding, Mode};
use super::choosing::{MAX_HAND_ITEM};
use super::subject::{flag};
use super::{AvatarMenu, Kind, MODERATOR, view};
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event, State};
use crate::modules::game_pet::PetRequest;
use crate::wired::access::inspect_unit_link;

const ROOM_CONTROLLER: i32 = 1;
const SADDLE_CATEGORY: i32 = 16;
const REVIVAL_CATEGORY: i32 = 20;
const COMPOST_TITLE: &str = "${monsterplant.confirm.title.compost}";
const COMPOST_DESC: &str = "${monsterplant.confirm.desc.compost}";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetMenu {
    pub info: PetInfo,
    pub pet_type: i32,
    pub mode: Mode,
    pub respect_left: i32,
}

fn product_for(state: &State, category: i32, pet_type: i32) -> Option<&FurniType> {
    let furnidata = &state.boot.as_ref()?.gamedata.furnidata;
    let fits = |kind: &FurniType| kind.special_type == category && pet::pet_type(&kind.custom_params) == pet_type;
    furnidata.types().filter(|&(kind, wall)| !wall && fits(kind)).map(|(kind, _)| kind).min_by_key(|kind| kind.id)
}

fn open_shop(ctx: &mut Ctx, category: i32, pet_type: i32) {
    let offer = product_for(ctx.state, category, pet_type).map(|kind| kind.offer_id).filter(|&offer| offer >= 0);
    if let Some(offer_id) = offer {
        ctx.emit(Event::OpenCatalogOffer { offer_id });
    }
}

impl AvatarMenu {
    pub(super) fn pet_info(&mut self, ctx: &mut Ctx, info: PetInfo) {
        if !self.pet_armed {
            return;
        }
        let Some(unit) = ctx.state.units.map.values().find(|u| u.info.kind == UnitKind::Pet && u.info.web_id == info.pet_id) else { return };
        let (index, name, figure) = (unit.info.index, unit.info.name.clone(), unit.info.figure.clone());
        let respect_left = ctx.state.me.as_ref().map_or(0, |m| m.pet_respect_left);
        let pet_type = pet::pet_type(&figure);
        let menu = PetMenu { mode: pet::mode(&info, pet_type), info, pet_type, respect_left };
        let pet_open = self.window.is_some() && matches!(self.kind, Kind::Pet | Kind::OwnPet) && self.unit == Some(index);
        let shown = (pet_open || self.wired_index() == Some(index))
            && self.pet.as_ref().is_some_and(|p| p.info.pet_id == menu.info.pet_id && p.info.name == name);
        if shown {
            if let Some(current) = self.pet.as_mut() {
                current.info = menu.info;
            }
            return;
        }
        self.pet = Some(menu);
        self.open_or_wait(ctx, index);
    }

    pub(super) fn open_pet(&mut self, ctx: &mut Ctx, index: i32) {
        let Some(owner_id) = self.pet.as_ref().map(|p| p.info.owner_id) else { return };
        let own = ctx.state.me.as_ref().is_some_and(|m| m.id == owner_id);
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let layouts = &boot.content.ui.pets;
        let layout = if own { &layouts.own_menu } else { &layouts.menu };
        let (window, gap, respect_caption) = view::menu_window(&layout.root);
        self.window = Some(window);
        self.gap = gap;
        self.respect_caption = respect_caption;
        self.unit = Some(index);
        self.kind = if own { Kind::OwnPet } else { Kind::Pet };
        self.mouse_over = false;
        self.name_tag = None;
        self.configure(ctx);
    }

    fn pet_viewer(&self, ctx: &Ctx) -> pet::Viewer {
        let room = ctx.state.room.as_ref();
        let me = ctx.state.me.as_ref();
        let own_carry = me
            .and_then(|m| ctx.state.units.map.values().find(|u| u.info.web_id == m.id && u.info.kind == UnitKind::User))
            .and_then(|u| u.carry)
            .is_some_and(|c| c.item < MAX_HAND_ITEM);
        let room_owner = room.is_some_and(|r| r.rights.owner);
        pet::Viewer {
            can_pick_up: room_owner
                || me.is_some_and(|m| m.security_level >= MODERATOR)
                || ctx.state.controller_level() >= ROOM_CONTROLLER,
            shared_riding: flag(ctx, "sharedhorseriding.enabled"),
            pass_hand_item: flag(ctx, "handitem.give.pet.enabled") && own_carry,
            wired_inspect: ctx.state.wired_inspect_button(),
            breeding: Breeding {
                bear: flag(ctx, "nest.breeding.bear.enabled"),
                terrier: flag(ctx, "nest.breeding.terrier.enabled"),
                cat: flag(ctx, "nest.breeding.cat.enabled"),
                dog: flag(ctx, "nest.breeding.dog.enabled"),
                pig: flag(ctx, "nest.breeding.pig.enabled"),
            },
            composting: flag(ctx, "monsterplants.composting.enabled"),
            room_owner,
            saddle_on_sale: self.pet.as_ref().is_some_and(|p| p.pet_type == pet::HORSE)
                && product_for(ctx.state, SADDLE_CATEGORY, pet::HORSE).is_some(),
        }
    }

    pub(super) fn pet_buttons(&self, ctx: &Ctx) -> Option<pet::Shown> {
        let menu = self.pet.as_ref()?;
        let viewer = self.pet_viewer(ctx);
        Some(match self.kind {
            Kind::OwnPet => pet::own(menu.mode, &menu.info, menu.pet_type, menu.respect_left, viewer),
            _ => pet::others(menu.mode, &menu.info, menu.respect_left, viewer),
        })
    }

    pub(super) fn act_pet(&mut self, ctx: &mut Ctx, action: Action) {
        let Some(menu) = self.pet.as_mut() else { return };
        let id = menu.info.pet_id;
        if pet::own_only(action) && self.kind != Kind::OwnPet {
            return;
        }
        match action {
            Action::Respect => {
                menu.respect_left -= 1;
                if let Some(me) = ctx.state.me.as_mut().filter(|m| id >= 0 && m.pet_respect_left > 0) {
                    me.pet_respect_left -= 1;
                    ctx.post(&RespectPet(id));
                }
            }
            Action::Treat => ctx.post(&RespectPet(id)),
            Action::PassHandItem => ctx.post(&PassCarryItemToPet(id)),
            Action::Train => ctx.emit(Event::PetTraining { open: true }),
            Action::PickUp => {
                ctx.post(&RemovePetFromFlat(id));
                if self.kind == Kind::OwnPet {
                    ctx.emit(Event::PetTraining { open: false });
                }
            }
            Action::Mount => ctx.post(&MountPet { pet_id: id, mount: true }),
            Action::Dismount => ctx.post(&MountPet { pet_id: id, mount: false }),
            Action::ToggleRiding => ctx.post(&TogglePetRidingPermission(id)),
            Action::ToggleBreeding => ctx.post(&TogglePetBreedingPermission(id)),
            Action::SaddleOff => ctx.post(&RemoveSaddleFromPet(id)),
            Action::Breed if menu.mode == Mode::Normal => {
                let command = ctx
                    .state
                    .boot
                    .as_ref()
                    .and_then(|b| b.gamedata.texts.get(&format!("pet.command.{}", pet::BREED_TRAIN_COMMAND)))
                    .unwrap_or_default();
                ctx.emit(Event::SendChat(format!("{} {command}", menu.info.name)));
            }
            Action::Harvest => ctx.post(&HarvestPet(id)),
            Action::Compost => ctx.emit(Event::Alert(Alert {
                kind: AlertKind::ConfirmThen(ConfirmAction::CompostPlant(id)),
                title: COMPOST_TITLE.into(),
                summary: COMPOST_DESC.into(),
            })),
            Action::WiredInspect => {
                if let Some(index) = self.unit {
                    ctx.emit(Event::ClientLink(inspect_unit_link(index)));
                }
            }
            Action::Breed if menu.mode == Mode::MonsterPlant => ctx.emit(Event::Pet(PetRequest::Breed { pet_id: id })),
            Action::Revive => open_shop(ctx, REVIVAL_CATEGORY, pet::MONSTERPLANT),
            Action::BuySaddle => open_shop(ctx, SADDLE_CATEGORY, pet::HORSE),
            Action::Breed => {}
        }
        self.close(ctx);
    }

    pub(super) fn pet_profile(&mut self, ctx: &mut Ctx) {
        if let Some(id) = self.pet.as_ref().map(|p| p.info.pet_id) {
            ctx.post(&GetExtendedProfile { user_id: id, open: true });
        }
    }

    pub(super) fn pet_changed(&mut self, ctx: &mut Ctx, pet_id: i32) {
        if self.kind == Kind::OwnPet && self.window.is_some() && self.pet.as_ref().is_some_and(|p| p.info.pet_id == pet_id) {
            self.close(ctx);
        }
    }

    pub(super) fn pet_packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut proto::wire::Reader) {
        match name {
            "PetInfo" => {
                if let Ok(info) = PetInfo::parse(r) {
                    self.pet_info(ctx, info);
                }
            }
            "PetStatusUpdate" => {
                if let Ok(update) = PetStatusUpdate::parse(r) {
                    self.pet_changed(ctx, update.pet_id);
                }
            }
            "PetLevelUpdate" => {
                if let Ok(update) = PetLevelUpdate::parse(r) {
                    self.pet_changed(ctx, update.pet_id);
                }
            }
            _ => {}
        }
    }
}

pub fn compost(ctx: &mut Ctx, pet_id: i32) {
    ctx.post(&CompostPlant(pet_id));
}
