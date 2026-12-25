mod cards;
mod texts;
mod views;

use assets::image::decode_png_premultiplied;
use framework::{Manifest, Module, ModuleDef};

use self::cards::{CARDS, Card, Cards, Pointer};
use crate::engine::assets::{AssetStore, Decoded};
use crate::engine::options::RoomLighting;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::session::notification::LIGHT_SETTINGS_LINK;
use crate::windows::view_panel::{Panel, has, is_close};

const VIEW: &str = "new_lights";
const MORE: &str = "more";
const DONE: &str = "done";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Close,
    More,
    Choose(RoomLighting),
}

impl Click {
    fn of(path: &[String]) -> Option<Self> {
        if is_close(path) || has(path, DONE) {
            return Some(Self::Close);
        }
        if has(path, MORE) {
            return Some(Self::More);
        }
        CARDS.iter().find(|card| has(path, card.id)).map(|card| Self::Choose(card.lighting))
    }
}

struct View {
    panel: Panel,
    cards: Cards,
    pointer: Pointer,
}

#[derive(Default)]
pub struct NewLights {
    view: Option<View>,
}

impl ModuleDef<Client> for NewLights {
    const MANIFEST: Manifest = Manifest::new("client_graphics_new_lights")
        .views(views::VIEWS)
        .describe("Shows once how the rooms are lit and lets the player choose")
        .deps(&["game_settings"])
        .autoload(38)
        .layer(119);
}

fn is_time(state: &State) -> bool {
    !state.options.lights_told
        && !state.refuses_lights()
        && !state.loading.visible
        && state.updates.prompt().is_none()
        && state.me.is_some()
        && state.room.as_ref().is_some_and(|room| room.is_ready())
}

fn adopt_pictures(assets: &mut AssetStore) {
    for Card { picture, png, .. } in CARDS {
        match decode_png_premultiplied(png) {
            Ok(image) => assets.keep(picture, Decoded::Image(image)),
            Err(e) => log::warn!("the picture {picture} is not valid: {e}"),
        }
    }
}

impl View {
    fn open(ctx: &mut Ctx) -> Option<Self> {
        let boot = ctx.state.boot.clone()?;
        let state = &mut *ctx.state;
        let captions = texts::for_hotel(state.language_hotel()).captions();
        let window = state.views.window(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &captions)?;
        adopt_pictures(&mut state.assets);
        let panel = Panel::of(ctx, window).measured().centred();
        let cards = Cards::new(ctx.state.lighting(), ctx.time() * 1000.0);
        Some(Self { panel, cards, pointer: Pointer::default() })
    }

    fn point(&mut self, state: &State, event: &Event) {
        match *event {
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let path = Some(&self.panel.window).filter(|window| window.accepts(&state.ui, x, y)).and_then(|window| window.hit(x, y));
                self.pointer.over = path.and_then(|path| match Click::of(&path) {
                    Some(Click::Choose(lighting)) => Some(lighting),
                    _ => None,
                });
            }
            Event::Press { .. } => self.pointer.is_down = true,
            Event::Release { .. } => self.pointer.is_down = false,
            _ => {}
        }
    }
}

impl NewLights {
    fn close(&mut self, state: &mut State) {
        self.view = None;
        CARDS.iter().for_each(|card| state.assets.release(card.picture));
    }
}

impl Module<Client> for NewLights {
    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if self.view.is_none() && is_time(ctx.state) {
            ctx.state.options.lights_told = true;
            self.view = View::open(ctx);
        }
        if let Some(view) = self.view.as_mut() {
            let (chosen, now) = (ctx.state.lighting(), ctx.time() * 1000.0);
            view.cards.follow(&mut view.panel.window, chosen, view.pointer, now, f64::from(dt) * 1000.0);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(view) = self.view.as_mut() else { return };
        view.point(ctx.state, event);
        match view.panel.clicked(&ctx.state.ui, event).and_then(|path| Click::of(&path)) {
            Some(Click::Close) => self.close(ctx.state),
            Some(Click::More) => {
                self.close(ctx.state);
                ctx.emit(Event::ClientLink(LIGHT_SETTINGS_LINK.into()));
            }
            Some(Click::Choose(lighting)) => ctx.state.options.display.lighting = Some(lighting),
            None => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(view) = self.view.as_mut() {
            view.panel.draw(ctx, frame, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_language_has_its_own_words() {
        let hotels = ["es", "de", "fr", "it", "com.br", "nl", "fi", "com.tr", "com"];
        let headlines: HashSet<&str> = hotels.iter().map(|hotel| texts::for_hotel(Some(hotel)).headline).collect();
        assert_eq!(headlines.len(), hotels.len());
    }

    #[test]
    fn each_picture_is_a_way_to_light_the_rooms() {
        let clicked = |name: &str| Click::of(&["new_lights".to_owned(), name.to_owned()]);
        assert_eq!(CARDS.map(|card| clicked(card.id)), RoomLighting::ALL.map(|lighting| Some(Click::Choose(lighting))));
        assert_eq!([clicked(DONE), clicked(MORE), clicked("tip")], [Some(Click::Close), Some(Click::More), None]);
        assert!(CARDS.iter().all(|card| decode_png_premultiplied(card.png).is_ok()));
    }
}
