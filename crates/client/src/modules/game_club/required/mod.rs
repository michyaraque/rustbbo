mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;
use ui::window::Window;

use crate::host::{Client, Ctx, Event, Frame};
use crate::session::club::open_center;
use crate::windows::WindowPainter;
use crate::windows::dialog::{Dialog, named};
use crate::windows::html_texts::HtmlTexts;

const BODY: &str = "bodytext";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Requirement {
    Hopper,
    Gate,
}

impl Requirement {
    fn from_code(code: i32) -> Option<Self> {
        match code {
            2 => Some(Self::Hopper),
            3 => Some(Self::Gate),
            _ => None,
        }
    }

    fn key(self, part: &str) -> String {
        let furni = match self {
            Self::Hopper => "viphopper",
            Self::Gate => "gate",
        };
        format!("{furni}.viprequired.{part}")
    }
}

#[derive(Default)]
pub struct ClubRequired {
    view: Option<(Dialog, HtmlTexts)>,
}

impl ModuleDef<Client> for ClubRequired {
    const MANIFEST: Manifest = Manifest::new("game_club_required")
        .views(views::VIEWS)
        .describe("Notice shown by furni that only club members can use")
        .deps(&["game_club"])
        .autoload(46)
        .layer(114)
        .packets(&["CustomUserNotification"]);
}

impl ClubRequired {
    fn show(&mut self, ctx: &mut Ctx, requirement: Requirement) {
        if self.view.is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let text = |part: &str| boot.gamedata.texts.get(&requirement.key(part)).unwrap_or_default();
        let mut window = Window::new(ui.club.required.root.clone());
        window.caption("title", text("title"));
        let mut html = HtmlTexts::default();
        html.set(&mut window, ui, &mut ctx.state.text, BODY, &text(BODY));
        crate::windows::autosize(&mut window, ui, &mut ctx.state.text);
        self.view = Some((Dialog::new(window), html));
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
        if named(path, "buy_vip") {
            ctx.emit(open_center());
            self.view = None;
        } else if named(path, "vip_benefits") {
            ctx.emit(Event::ShowClubBenefits);
        } else if named(path, "header_button_close") {
            self.view = None;
        }
    }
}

impl Module<Client> for ClubRequired {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        if let Some(requirement) = r.int().ok().and_then(Requirement::from_code) {
            self.show(ctx, requirement);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some((dialog, _)) = self.view.as_mut() else { return };
        match *event {
            Event::RoomLeft | Event::RoomSessionStarted { .. } => self.view = None,
            Event::Press { x, y } => {
                dialog.press(&ctx.state.ui, x as i32, y as i32);
            }
            Event::Release { .. } => dialog.release(),
            Event::Hover { x, y } => {
                dialog.hover(x as i32, y as i32);
            }
            Event::Click { x, y } => {
                if let Some(path) = dialog.clicked(&ctx.state.ui, x as i32, y as i32) {
                    self.click(ctx, &path);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let (Some((dialog, html)), Some(boot)) = (self.view.as_mut(), ctx.state.boot.clone()) else { return };
        dialog.place(ctx);
        let state = &mut *ctx.state;
        let texts = html.quads(&dialog.window, &mut state.text);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_content(texts)
            .window(&mut dialog.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_club_codes_open_the_notice() {
        assert_eq!([1, 2, 3, 4].map(Requirement::from_code), [None, Some(Requirement::Hopper), Some(Requirement::Gate), None]);
        assert_eq!(Requirement::Gate.key(BODY), "gate.viprequired.bodytext");
    }
}
