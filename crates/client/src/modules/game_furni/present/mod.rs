mod card;
mod contents;
mod opened;
mod sender;
mod views;

use avatar::compose::Composer;
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetExtendedProfileByName, PresentOpen, PresentOpened, RemovePetFromFlat, StuffData, UnitKind};
use proto::wire::Reader;
use render::Quad;
use ui::window::Window;

use self::card::{AVATAR_IMAGE, Access, Card};
use self::contents::Contents;
use self::opened::{GIFT_IMAGE, GIFT_IMAGE_SIZE};
use self::sender::Sender;
use super::actions;
use super::dialog::{Dialog, fit_to_content};
use super::picture::PicturePainter;
use super::widget::{FurniWidget, OwnedItem};
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::imaging::portrait::Faces;
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_present";
const TRACKING_CATEGORY: &str = "Catalog";
const TRACKING_TYPE: &str = "click";
const RETURN_FROM_CARD: &str = "client.return_gift_from_open_giftcard.clicked";
const RETURN_FROM_OPENED: &str = "client.return_gift_from_opened_present.clicked";

#[derive(Default)]
enum Stage {
    #[default]
    Idle,
    Card {
        furni_id: Option<i32>,
        access: Access,
        dialog: Dialog,
    },
    Opening,
    Opened {
        contents: Contents,
        dialog: Dialog,
        placed_seen: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Close,
    Open,
    ReturnGift,
    Profile,
    KeepInRoom,
    PlaceInRoom,
    PutInInventory,
}

#[derive(Default)]
pub struct Presents {
    stage: Stage,
    sender: Sender,
    composer: Composer,
    painter: PicturePainter,
    head: Vec<Quad>,
    gift: Vec<Quad>,
    drawn_epoch: Option<u64>,
    furni_revision: u64,
}

impl ModuleDef<Client> for Presents {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Gift cards of the presents in the room and what is found inside them")
        .deps(&["game_furni"])
        .packets(&["PresentOpened"])
        .layer(94);
}

pub fn has_card(data: &StuffData) -> bool {
    Sender::of(data).name.is_some() || !sender::message(data).is_empty()
}

fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" | "close_button" => Some(Click::Close),
        "open_gift_button" => Some(Click::Open),
        "give_gift_button" => Some(Click::ReturnGift),
        "avatar_image_region" | "message_from" => Some(Click::Profile),
        "keep_in_room_button" => Some(Click::KeepInRoom),
        "place_in_room_button" => Some(Click::PlaceInRoom),
        "put_in_inventory_button" => Some(Click::PutInInventory),
        _ => None,
    })
}

fn furni_exists(state: &State, id: i32) -> bool {
    state.furni.floor.contains_key(&id) || state.furni.wall.contains_key(&id)
}

fn centred(mut window: Window, state: &mut State) -> Dialog {
    window.center(state.screen.size());
    let mut dialog = Dialog::open(window, state);
    fit_to_content(&mut dialog.window);
    dialog
}

fn select(ctx: &mut Ctx, item: OwnedItem) {
    let target = match item {
        OwnedItem::Pet(id) => {
            let units = &ctx.state.units.map;
            let Some((&index, _)) = units.iter().find(|(_, u)| u.info.kind == UnitKind::Pet && u.info.web_id == id) else { return };
            Target::Unit(index)
        }
        OwnedItem::Floor(id) | OwnedItem::Wall(id) => Target::Furni(id),
    };
    ctx.state.selected = Some(target);
    ctx.emit(Event::Selected(Some(target)));
}

impl Presents {
    fn dialog_mut(&mut self) -> Option<&mut Dialog> {
        match &mut self.stage {
            Stage::Card { dialog, .. } | Stage::Opened { dialog, .. } => Some(dialog),
            Stage::Idle | Stage::Opening => None,
        }
    }

    fn hide(&mut self) {
        self.stage = match std::mem::take(&mut self.stage) {
            Stage::Idle | Stage::Card { .. } => Stage::Idle,
            Stage::Opening | Stage::Opened { .. } => Stage::Opening,
        };
    }

