mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::OpenMysteryTrophy;
use ui::window::Window;

use super::actions;
use super::dialog::Dialog;
use super::field::Field;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_mystery_trophy";
const INPUT: &str = "input";
const LINE_BREAK: &str = "\r";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Open,
    Cancel,
    Input,
}

fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "ok" => Some(Click::Open),
        "cancel" | "header_button_close" => Some(Click::Cancel),
        INPUT => Some(Click::Input),
        _ => None,
    })
}

struct Open {
    furni_id: i32,
    dialog: Dialog,
    inscription: Field,
}

#[derive(Default)]
pub struct MysteryTrophies {
    open: Option<Open>,
}

impl ModuleDef<Client> for MysteryTrophies {
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Engraving and opening of trophy mystery boxes").deps(&["game_furni"]).layer(96);
}

impl MysteryTrophies {
    fn show(&mut self, state: &mut State, furni_id: i32) {
        if !actions::is_owner(state, furni_id) {
            return;
        }
        let Some(boot) = state.boot.clone() else { return };
        let open = self.open.get_or_insert_with(|| Open {
            furni_id,
            dialog: Dialog::centered(Window::new(boot.content.ui.furni_dialogs.trophy.mystery.root.clone()), state),
            inscription: Field::new(NAME, INPUT),
        });
        open.furni_id = furni_id;
        open.dialog.window.visible = true;
    }
}

impl Open {
    fn hide(&mut self, state: &mut State) {
        self.inscription.leave(state);
        self.dialog.window.visible = false;
    }
}

impl Module<Client> for MysteryTrophies {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            &Event::FurniWidget { furni_id, widget: FurniWidget::MysteryTrophy } => return self.show(ctx.state, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => {
                if let Some(open) = self.open.take() {
                    open.inscription.leave(ctx.state);
                }
                return;
            }
            Event::Submit { focus } if focus.is(NAME, INPUT) => {
                if let Some(focus) = ctx.state.focus.as_mut() {
                    focus.insert(LINE_BREAK);
                }
                return;
            }
            _ => {}
        }
        let Some(open) = self.open.as_mut() else { return };
        match open.dialog.clicked(&ctx.state.ui, event).and_then(|path| classify(&path)) {
            Some(Click::Open) => {
                ctx.post(&OpenMysteryTrophy { furni_id: open.furni_id, inscription: open.inscription.text().into() });
                open.hide(ctx.state);
            }
            Some(Click::Cancel) => open.hide(ctx.state),
            Some(Click::Input) => open.inscription.focus(ctx.state),
            None => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if let Some(open) = self.open.as_mut() {
            open.inscription.sync(&mut open.dialog.window, ctx.state);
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
    fn clicks_answer_the_dialog() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["mysterytrophy_main_container", "ok"])), Some(Click::Open));
        assert_eq!(classify(&path(&["mysterytrophy_main_container", "cancel", "cancel"])), Some(Click::Cancel));
        assert_eq!(classify(&path(&["mysterytrophy_main_container", "input_border", "input"])), Some(Click::Input));
        assert_eq!(classify(&path(&["mysterytrophy_main_container"])), None);
    }
}
