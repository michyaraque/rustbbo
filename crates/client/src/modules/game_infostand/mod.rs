use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use crate::engine::pick::Target;
use crate::engine::text::{FontFace, Style};
use crate::furni_image::{FurniImages, FurniLook};
use crate::host::{Client, Ctx, Event, Frame, Placement};
use crate::windows::WindowPainter;

const MARGIN: i32 = 10;
const NAME_SPACER: i32 = 5;
const PANEL_COLOR: u32 = 0x3D3D3D;
const BUTTON_PADDING: i32 = 16;
const BUTTON_SPACING: i32 = 6;
const BOTTOM: i32 = 110;
const HIDDEN: [&str; 14] = [
    "wired_chest_elements",
    "nft_indicator",
    "group_details_spacer",
    "group_details_container",
    "expiration_text",
    "purchase_buttons",
    "furni_details_spacer",
    "chest_item_count",
    "furni_details_text",
    "custom_variables",
    "save_branding_configuration",
    "wired_inspect",
    "label_settings",
    "owner_link",
];
const FLOOR_ACTIONS: [&str; 4] = ["move", "rotate", "pickup", "use"];
const WALL_ACTIONS: [&str; 2] = ["pickup", "use"];

#[derive(Default)]
pub struct Infostand {
    window: Option<Window>,
    target: Option<Target>,
    images: FurniImages,
    quads: Vec<render::Quad>,
}

impl ModuleDef<Client> for Infostand {
    const MANIFEST: Manifest = Manifest::new("game_infostand").describe("Furniture info and actions").deps(&["game_furni"]).layer(91);
}

impl Infostand {
    fn open(&mut self, ctx: &mut Ctx, target: Target) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let furnidata = &boot.gamedata.furnidata;
        let info = match target {
            Target::Furni(id) => ctx.state.furni.floor.get(&id).and_then(|f| furnidata.floor(f.object.type_id)),
            Target::WallItem(id) => ctx.state.furni.wall.get(&id).and_then(|f| furnidata.wall(f.type_id)),
            Target::Unit(_) => None,
        };
        let Some(info) = info else {
            self.close();
            return;
        };
        let mut window = Window::new(boot.content.ui.furni_view.root.clone());
        for name in HIDDEN {
            window.show(name, false);
        }
        window.caption("name_text", info.name.to_string());
        window.show("name_extra_text", false);
        if let Some(boot) = ctx.state.boot.clone()
            && let Some(name) = window.node_mut("name_text")
        {
            name.rect.h = crate::windows::text_height(&boot.content.ui, &mut ctx.state.text, name) + NAME_SPACER;
        }
        window.caption("owner_name", "");
        window.show("owner_region", false);
        window.show("owner_spacer", false);
        let actions: &[&str] = if matches!(target, Target::Furni(_)) { &FLOOR_ACTIONS } else { &WALL_ACTIONS };
        let names: Vec<String> = window
            .root
            .children
            .iter()
            .find(|c| &*c.name == "button_list")
            .map(|l| l.children.iter().map(|b| b.name.to_string()).collect())
            .unwrap_or_default();
        for name in names {
            let visible = actions.contains(&name.as_str());
            window.show(&name, visible);
        }
        if let Some(list) = window.node_mut("button_list") {
            for b in list.children.iter_mut().filter(|b| b.visible) {
                let label = Style::new(FontFace::Volter, 9, 0);
                let (width, height) = (ctx.state.text.width(label, &b.caption).round() as i32 + BUTTON_PADDING, b.rect.h);
                b.resize(width, height);
            }
            list.vars.insert("spacing".into(), BUTTON_SPACING.to_string().into());
        }
        if let Some(border) = window.node_mut("info_border") {
            border.color = Some(PANEL_COLOR);
        }
        window.arrange();
        if let Some(border) = window.root.children.first_mut()
            && let Some(list) = border.children.iter().find(|c| &*c.name == "infostand_element_list").map(|l| l.rect)
        {
            border.rect.h = list.y + list.h + MARGIN;
        }
        window.arrange();
        let width = window.root.children.iter().filter(|c| c.visible).map(|c| c.rect.w).max().unwrap_or(0);
        window.root.rect.w = width;
        for child in &mut window.root.children {
            child.rect.x = width - child.rect.w;
        }
        self.window = Some(window);
        self.target = Some(target);
    }

    fn close(&mut self) {
        self.window = None;
        self.target = None;
    }

    fn act(&mut self, ctx: &mut Ctx, button: &str) {
        let Some(target) = self.target else { return };
        match (button, target) {
            ("use", Target::Furni(id) | Target::WallItem(id)) => ctx.send("UseFurniture", |w| {
                w.int(id).int(0);
            }),
            ("rotate", Target::Furni(id)) => {
                if let Some(f) = ctx.state.furni.floor.get(&id) {
                    let (x, y, dir) = (f.object.x, f.object.y, (f.object.direction / 45 + 2) % 8);
                    ctx.send("MoveObject", |w| {
                        w.int(id).int(x).int(y).int(dir);
                    });
                }
            }
            ("move", Target::Furni(id)) => ctx.state.placing = Some(Placement::Move(id)),
            ("pickup", Target::Furni(id)) => {
                ctx.send("PickupObject", |w| {
                    w.int(2).int(id).bool(false);
                });
                self.close();
            }
            ("pickup", Target::WallItem(id)) => {
                ctx.send("PickupObject", |w| {
                    w.int(1).int(id).bool(false);
                });
                self.close();
            }
            _ => {}
        }
    }
}

