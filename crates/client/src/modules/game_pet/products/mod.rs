mod confirmation;
mod customize;
mod request;
mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::animation::Fading;

use self::confirmation::{Answer, Confirmation, classify};
use self::customize::USE_BUTTON;
pub use self::request::ProductUse;
use self::request::Target as Usable;
use super::preview::PreviewPainter;
use super::{PetRequest, room_pet};
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::widgets::context_menu::bubble::{Bubble, Click, Shown};
use crate::widgets::context_menu::locate;
use crate::windows::WindowPainter;

struct ProductBubble {
    index: i32,
    using: ProductUse,
    bubble: Bubble,
}

#[derive(Default)]
pub struct PetProducts {
    bubbles: Vec<ProductBubble>,
    confirmation: Option<Confirmation>,
    painter: PreviewPainter,
}

impl ModuleDef<Client> for PetProducts {
    const MANIFEST: Manifest = Manifest::new("game_pet_products")
        .views(views::VIEWS)
        .describe("Using shampoos, hair styles, saddles and plant products on pets")
        .deps(&["game_avatar", "game_furni"])
        .autoload(44)
        .layer(92);
}

fn bubble(state: &mut State, using: &ProductUse, usable: Usable, now_ms: f64) -> Option<Bubble> {
    let boot = state.boot.clone()?;
    let ui = &boot.content.ui;
    let (unit, _) = room_pet(state, usable.index)?;
    let button = using.product.map_or(USE_BUTTON, |product| product.button(usable.saddle));
    let bubble = Bubble::new(&ui.pets.products.menu.root, &ui.minimized_menu.root, Fading::Stays, now_ms)
        .named(&unit.info.name)
        .showing(Some(button));
    Some(bubble.sized(state))
}

impl PetProducts {
    fn show_menus(&mut self, ctx: &mut Ctx, using: ProductUse) {
        self.confirmation = None;
        self.bubbles.clear();
        let now_ms = ctx.time() * 1000.0;
        for usable in using.targets(ctx.state) {
            if let Some(bubble) = bubble(ctx.state, &using, usable, now_ms) {
                self.bubbles.push(ProductBubble { index: usable.index, using, bubble });
            }
        }
    }

    fn requested(&mut self, ctx: &mut Ctx, request: &PetRequest) {
        if let PetRequest::Breed { .. } = request {
            self.confirmation = None;
        }
        if let Some(using) = ProductUse::of(ctx.state, request) {
            self.show_menus(ctx, using);
        }
    }

    fn click_menus(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let clicked = self.bubbles.iter_mut().find_map(|shown| Some((shown.bubble.clicked(ctx.state, x, y)?, shown.index, shown.using)));
        if let Some((Click::Button(_), index, using)) = clicked {
            self.bubbles.clear();
            if let Some(confirmation) = Confirmation::open(ctx.state, &using, index) {
                self.confirmation = Some(confirmation);
            }
        }
    }

    fn answer(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(open) = self.confirmation.as_mut() else { return };
        let Some(answer) = open.dialog.handle(&ctx.state.ui, event).and_then(|path| classify(&path)) else { return };
        match answer {
            Answer::ShowPet => {
                let target = Some(Target::Unit(open.index));
                ctx.state.selected = target;
                ctx.emit(Event::Selected(target));
            }
            Answer::Use => {
                ctx.post(&open.message());
                self.confirmation = None;
            }
            Answer::Close => self.confirmation = None,
        }
    }

    fn draw_menus(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        self.bubbles.retain_mut(|shown| {
            if !shown.using.source.is_available(state) || state.units.get(shown.index).is_none() {
                return false;
            }
            let Some(place) = locate::unit(state, shown.index) else { return true };
            shown.bubble.draw(state, frame, place, now_ms) == Shown::Kept
        });
    }
}

impl Module<Client> for PetProducts {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Pet(ref request) => return self.requested(ctx, request),
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.bubbles.clear();
                self.confirmation = None;
            }
            Event::Selected(_) => self.bubbles.clear(),
            Event::Hover { x, y } => {
                self.bubbles.iter_mut().for_each(|shown| shown.bubble.hover(ctx.state, x as i32, y as i32));
            }
            _ => {}
        }
        self.answer(ctx, event);
        if let Event::Click { x, y } = *event {
            self.click_menus(ctx, x as i32, y as i32);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_menus(ctx, frame);
        self.confirmation.take_if(|open| open.is_outdated(ctx.state));
        let Some(open) = self.confirmation.as_mut() else { return };
        open.dialog.place(ctx);
        let state = &mut *ctx.state;
        open.preview.refresh(&mut self.painter, state);
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&[open.preview.bitmap()])
            .window(&mut open.dialog.window, &mut state.ui);
    }
}
