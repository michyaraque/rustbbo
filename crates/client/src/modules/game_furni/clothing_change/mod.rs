mod views;

use framework::{Manifest, Module, ModuleDef};

use super::dialog::Dialog;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::imaging::figure_container::Gender;
use crate::modules::game_avatar::editor::clothes::FurniClothes;
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_clothing_change";
const VIEW: &str = "boygirl";
const ROOM_CONTROLLER: i32 = 1;
const DEFAULT_BOY_CLOTHES: &str = "hd-99999-99999.lg-270-62";
const DEFAULT_GIRL_CLOTHES: &str = "hd-99999-99999.ch-630-62.lg-695-62";
const SEPARATOR: char = ',';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Wear(Gender),
    Close,
}

struct Open {
    furni_id: i32,
    dialog: Dialog,
}

#[derive(Default)]
pub struct ClothingChange {
    open: Option<Open>,
}

impl ModuleDef<Client> for ClothingChange {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Choice of the clothes a furni dresses boys and girls with")
        .deps(&["game_furni"])
        .layer(96);
}

fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "Boy" => Some(Click::Wear(Gender::Male)),
        "Girl" => Some(Click::Wear(Gender::Female)),
        "header_button_close" | "close" | "close_btn" => Some(Click::Close),
        _ => None,
    })
}

fn clothes(data: &str, gender: Gender) -> &str {
    let mut parts = data.split(SEPARATOR);
    let (own, default) = match gender {
        Gender::Female => (parts.nth(1), DEFAULT_GIRL_CLOTHES),
        Gender::Male => (parts.next(), DEFAULT_BOY_CLOTHES),
    };
    own.filter(|figure| !figure.is_empty()).unwrap_or(default)
}

fn show(state: &mut State, furni_id: i32) -> Option<Open> {
    if state.controller_level() < ROOM_CONTROLLER || !state.furni.floor.contains_key(&furni_id) {
        return None;
    }
    Dialog::from_view(state, VIEW).map(|dialog| Open { furni_id, dialog })
}

impl Module<Client> for ClothingChange {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::ClothingChange } => {
                if let Some(open) = show(ctx.state, furni_id) {
                    self.open = Some(open);
                }
                return;
            }
            Event::RoomEntered { .. } | Event::RoomLeft => return self.open = None,
            _ => {}
        }
        let Some(open) = self.open.as_mut() else { return };
        let Some(click) = open.dialog.clicked(&ctx.state.ui, event).and_then(|path| classify(&path)) else { return };
        let furni_id = open.furni_id;
        let reopened = match click {
            Click::Wear(gender) => ctx.state.furni.floor.get(&furni_id).map(|furni| FurniClothes {
                id: furni_id,
                figure: clothes(&furni.object.data.state, gender).to_owned(),
                gender,
            }),
            Click::Close => None,
        };
        self.open = None;
        if let Some(clothes) = reopened {
            ctx.emit(Event::EditFurniClothes(clothes));
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(open), Some(boot)) = (self.open.as_mut(), state.boot.as_ref()) else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut open.dialog.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clothes_come_from_the_furni_or_the_defaults() {
        assert_eq!(clothes("ch-1-1,ch-2-2", Gender::Male), "ch-1-1");
        assert_eq!(clothes("ch-1-1,ch-2-2", Gender::Female), "ch-2-2");
        assert_eq!(clothes("ch-1-1", Gender::Female), DEFAULT_GIRL_CLOTHES);
        assert_eq!(clothes("", Gender::Male), DEFAULT_BOY_CLOTHES);
    }

    #[test]
    fn the_buttons_choose_whose_clothes_are_edited() {
        let path = |name: &str| vec!["".to_string(), name.to_string()];
        assert_eq!(classify(&path("Girl")), Some(Click::Wear(Gender::Female)));
        assert_eq!(classify(&path("header_button_close")), Some(Click::Close));
        assert_eq!(classify(&path("")), None);
    }
}
