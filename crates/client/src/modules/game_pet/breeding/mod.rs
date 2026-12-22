mod menus;
mod nest;
mod plants;
mod result;
mod success;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    BreedPets, BreedingOutcome, BreedingState, ConfirmBreedingRequest, ConfirmBreedingResult, NestBreedingSuccess, PetBreeding,
    PetBreedingResult, PetLevelUpdate, PetStatusUpdate,
};
use proto::wire::{Reader, WireResult};

use self::menus::BreedMenus;
use self::nest::NestDialog;
use self::plants::{Asked, PlantsDialog};
use self::result::ResultDialog;
use self::success::SuccessDialog;
use super::preview::{Preview, PreviewPainter};
use super::products::ProductUse;
use super::{PetRequest, index_of};
use crate::engine::pick::Target;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame, Placement, State};
use crate::modules::game_furni::actions;
use crate::modules::game_furni::widget::OwnedItem;
use crate::windows::WindowPainter;
use crate::windows::dialog::Dialog;

const NAME: &str = "game_pet_breeding";
const NOBODY: i32 = -1;

#[derive(Default)]
pub struct PetBreedings {
    menus: BreedMenus,
    plants: Option<PlantsDialog>,
    result: Option<ResultDialog>,
    nest: Option<NestDialog>,
    success: Option<SuccessDialog>,
    awaiting: Option<ConfirmAction>,
    painter: PreviewPainter,
}

impl ModuleDef<Client> for PetBreedings {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Breeding monster plants and nest pets")
        .deps(&["game_avatar", "game_furni"])
        .packets(&[
            "PetBreeding",
            "PetBreedingResult",
            "ConfirmBreedingRequest",
            "ConfirmBreedingResult",
            "NestBreedingSuccess",
            "PetStatusUpdate",
            "PetLevelUpdate",
        ])
        .autoload(44)
        .layer(95);
}

fn alert(ctx: &mut Ctx, kind: AlertKind, title: &str, summary: &str) {
    ctx.emit(Event::Alert(Alert { kind, title: format!("${{{title}}}"), summary: format!("${{{summary}}}") }));
}

fn nest_alert(ctx: &mut Ctx, reason: &str) {
    let text = |part: &str| format!("breedpets.confirmation.alert.{reason}.{part}");
    let kind = AlertKind::Simple { subtitle: format!("${{{}}}", text("head")) };
    alert(ctx, kind, "breedpets.confirmation.alert.title", &text("desc"));
}

fn paint(ctx: &mut Ctx, frame: &mut Frame, painter: &mut PreviewPainter, dialog: &mut Dialog, previews: &mut [Preview]) {
    dialog.place(ctx);
    let state = &mut *ctx.state;
    previews.iter_mut().for_each(|preview| preview.refresh(painter, state));
    let Some(boot) = state.boot.as_ref() else { return };
    let bitmaps: Vec<_> = previews.iter().map(Preview::bitmap).collect();
    WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
        .with_bitmaps(&bitmaps)
        .window(&mut dialog.window, &mut state.ui);
}