    fn show_placed(&mut self, ctx: &mut Ctx, furni_id: i32) {
        let Some(data) = ctx.state.furni.floor.get(&furni_id).map(|furni| furni.object.data.clone()) else { return };
        let access = if actions::is_owner(ctx.state, furni_id) { Access::Owner } else { Access::Visitor };
        self.show_card(ctx, Some(furni_id), &data, access);
    }

    fn show_card(&mut self, ctx: &mut Ctx, furni_id: Option<i32>, data: &StuffData, access: Access) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.sender = Sender::of(data);
        let card = Card { sender: &self.sender, message: &sender::message(data), access };
        let gamedata = &boot.gamedata;
        let window = card::build(&boot.content.ui.gifts.present.root, &gamedata.texts, &gamedata.variables, &card);
        self.stage = Stage::Card { furni_id, access, dialog: centred(window, ctx.state) };
        self.drawn_epoch = None;
    }

    fn show_contents(&mut self, ctx: &mut Ctx, opened: &PresentOpened) {
        if !matches!(self.stage, Stage::Opening | Stage::Opened { .. }) {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(contents) = Contents::of(opened, &boot.gamedata, &boot.content.products) else { return };
        let window = opened::build(&boot.content.ui.gifts.present_opened.root, &boot.gamedata.texts, &self.sender, &contents);
        let dialog = centred(window, ctx.state);
        if let Some(item) = contents.placed.item.filter(|_| contents.placed.in_room) {
            select(ctx, item);
        }
        self.stage = Stage::Opened { contents, dialog, placed_seen: false };
        self.drawn_epoch = None;
    }

    fn open(&mut self, ctx: &mut Ctx) {
        let Stage::Card { furni_id: Some(furni_id), access: Access::Owner, .. } = self.stage else { return };
        self.stage = Stage::Opening;
        ctx.post(&PresentOpen { object_id: furni_id });
        ctx.emit(Event::PresentOpening { furni_id });
    }

    fn return_gift(&self, ctx: &mut Ctx) {
        ctx.emit(Event::GiveGift { receiver: self.sender.name.clone() });
        let action = if matches!(self.stage, Stage::Card { .. }) { RETURN_FROM_CARD } else { RETURN_FROM_OPENED };
        ctx.send("EventLog", |w| {
            w.str(TRACKING_CATEGORY).str(TRACKING_TYPE).str(action).str("").int(0);
        });
    }

    fn place_in_room(&mut self, ctx: &mut Ctx) {
        if let Stage::Opened { contents, .. } = &self.stage
            && !contents.placed.in_room
            && let Some(item) = contents.placed.item
        {
            ctx.emit(Event::PlaceOwnedItem(item));
        }
        self.stage = Stage::Idle;
    }

    fn put_in_inventory(&mut self, ctx: &mut Ctx) {
        if let Stage::Opened { contents, .. } = &self.stage
            && contents.placed.in_room
        {
            match (contents.placed.item, contents.placed.id) {
                (Some(OwnedItem::Pet(id)), _) => ctx.post(&RemovePetFromFlat(id)),
                (_, Some(id)) if ctx.state.furni.floor.contains_key(&id) => actions::pickup(ctx, Target::Furni(id)),
                _ => {}
            }
        }
        self.stage = Stage::Idle;
    }

    fn act(&mut self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Close | Click::KeepInRoom => self.stage = Stage::Idle,
            Click::Open => self.open(ctx),
            Click::ReturnGift => self.return_gift(ctx),
            Click::Profile => {
                if let Some(name) = &self.sender.name {
                    ctx.post(&GetExtendedProfileByName(name.clone()));
                }
            }
            Click::PlaceInRoom => self.place_in_room(ctx),
            Click::PutInInventory => self.put_in_inventory(ctx),
        }
    }

    fn follow_furni(&mut self, state: &mut State) {
        if self.furni_revision == state.furni.revision {
            return;
        }
        self.furni_revision = state.furni.revision;
        match &mut self.stage {
            Stage::Card { furni_id: Some(id), .. } if !furni_exists(state, *id) => self.stage = Stage::Idle,
            Stage::Opened { contents, dialog, placed_seen } => {
                let Some(id) = contents.placed.id.filter(|_| contents.placed.in_room) else { return };
                let present = furni_exists(state, id);
                if *placed_seen && !present {
                    contents.placed.in_room = false;
                    opened::show_choices(&mut dialog.window, contents);
                    dialog.window.arrange();
                    fit_to_content(&mut dialog.window);
                }
                *placed_seen = present;
            }
            _ => {}
        }
    }

    fn draw_pictures(&mut self, state: &mut State) {
        let epoch = state.assets.epoch();
        if self.drawn_epoch == Some(epoch) {
            return;
        }
        self.head.clear();
        self.gift.clear();
        let complete = match &self.stage {
            Stage::Opened { contents, .. } => self.painter.paint(state, &contents.picture, GIFT_IMAGE_SIZE, &mut self.gift),
            _ => true,
        };
        self.drawn_epoch = (self.draw_head(state) && complete).then_some(epoch);
    }

    fn draw_head(&mut self, state: &mut State) -> bool {
        let Some(boot) = state.boot.as_ref().filter(|_| self.sender.name.is_some() && !self.sender.figure.is_empty()) else { return true };
        let figure = parse_figure(&self.sender.figure);
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let size = faces.head(&mut self.composer, &figure, &mut self.head);
        let faces_ready = faces.pin(&mut self.composer, &figure);
        if !self.head.is_empty()
            && let Stage::Card { dialog, .. } | Stage::Opened { dialog, .. } = &mut self.stage
        {
            card::place_avatar(&mut dialog.window, &self.sender, size);
        }
        faces_ready
    }
}