impl Module<Client> for Infostand {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Selected(Some(t @ (Target::Furni(_) | Target::WallItem(_)))) => self.open(ctx, t),
            Event::Selected(_) | Event::RoomEntered { .. } => self.close(),
            Event::TileClicked { x, y } => {
                let Some(Placement::Move(id)) = ctx.state.placing else { return };
                ctx.state.placing = None;
                if let Some(f) = ctx.state.furni.floor.get(&id) {
                    let dir = f.object.direction / 45;
                    ctx.send("MoveObject", |w| {
                        w.int(id).int(x).int(y).int(dir);
                    });
                }
            }
            Event::Hover { x, y } => {
                if let Some(w) = self.window.as_mut() {
                    w.hover(x as i32, y as i32, false);
                }
            }
            Event::Click { x, y } => {
                let Some(path) = self.window.as_ref().and_then(|w| w.hit(x as i32, y as i32)) else { return };
                match path.last().map(String::as_str) {
                    Some("") if path.iter().any(|p| p == "info_border") => self.close(),
                    Some(button) => {
                        let button = button.to_string();
                        self.act(ctx, &button);
                    }
                    None => {}
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(window), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) else { return };
        let b = window.root.rect;
        window.origin =
            (state.screen.width as i32 - b.w.min(state.screen.width as i32) - MARGIN, state.screen.height as i32 - b.h - BOTTOM);
        if let Some(Target::Furni(id)) = self.target {
            let list = window
                .root
                .children
                .first()
                .map(|border| (border.rect, border.children.iter().find(|c| &*c.name == "infostand_element_list").map(|l| l.rect)));
            let image = window.root.find_mut("image_container").map(|n| n.rect);
            let (left, top) = window.origin;
            if let (Some((border, Some(list))), Some(image)) = (list, image) {
                let center =
                    [(left + border.x + list.x + image.x + image.w / 2) as f32, (top + border.y + list.y + image.y + image.h / 2) as f32];
                WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                    .window(window, &mut state.ui_rects);
                if let Some(f) = state.furni.floor.get(&id) {
                    self.quads.clear();
                    self.images.preview(
                        &mut state.assets,
                        &boot.gamedata,
                        FurniLook { class: &f.class, state: f.state.state, color: f.state.color_id },
                        center,
                        &mut self.quads,
                    );
                    for q in &self.quads {
                        frame.overlay.push(*q);
                    }
                }
                return;
            }
        }
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui_rects);
    }
}
