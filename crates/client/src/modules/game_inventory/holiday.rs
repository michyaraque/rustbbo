use proto::messages::{PetRequestResult, SendPetToHoliday};
use ui::layout::Node;
use ui::window::Window;

use super::Inventory;
use crate::content::localization::Params;
use crate::host::{Alert, AlertKind, Ctx, Event, Frame, State};
use crate::windows::{WindowPainter, modal};

const TITLE: (&str, &str) = ("inventory.pets.sendtoholiday.title", "Send your pet to holiday?");
const DESCRIPTION: (&str, &str) = ("inventory.pets.sendtoholiday.description", "Send this pet on holiday permanently?");
const FAILED: (&str, &str) = ("inventory.pets.sendtoholiday.error", "Your pet could not be sent on holiday.");
const BUTTON: (&str, &str) = ("inventory.pets.sendtoholiday.button", "Send to holiday");
const CREDITS: (&str, &str) = ("inventory.trading.info.creditvalue", "%value% credits");
const MESSAGE: &str = "message";
const ICON: &str = "holiday_icon";
const ICON_ASSET: &str = "notif_image_pet_holiday_100_png";
const OK: &str = "ok";
const BUTTON_GAP: i32 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Send,
    Close,
}

struct Confirmation {
    window: Window,
    pet_id: i32,
    screen: (i32, i32),
}

#[derive(Default)]
pub struct Holiday {
    credits: Option<i32>,
    leaving: Vec<i32>,
    confirmation: Option<Confirmation>,
}

impl Holiday {
    pub fn is_leaving(&self, pet_id: i32) -> bool {
        self.leaving.contains(&pet_id)
    }
}

pub(super) fn text(state: &State, (key, default): (&str, &str)) -> String {
    state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_else(|| default.to_string())
}

fn message(name: &str, description: &str, credits: Option<String>) -> String {
    let mut message = format!("{name}\n\n{description}");
    if let Some(credits) = credits {
        message.push_str("\n\n");
        message.push_str(&credits);
    }
    message
}

fn fit_message(dialog: &mut Node) {
    let bottom = |name: &str| dialog.find(name).map_or(0, |node| node.rect.y + node.rect.h);
    let Some(top) = dialog.find(OK).map(|ok| ok.rect.y) else { return };
    let grown = bottom(MESSAGE).max(bottom(ICON)) + BUTTON_GAP - top;
    let (width, height) = (dialog.rect.w, dialog.rect.h + grown);
    dialog.resize(width, height);
}

fn classify(path: &[String]) -> Option<Answer> {
    path.iter().rev().find_map(|name| match name.as_str() {
        OK => Some(Answer::Send),
        "cancel" | "header_button_close" => Some(Answer::Close),
        _ => None,
    })
}

impl Inventory {
    pub(super) fn holiday_credits(&mut self, ctx: &Ctx, credits: i32) {
        self.holiday.credits = Some(credits);
        self.refresh_pets(ctx);
    }

    pub(super) fn holiday_button(&self, ctx: &Ctx) -> Option<String> {
        let pet = self.pets.selected_pet()?;
        let offered = self.holiday.credits.is_some() && pet.room.is_none() && !self.holiday.is_leaving(pet.id);
        offered.then(|| text(ctx.state, BUTTON))
    }

    pub(super) fn ask_holiday(&mut self, ctx: &mut Ctx) {
        if self.holiday.confirmation.is_some() || self.holiday_button(ctx).is_none() {
            return;
        }
        let (Some(pet), Some(credits), Some(boot)) = (self.pets.selected_pet(), self.holiday.credits, ctx.state.boot.clone()) else {
            return;
        };
        let state = &mut *ctx.state;
        let mut root = boot.content.ui.pets.holiday.root.clone();
        root.set_caption(&text(state, TITLE));
        let credits = (credits > 0).then(|| text(state, CREDITS).fill_param("value", &credits.to_string()));
        if let Some(node) = root.find_mut(MESSAGE) {
            node.caption = message(&pet.name, &text(state, DESCRIPTION), credits);
        }
        if let Some(icon) = root.find_mut(ICON) {
            icon.kind = "static_bitmap".into();
            icon.vars.insert("asset_uri".into(), ICON_ASSET.into());
        }
        let mut window = Window::new(root);
        crate::windows::autosize(&mut window, &boot.content.ui, &mut state.text);
        fit_message(&mut window.root);
        self.holiday.confirmation = Some(Confirmation { window: modal::window(window.root.into_node()), pet_id: pet.id, screen: (0, 0) });
    }

    pub(super) fn holiday_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(open) = self.holiday.confirmation.as_ref() else { return false };
        let Some(answer) = open.window.hit(x, y).and_then(|path| classify(&path)) else { return true };
        let pet_id = open.pet_id;
        self.holiday.confirmation = None;
        if answer == Answer::Send && self.pets.get(pet_id).is_some_and(|pet| pet.room.is_none()) && !self.holiday.is_leaving(pet_id) {
            ctx.post(&SendPetToHoliday(pet_id));
            self.holiday.leaving.push(pet_id);
            self.refresh_pets(ctx);
        }
        true
    }

    pub(super) fn holiday_hover(&mut self, x: i32, y: i32) {
        if let Some(open) = self.holiday.confirmation.as_mut() {
            open.window.hover(x, y, false);
        }
    }

    pub(super) fn holiday_answered(&mut self, ctx: &mut Ctx, result: PetRequestResult) {
        let Some(at) = self.holiday.leaving.iter().position(|&id| id == result.pet_id) else { return };
        self.holiday.leaving.swap_remove(at);
        if result.success {
            self.pets.leave(result.pet_id);
            self.pet_rooms.remove(&result.pet_id);
        } else {
            let (title, summary) = (text(ctx.state, TITLE), text(ctx.state, FAILED));
            ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title, summary }));
        }
        self.refresh_pets(ctx);
    }

    pub(super) fn draw_holiday(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(open) = self.holiday.confirmation.as_mut() else { return };
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let screen = state.screen.size();
        if screen != open.screen {
            open.screen = screen;
            modal::fit(&mut open.window, screen);
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut open.window, &mut state.ui);
        state.ui.activate(open.window.id());
    }
}

#[cfg(test)]
mod tests {
    use ui::skin::Rect;

    use super::*;

    #[test]
    fn the_message_names_the_pet_and_its_value() {
        assert_eq!(message("Biscuit", "Send it?", None), "Biscuit\n\nSend it?");
        assert_eq!(message("Biscuit", "Send it?", Some("5 credits".into())), "Biscuit\n\nSend it?\n\n5 credits");
    }

    #[test]
    fn the_dialog_grows_until_its_text_fits_over_the_buttons() {
        let node = |name: &str, y, h| Node { name: name.into(), rect: Rect::new(0, y, 50, h), ..Node::default() };
        let mut dialog = Node { children: vec![node(ICON, 20, 79), node(MESSAGE, 20, 120), node(OK, 110, 28)], ..node("frame", 0, 180) };
        fit_message(&mut dialog);
        assert_eq!(dialog.rect.h, 180 + 140 + BUTTON_GAP - 110);
    }

    #[test]
    fn only_the_ok_button_sends_the_pet() {
        let path = |name: &str| vec!["".to_string(), "pet_holiday_confirm".to_string(), name.to_string()];
        assert_eq!(classify(&path("ok")), Some(Answer::Send));
        assert_eq!(classify(&path("header_button_close")), Some(Answer::Close));
        assert_eq!(classify(&path("message")), None);
    }
}