impl Module<Client> for Presents {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match PresentOpened::parse(r) {
            Ok(opened) => self.show_contents(ctx, &opened),
            Err(e) => log::warn!("{name}: {e}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::Present } => self.show_placed(ctx, furni_id),
            Event::OpenInventoryPresent(ref data) => self.show_card(ctx, None, data, Access::Stored),
            Event::FurniWidget { widget: FurniWidget::EcotronBox, .. } => self.hide(),
            Event::RoomEntered { .. } | Event::RoomLeft => self.stage = Stage::Idle,
            _ => {
                let Some(dialog) = self.dialog_mut() else { return };
                if let Some(click) = dialog.clicked(&ctx.state.ui, event).and_then(|path| classify(&path)) {
                    self.act(ctx, click);
                }
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.follow_furni(ctx.state);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.dialog_mut().is_none() {
            return;
        }
        let state = &mut *ctx.state;
        self.draw_pictures(state);
        let (Stage::Card { dialog, .. } | Stage::Opened { dialog, .. }, Some(boot)) = (&mut self.stage, state.boot.as_ref()) else {
            return;
        };
        let mut images: Vec<(&str, &[Quad])> = Vec::with_capacity(2);
        if !self.head.is_empty() {
            images.push((AVATAR_IMAGE, &self.head));
        }
        images.push((GIFT_IMAGE, &self.gift));
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&images)
            .window(&mut dialog.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_map_to_present_actions() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", "element_list", "button_list", "open_gift_button"])), Some(Click::Open));
        assert_eq!(classify(&path(&["", "avatar_image_region", "avatar_image"])), Some(Click::Profile));
        assert_eq!(classify(&path(&["", "header_button_close"])), Some(Click::Close));
        assert_eq!(classify(&path(&["", "gift_card"])), None);
    }

    #[test]
    fn hiding_while_a_present_opens_keeps_waiting_for_its_contents() {
        let mut presents = Presents { stage: Stage::Opening, ..Presents::default() };
        presents.hide();
        assert!(matches!(presents.stage, Stage::Opening));
        presents.stage = Stage::Card { furni_id: Some(1), access: Access::Owner, dialog: Dialog::new(Window::new(Default::default())) };
        presents.hide();
        assert!(matches!(presents.stage, Stage::Idle));
    }
}
