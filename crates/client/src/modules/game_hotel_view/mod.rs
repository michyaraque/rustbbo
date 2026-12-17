use framework::{Manifest, Module, ModuleDef};
use proto::messages::NavigatorSettings;
use proto::wire::Reader;
use ui::layout::Node;
use ui::window::{Context, Window};

use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const TIMING_VARIABLE: &str = "landing.view.bgtiming";
const BACKGROUNDS: [&str; 9] = [
    "background_back",
    "background_front",
    "background_gradient_top",
    "background_hotel_top",
    "background_gradient",
    "background_right",
    "background_horizon",
    "background_left",
    "background_left_bottom",
];
const HIDDEN: [&str; 1] = ["warning"];

#[derive(Default)]
pub struct HotelView {
    window: Option<Window>,
    active: bool,
    timing: String,
}

impl ModuleDef<Client> for HotelView {
    const MANIFEST: Manifest = Manifest::new("game_hotel_view")
        .describe("Hotel view shown outside rooms")
        .autoload(36)
        .packets(&["NavigatorSettings", "CurrentTimingCode"])
        .layer(1);
}

fn prefix(code: &str) -> String {
    if code.is_empty() { String::new() } else { format!("{code}.") }
}

impl HotelView {
    fn activate(&mut self, ctx: &mut Ctx) {
        self.active = true;
        if self.window.is_none() {
            let Some(boot) = ctx.state.boot.as_ref() else { return };
            let mut root: Node = boot.content.ui.hotel_view.root.clone();
            for name in HIDDEN {
                if let Some(n) = root.find_mut(name) {
                    n.visible = false;
                }
            }
            self.window = Some(Window::new(root).in_context(Context::Widgets));
            self.timing = boot.gamedata.variables.get(TIMING_VARIABLE).unwrap_or_default();
        }
        let timing = self.timing.clone();
        ctx.send("GetCurrentTimingCode", |w| {
            w.str(&timing);
        });
    }

    fn apply_timing(&mut self, ctx: &Ctx, code: &str) {
        let (Some(window), Some(boot)) = (self.window.as_mut(), ctx.state.boot.as_ref()) else { return };
        let variables = &boot.gamedata.variables;
        let p = prefix(code);
        for name in BACKGROUNDS {
            let Some(node) = window.root.find_mut(name) else { continue };
            if variables.get(&format!("landing.view.{p}{name}.visible")).as_deref() == Some("false") {
                node.visible = false;
                continue;
            }
            node.visible = true;
            if let Some(uri) = variables.get(&format!("landing.view.{p}{name}.uri")).filter(|u| !u.is_empty()) {
                node.vars.insert("asset_uri".into(), uri.into());
            }
        }
    }
}

impl Module<Client> for HotelView {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "NavigatorSettings" => {
                if let Ok(s) = NavigatorSettings::parse(r)
                    && s.room_to_enter <= 0
                {
                    self.activate(ctx);
                }
            }
            "CurrentTimingCode" => {
                let (Ok(scheduling), Ok(code)) = (r.string(), r.string()) else { return };
                if scheduling == self.timing {
                    self.apply_timing(ctx, &code);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::RoomEntered { .. } => self.active = false,
            Event::RoomLeft => self.activate(ctx),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.active || ctx.state.room.is_some() {
            return;
        }
        let state = &mut *ctx.state;
        let (Some(window), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) else { return };
        let (w, h) = (state.screen.width as i32, state.screen.height as i32);
        if (window.root.rect.w, window.root.rect.h) != (w, h) {
            window.root.resize(w, h);
            window.arrange();
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
