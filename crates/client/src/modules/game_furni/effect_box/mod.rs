mod views;

use framework::{Manifest, Module, ModuleDef};

use super::actions;
use super::dialog::Dialog;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_effect_box";
const VIEW: &str = "effectbox";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Open,
    Cancel,
}

fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "ok" => Some(Click::Open),
        "cancel" | "header_button_close" => Some(Click::Cancel),
        _ => None,
    })
}

struct Open {
    furni_id: i32,
    dialog: Dialog,
}

#[derive(Default)]
pub struct EffectBoxes {
    open: Option<Open>,
}

impl ModuleDef<Client> for EffectBoxes {
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Confirmation before an effect box is opened").deps(&["game_furni"]).layer(96);
}

impl EffectBoxes {
    fn show(&mut self, state: &mut State, furni_id: i32) {
        if !actions::is_owner(state, furni_id) {
            return;
        }
        match self.open.as_mut() {
            Some(open) => {
                open.furni_id = furni_id;
                open.dialog.window.visible = true;
                state.ui.activate(open.dialog.window.id());
            }
            None => self.open = Dialog::from_view(state, VIEW).map(|dialog| Open { furni_id, dialog }),
        }
    }
}

impl Module<Client> for EffectBoxes {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            &Event::FurniWidget { furni_id, widget: FurniWidget::EffectBox } => return self.show(ctx.state, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => return self.open = None,
            _ => {}
        }
        let Some(open) = self.open.as_mut() else { return };
        let Some(click) = open.dialog.clicked(&ctx.state.ui, event).and_then(|path| classify(&path)) else { return };
        if click == Click::Open {
            ctx.send("UseFurniture", |w| {
                w.int(open.furni_id).int(0);
            });
        }
        open.dialog.window.visible = false;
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
        assert_eq!(classify(&path(&["effectbox_main_container", "", "ok"])), Some(Click::Open));
        assert_eq!(classify(&path(&["effectbox_main_container", "", "cancel", "cancel"])), Some(Click::Cancel));
        assert_eq!(classify(&path(&["effectbox_main_container", "header_button_close"])), Some(Click::Cancel));
        assert_eq!(classify(&path(&["effectbox_main_container"])), None);
    }
}
