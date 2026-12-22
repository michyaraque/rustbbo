mod simple;
mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::layout::{Node, localize};
use ui::window::{Context, Window};

use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const OK_BUTTON: &str = "_alert_button_ok";
const CANCEL_BUTTON: &str = "_alert_button_cancel";
const BUTTON_LIST: &str = "_alert_button_list";
const UNUSED_BUTTONS: [&str; 2] = ["_alert_button_cancel", "_alert_button_custom"];
const DESCRIPTION: &str = "DESCRIPTION";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Ok,
    Cancel,
}

fn classify(path: &[String]) -> Option<Answer> {
    path.iter().find_map(|p| match p.as_str() {
        "_alert_button_ok" | "close_button" => Some(Answer::Ok),
        "_alert_button_cancel" | "header_button_close" => Some(Answer::Cancel),
        _ => None,
    })
}

struct Dialog {
    window: Window,
    placed: bool,
    simple: bool,
    modal: bool,
    on_ok: Option<ConfirmAction>,
}

#[derive(Default)]
pub struct Alerts {
    open: Vec<Dialog>,
}

impl ModuleDef<Client> for Alerts {
    const MANIFEST: Manifest = Manifest::new("client_alert").views(views::VIEWS).describe("Alert and confirm dialogs").autoload(15).layer(200);
}

fn build(template: &Node, alert: &Alert, text: impl Fn(&str) -> String) -> Window {
    let mut root = template.clone();
    root.set_caption(&text(&alert.title));
    if let Some(summary) = root.find_tag_mut(DESCRIPTION) {
        summary.caption = text(&alert.summary);
    }
    if matches!(alert.kind, AlertKind::Alert | AlertKind::ModalAlert | AlertKind::AlertThen(_))
        && let Some(list) = root.find_mut(BUTTON_LIST)
    {
        list.children.retain(|c| !UNUSED_BUTTONS.contains(&&*c.name));
    }
    if let AlertKind::ConfirmLabelled { ok, cancel, .. } = &alert.kind {
        for (name, label) in [(OK_BUTTON, Some(ok)), (CANCEL_BUTTON, cancel.as_ref())] {
            if let (Some(button), Some(label)) = (root.find_mut(name), label) {
                button.set_caption(&text(label));
            }
        }
    }
    let mut window =
        if alert.kind == AlertKind::ModalAlert { crate::windows::modal::window(root) } else { Window::new(root).in_context(Context::Popups) };
    window.arrange();
    window
}

impl Module<Client> for Alerts {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::Alert(alert) => {
                let Some(boot) = ctx.state.boot.clone() else { return };
                let ui = &boot.content.ui;
                let texts = &boot.gamedata.texts;
                let text = |t: &str| localize(t, |k| texts.get(k));
                let on_ok = match alert.kind {
                    AlertKind::ConfirmThen(action) | AlertKind::AlertThen(action) | AlertKind::ConfirmLabelled { action, .. } | AlertKind::SimpleThen { action, .. } => Some(action),
                    _ => None,
                };
                let (window, simple) = match &alert.kind {
                    AlertKind::Alert | AlertKind::ModalAlert | AlertKind::AlertThen(_) => (build(&ui.alert.root, alert, text), false),
                    AlertKind::Confirm | AlertKind::ConfirmThen(_) | AlertKind::ConfirmLabelled { .. } => (build(&ui.confirm.root, alert, text), false),
                    AlertKind::Simple { subtitle } | AlertKind::SimpleThen { subtitle, .. } => {
                        (simple::build(&ui.simple_alert.root, &text(&alert.title), &text(subtitle), text(&alert.summary)), true)
                    }
                };
                let modal = alert.kind == AlertKind::ModalAlert;
                self.open.push(Dialog { window, placed: false, simple, modal, on_ok });
            }
            Event::ConfirmWithdrawn(action) => self.open.retain(|dialog| dialog.on_ok != Some(*action)),
            Event::Hover { x, y } => {
                if let Some(top) = self.open.last_mut() {
                    top.window.hover(*x as i32, *y as i32, false);
                }
            }
            Event::Click { x, y } => {
                let (x, y) = (*x as i32, *y as i32);
                let Some(top) = self.open.last() else { return };
                if !top.window.accepts(&ctx.state.ui, x, y) {
                    return;
                }
                let Some(answer) = top.window.hit(x, y).and_then(|p| classify(&p)) else { return };
                match (answer, top.on_ok) {
                    (Answer::Ok, Some(action)) => ctx.emit(Event::Confirmed(action)),
                    (Answer::Cancel, Some(action)) => ctx.emit(Event::Dismissed(action)),
                    _ => {}
                }
                self.open.pop();
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.open.is_empty() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let state = &mut *ctx.state;
        let screen = state.screen.size();
        for dialog in &mut self.open {
            if !dialog.placed {
                crate::windows::autosize(&mut dialog.window, ui, &mut state.text);
                if dialog.simple {
                    simple::resize(&mut dialog.window, screen.1);
                }
                if dialog.modal {
                    crate::windows::modal::fit(&mut dialog.window, screen);
                } else {
                    dialog.window.center(screen);
                }
                dialog.placed = true;
            }
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut dialog.window, &mut state.ui);
            if dialog.modal {
                state.ui.activate(dialog.window.id());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_answer_the_dialog() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["_alert_frame", "_alert_button_list", "_alert_button_ok"])), Some(Answer::Ok));
        assert_eq!(classify(&path(&["_alert_frame", "header_button_close"])), Some(Answer::Cancel));
        assert_eq!(classify(&path(&["_alert_frame"])), None);
        assert_eq!(classify(&path(&["", "list", "list_bottom", "close_button"])), Some(Answer::Ok));
    }
}