impl PetBreedings {
    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "PetBreeding" => self.breeding(ctx, PetBreeding::parse(r)?),
            "PetBreedingResult" => {
                let result = PetBreedingResult::parse(r)?;
                self.result = ResultDialog::open(ctx.state, result);
            }
            "ConfirmBreedingRequest" => {
                let request = ConfirmBreedingRequest::parse(r)?;
                if let Some(open) = NestDialog::open(ctx.state, &request) {
                    self.nest = Some(open);
                }
            }
            "ConfirmBreedingResult" => self.nest_answered(ctx, ConfirmBreedingResult::parse(r)?.outcome),
            "NestBreedingSuccess" => {
                let success = NestBreedingSuccess::parse(r)?;
                if let Some(open) = SuccessDialog::open(ctx.state, success) {
                    self.success = Some(open);
                }
            }
            "PetStatusUpdate" => self.menus.forget(PetStatusUpdate::parse(r)?.room_index),
            "PetLevelUpdate" => self.menus.forget(PetLevelUpdate::parse(r)?.room_index),
            _ => {}
        }
        Ok(())
    }

    fn breeding(&mut self, ctx: &mut Ctx, breeding: PetBreeding) {
        let ids = [breeding.own_pet_id, breeding.other_pet_id];
        let indexes = ids.map(|id| index_of(ctx.state, id).unwrap_or(NOBODY));
        match breeding.state {
            Some(BreedingState::Start) => self.ask(ctx.state, indexes, Asked::ByMe),
            Some(BreedingState::Request) => self.ask(ctx.state, indexes, Asked::ByOwner),
            Some(BreedingState::Accept) => self.close_plants(indexes),
            Some(BreedingState::Cancel) => {
                self.close_plants(indexes);
                self.stop_awaiting(ctx);
                alert(ctx, AlertKind::Alert, "breedpets.cancel.notification.title", "breedpets.cancel.notification.text");
                if !indexes.contains(&NOBODY) {
                    ctx.post(&BreedPets { state: BreedingState::Cancel, pet_id: ids[0], other_pet_id: ids[1] });
                }
            }
            None => {}
        }
    }

    fn ask(&mut self, state: &mut State, indexes: [i32; 2], asked: Asked) {
        if let Some(open) = PlantsDialog::open(state, indexes, asked) {
            self.plants = Some(open);
        }
    }

    fn close_plants(&mut self, indexes: [i32; 2]) {
        self.plants.take_if(|open| open.is_for(indexes));
    }

    fn stop_awaiting(&mut self, ctx: &mut Ctx) {
        if let Some(action) = self.awaiting.take() {
            ctx.emit(Event::ConfirmWithdrawn(action));
        }
    }

    fn nest_answered(&mut self, ctx: &mut Ctx, outcome: BreedingOutcome) {
        match outcome {
            BreedingOutcome::Success => self.close_nest(ctx.state),
            BreedingOutcome::InvalidName => {
                nest_alert(ctx, "name.invalid");
                if let Some(open) = self.nest.as_mut() {
                    open.enable();
                }
            }
            BreedingOutcome::NoNestFound => {
                nest_alert(ctx, "nonest");
                self.close_nest(ctx.state);
            }
            BreedingOutcome::PetsMissing => {
                nest_alert(ctx, "petsmissing");
                self.close_nest(ctx.state);
            }
            BreedingOutcome::Unknown(_) => {}
        }
    }

    fn close_nest(&mut self, state: &mut State) {
        self.nest = None;
        if state.focus.as_ref().is_some_and(|focus| focus.owner == NAME) {
            state.focus = None;
        }
    }

    fn close_all(&mut self, ctx: &mut Ctx) {
        self.menus.clear();
        self.plants = None;
        self.result = None;
        self.success = None;
        self.close_nest(ctx.state);
        self.stop_awaiting(ctx);
    }

    fn answer_plants(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(open) = self.plants.as_mut() else { return };
        let Some(answer) = open.dialog.handle(&ctx.state.ui, event).and_then(|path| plants::classify(&path)) else { return };
        let Some(open) = self.plants.take() else { return };
        let [pet_id, other_pet_id] = open.plants.map(|plant| plant.pet_id);
        let state = match answer {
            plants::Answer::Breed => BreedingState::Start,
            plants::Answer::Accept => BreedingState::Accept,
            plants::Answer::Cancel => BreedingState::Cancel,
        };
        ctx.post(&BreedPets { state, pet_id, other_pet_id });
        if answer == plants::Answer::Breed && open.needs_agreement() {
            self.stop_awaiting(ctx);
            let action = ConfirmAction::AwaitBreeding { pet_id, other_pet_id };
            self.awaiting = Some(action);
            let (title, text) = ("breedpets.confirmation.notification.title", "breedpets.confirmation.notification.text");
            alert(ctx, AlertKind::ConfirmThen(action), title, text);
        }
    }

    fn answer_result(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(open) = self.result.as_mut() else { return };
        let Some(answer) = open.dialog.handle(&ctx.state.ui, event).and_then(|path| result::classify(&path)) else { return };
        match answer {
            result::Answer::Close => self.result = None,
            result::Answer::Place(at) => {
                open.placing = Some(open.seed_id(at));
                ctx.emit(Event::PlaceOwnedItem(OwnedItem::Floor(open.seed_id(at))));
            }
            result::Answer::PickUp(at) => actions::pickup(ctx, Target::Furni(open.seed_id(at))),
            result::Answer::ShowSeed(at) if open.is_placed(at) => {
                let target = Some(Target::Furni(open.seed_id(at)));
                ctx.state.selected = target;
                ctx.emit(Event::Selected(target));
            }
            result::Answer::ShowSeed(at) => ctx.emit(Event::ShowOwnedItem(OwnedItem::Floor(open.seed_id(at)))),
        }
    }

    fn answer_nest(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(open) = self.nest.as_mut() else { return };
        let Some(answer) = open.dialog.handle(&ctx.state.ui, event).and_then(|path| nest::classify(&path)) else { return };
        match answer {
            nest::Answer::Name => {
                if !ctx.state.focus.as_ref().is_some_and(|focus| focus.owner == NAME) {
                    ctx.state.focus = Some(open.focus(NAME));
                }
            }
            nest::Answer::Cancel => {
                ctx.post(&open.cancellation());
                self.close_nest(ctx.state);
            }
            nest::Answer::Breed => match open.confirmation() {
                Some(confirmation) => {
                    ctx.post(&confirmation);
                    open.disable();
                }
                None => nest_alert(ctx, "name.required"),
            },
        }
    }

    fn answer_success(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(open) = self.success.as_mut() else { return };
        if open.dialog.handle(&ctx.state.ui, event).is_some_and(|path| success::closes(&path)) {
            self.success = None;
        }
    }

    fn forget_outdated(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        self.plants.take_if(|open| open.is_outdated(state));
        if self.nest.as_ref().is_some_and(|open| open.is_outdated(state)) {
            self.close_nest(state);
        }
        let Some(open) = self.result.as_mut() else { return };
        if let Some(item) = open.placing.take()
            && matches!(state.placing, Some(Placement::Inventory { item: placed, .. }) if placed == -item)
        {
            self.result = None;
            return;
        }
        open.sync(state);
    }
}

