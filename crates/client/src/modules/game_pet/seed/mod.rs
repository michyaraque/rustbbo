mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::animation::Fading;
use ui::layout::Node;
use ui::window::Window;

use super::{PetRequest, fill, fit, set_content, titled};
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::modules::game_furni::actions::{PLANT_SEED_LOGIC, is_owner, logic_of};
use crate::widgets::context_menu::bubble::{Bubble, Click, Shown};
use crate::widgets::context_menu::locate;
use crate::windows::WindowPainter;
use crate::windows::dialog::{Dialog, named};

const NAME_NODE: &str = "furni_name";
const NAME_KEY: &str = "furni.mnstr_seed.name";
const SEED_CATEGORY: i32 = 19;
const PICTURES: [&str; 2] = ["preview_image_bg", "preview_image"];
const PICTURE_ASSET: &str = "bitmap_asset_name";
const USE: &str = "use";
const SAVE: &str = "save_button";
const CLOSERS: [&str; 2] = ["header_button_close", "cancel_text"];

struct Seed<T> {
    furni_id: i32,
    shown: T,
}

#[derive(Default)]
pub struct PlantSeeds {
    menu: Option<Seed<Bubble>>,
    confirmation: Option<Seed<Dialog>>,
}

impl ModuleDef<Client> for PlantSeeds {
    const MANIFEST: Manifest = Manifest::new("game_pet_seed")
        .views(views::VIEWS)
        .describe("Planting the seeds of monster plants")
        .deps(&["game_furni"])
        .autoload(44)
        .layer(92);
}

fn show_pictures(content: &mut Node) {
    for name in PICTURES {
        let Some(picture) = content.find_mut(name) else { continue };
        if let Some(asset) = picture.var(PICTURE_ASSET).map(Box::from) {
            picture.kind = "static_bitmap".into();
            picture.vars.insert("asset_uri".into(), asset);
        }
    }
}

fn confirmation(state: &mut State, furni_id: i32) -> Option<Window> {
    let boot = state.boot.clone()?;
    let furni = boot.gamedata.furnidata.floor(state.furni.floor.get(&furni_id)?.object.type_id)?;
    if furni.special_type != SEED_CATEGORY {
        return None;
    }
    let ui = &boot.content.ui;
    let mut window = titled(&ui.use_product_frame.root, "name", &furni.name);
    let mut content = ui.pets.products.seed.root.clone();
    show_pictures(&mut content);
    set_content(&mut window, content);
    fill(&mut window, &["description"], "productName", &furni.name);
    fit(&mut window, state);
    Some(window)
}

impl PlantSeeds {
    fn open_menu(&mut self, ctx: &mut Ctx, furni_id: i32) {
        self.menu = None;
        if logic_of(ctx.state, furni_id) != Some(PLANT_SEED_LOGIC) || !is_owner(ctx.state, furni_id) {
            return;
        }
        let now_ms = ctx.time() * 1000.0;
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let title = boot.gamedata.texts.get(NAME_KEY).unwrap_or_default();
        let menu = Bubble::new(&ui.pets.products.seed_menu.root, &ui.minimized_menu.root, Fading::Fades, now_ms).titled(NAME_NODE, title);
        self.menu = Some(Seed { furni_id, shown: menu.sized(ctx.state) });
    }

    fn confirm(&mut self, ctx: &mut Ctx, furni_id: i32) {
        self.menu = None;
        if !is_owner(ctx.state, furni_id) {
            return;
        }
        if let Some(window) = confirmation(ctx.state, furni_id) {
            self.confirmation = Some(Seed { furni_id, shown: Dialog::new(window) });
        }
    }

    fn click_menu(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(menu) = self.menu.as_mut() else { return };
        if let Some(Click::Button(button)) = menu.shown.clicked(ctx.state, x, y) {
            let furni_id = menu.furni_id;
            self.menu = None;
            if button == USE {
                self.confirm(ctx, furni_id);
            }
        }
    }

    fn answer(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(open) = self.confirmation.as_mut() else { return };
        let Some(path) = open.shown.handle(&ctx.state.ui, event) else { return };
        if named(&path, SAVE) {
            let furni_id = open.furni_id;
            ctx.send("UseFurniture", |w| {
                w.int(furni_id).int(0);
            });
            self.confirmation = None;
        } else if CLOSERS.iter().any(|name| named(&path, name)) {
            self.confirmation = None;
        }
    }
}

impl Module<Client> for PlantSeeds {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Selected(Some(Target::Furni(id))) => return self.open_menu(ctx, id),
            Event::Selected(_) => self.menu = None,
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.menu = None;
                self.confirmation = None;
            }
            Event::Pet(PetRequest::PlantSeed { furni_id }) => return self.confirm(ctx, furni_id),
            Event::Hover { x, y } => {
                if let Some(menu) = self.menu.as_mut() {
                    menu.shown.hover(ctx.state, x as i32, y as i32);
                }
            }
            _ => {}
        }
        self.answer(ctx, event);
        if let Event::Click { x, y } = *event {
            self.click_menu(ctx, x as i32, y as i32);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now_ms = ctx.time() * 1000.0;
        let present = |state: &State, id: i32| state.furni.floor.contains_key(&id);
        self.menu.take_if(|menu| {
            if !present(ctx.state, menu.furni_id) {
                return true;
            }
            let place = locate::floor_furni(ctx.state, menu.furni_id);
            place.is_some_and(|place| menu.shown.draw(ctx.state, frame, place, now_ms) == Shown::Gone)
        });
        self.confirmation.take_if(|open| !present(ctx.state, open.furni_id));
        let Some(open) = self.confirmation.as_mut() else { return };
        open.shown.place(ctx);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut open.shown.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_of_the_layout_are_drawn_from_their_assets() {
        let mut picture = Node { name: PICTURES[0].into(), kind: "bitmap".into(), ..Node::default() };
        picture.vars.insert(PICTURE_ASSET.into(), "plant_seed_preview_bg_png".into());
        let mut content = Node { children: vec![picture], ..Node::default() };
        show_pictures(&mut content);
        assert_eq!(content.children[0].var("asset_uri"), Some("plant_seed_preview_bg_png"));
        assert_eq!(&*content.children[0].kind, "static_bitmap");
    }
}
