mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use crate::engine::browser;
use crate::host::{Client, Ctx, Event, Frame};
use crate::session::activity_points::flag;
use crate::windows::WindowPainter;
use crate::windows::dialog::{Dialog, named};
use crate::windows::html_texts::HtmlTexts;

const ENABLED: &str = "catalog.vip.benefits.enabled";
const CLUB_PAGE: &str = "link.format.club";
const TEXTS: [(&str, &str); 2] = [("benefits_description", "vip.benefits.description"), ("benefits_details", "vip.benefits.details")];
const HTML: &str = "html";
const CLOSE: &str = "header_button_close";

#[derive(Default)]
pub struct Benefits {
    view: Option<(Dialog, HtmlTexts)>,
}

impl ModuleDef<Client> for Benefits {
    const MANIFEST: Manifest = Manifest::new("game_club_benefits")
        .views(views::VIEWS)
        .describe("Window with the benefits of the club")
        .deps(&["game_club"])
        .autoload(45)
        .layer(115);
}

impl Benefits {
    fn show(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        if !flag(&gamedata.variables, ENABLED) {
            browser::open_page(ctx, &gamedata.variables.get(CLUB_PAGE).unwrap_or_default());
            return;
        }
        if self.view.is_some() {
            return;
        }
        let ui = &boot.content.ui;
        let mut window = Window::new(ui.club.benefits.root.clone());
        name_texts(&mut window);
        let mut html = HtmlTexts::default();
        for (name, key) in TEXTS {
            let text = gamedata.texts.get(key).unwrap_or_default();
            html.set(&mut window, ui, &mut ctx.state.text, name, &text);
        }
        crate::windows::autosize(&mut window, ui, &mut ctx.state.text);
        self.view = Some((Dialog::new(window), html));
    }
}

fn name_texts(window: &mut Window) {
    fn collect<'a>(node: &'a mut ui::layout::Node, found: &mut Vec<&'a mut ui::layout::Node>) {
        if &*node.kind == HTML {
            found.push(node);
            return;
        }
        for child in &mut node.children {
            collect(child, found);
        }
    }
    let mut found = Vec::new();
    collect(&mut window.root, &mut found);
    for (node, (name, _)) in found.into_iter().zip(TEXTS) {
        node.name = name.into();
    }
}

impl Module<Client> for Benefits {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::ShowClubBenefits = event {
            self.show(ctx);
            return;
        }
        let Some((dialog, _)) = self.view.as_mut() else { return };
        match *event {
            Event::Press { x, y } => {
                dialog.press(&ctx.state.ui, x as i32, y as i32);
            }
            Event::Release { .. } => dialog.release(),
            Event::Hover { x, y } => {
                dialog.hover(x as i32, y as i32);
            }
            Event::Click { x, y } if dialog.clicked(&ctx.state.ui, x as i32, y as i32).is_some_and(|p| named(&p, CLOSE)) => {
                self.view = None;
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