impl Module<Client> for PetBreedings {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Pet(PetRequest::Breed { pet_id }) => {
                self.plants = None;
                return self.menus.show(ctx, pet_id);
            }
            Event::Pet(ref request) => {
                if ProductUse::of(ctx.state, request).is_some() {
                    self.plants = None;
                }
                return;
            }
            Event::RoomEntered { .. } | Event::RoomLeft => return self.close_all(ctx),
            Event::Selected(_) => return self.menus.clear(),
            Event::Confirmed(action) if self.awaiting == Some(action) => self.awaiting = None,
            Event::Dismissed(action @ ConfirmAction::AwaitBreeding { pet_id, other_pet_id }) if self.awaiting == Some(action) => {
                self.awaiting = None;
                ctx.post(&BreedPets { state: BreedingState::Cancel, pet_id, other_pet_id });
            }
            Event::Hover { x, y } => self.menus.hover(ctx.state, x as i32, y as i32),
            _ => {}
        }
        self.answer_plants(ctx, event);
        self.answer_result(ctx, event);
        self.answer_nest(ctx, event);
        self.answer_success(ctx, event);
        if let Event::Click { x, y } = *event
            && let Some(indexes) = self.menus.chosen(ctx.state, x as i32, y as i32)
        {
            self.ask(ctx.state, indexes, Asked::ByMe);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.forget_outdated(ctx);
        if let Some(open) = self.nest.as_mut() {
            open.sync_name(ctx.state.focus.as_ref(), NAME);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now_ms = ctx.time() * 1000.0;
        self.menus.draw(ctx.state, frame, now_ms);
        let painter = &mut self.painter;
        if let Some(open) = self.plants.as_mut() {
            paint(ctx, frame, painter, &mut open.dialog, &mut open.previews);
        }
        if let Some(open) = self.result.as_mut() {
            paint(ctx, frame, painter, &mut open.dialog, &mut open.previews);
        }
        if let Some(open) = self.nest.as_mut() {
            paint(ctx, frame, painter, &mut open.dialog, &mut open.previews);
        }
        if let Some(open) = self.success.as_mut() {
            paint(ctx, frame, painter, &mut open.dialog, std::slice::from_mut(&mut open.preview));
        }
    }
}
