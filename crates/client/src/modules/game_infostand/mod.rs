use framework::{Manifest, Module, ModuleDef};
use ui::window::{Context, Window};

use crate::engine::pick::Target;
use crate::furni_image::{FurniImages, FurniLook};
use crate::host::{Client, Ctx, Event, Frame, Placement};
use crate::modules::game_furni::actions;
use crate::windows::WindowPainter;

const DESKTOP: (i32, i32) = (1348, 641);
const CONTAINER: (i32, i32, i32, i32) = (1143, 331, 200, 300);
const BOTTOM_MARGIN: i32 = 47;
const RIGHT_GAP: i32 = DESKTOP.0 - (CONTAINER.0 + CONTAINER.2);
const BOTTOM_GAP: i32 = DESKTOP.1 - (CONTAINER.1 + CONTAINER.3) + BOTTOM_MARGIN;
const TEXT_SPACER: i32 = 5;
const BORDER_PADDING: i32 = 20;
const BORDER_COLOR: (u32, u32) = (4013373, 4281545523);
const BUILDER_CLUB_COLOR: (u32, u32) = (3349504, 4283710744);
const TEMP_COLOR: (u32, u32) = (1321796, 4281289835);
const SPACERS: [&str; 4] = ["images_spacer", "owner_spacer", "group_details_spacer", "furni_details_spacer"];
const MAX_CLUB_FURNI_ID: i32 = i32::MAX;
const MIN_CLUB_FURNI_ID: i32 = MAX_CLUB_FURNI_ID - 65535;
const MAX_TEMP_FURNI_ID: i32 = MIN_CLUB_FURNI_ID - 1;
const MIN_TEMP_FURNI_ID: i32 = MAX_TEMP_FURNI_ID - 16383;
const ROOM_CONTROLLER: i32 = 1;
const GUILD_ADMIN: i32 = 3;
const MODERATOR: i32 = 5;
const POLICY_CONTROLLER: i32 = 1;
const POLICY_EVERYBODY: i32 = 2;
const USE_BUTTON: &str = "infostand.use.button.enabled";
const BUTTONS: [&str; 9] =
    ["move", "rotate", "pickup", "save_branding_configuration", "use", "wired_inspect", "label_settings", "recolor", "relink"];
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
    "bcw_icon",
];
#[derive(Default)]
pub struct Infostand {
    window: Option<Window>,
    target: Option<Target>,
    images: FurniImages,
    quads: Vec<render::Quad>,
    pickup: Pickup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Pickup {
    #[default]
    None,
    Eject,
    Full,
}

#[derive(Debug, Clone, Copy)]
struct Rights {
    room_owner: bool,
    level: i32,
    any_controller: bool,
}

struct FurniData {
    id: i32,
    name: String,
    wall: bool,
    stickie: bool,
    usage_policy: i32,
    owner_id: i32,
    owner_name: String,
    is_owner: bool,
    rights: Rights,
}

impl FurniData {
    fn of(ctx: &Ctx, boot: &crate::host::Boot, target: Target) -> Option<Self> {
        let furnidata = &boot.gamedata.furnidata;
        let (id, wall, class, info, usage_policy, owner_id, owner_name) = match target {
            Target::Furni(id) => {
                let f = ctx.state.furni.floor.get(&id)?;
                (
                    id,
                    false,
                    f.class.clone(),
                    furnidata.floor(f.object.type_id)?,
                    f.object.usage_policy,
                    f.object.owner_id,
                    f.object.owner_name.clone(),
                )
            }
            Target::WallItem(id) => {
                let f = ctx.state.furni.wall.get(&id)?;
                (id, true, f.class.clone(), furnidata.wall(f.type_id)?, f.usage_policy, f.owner_id, f.owner_name.clone())
            }
            Target::Unit(_) => return None,
        };
        let name = match class.strip_prefix("poster") {
            Some(n) if wall => boot.gamedata.texts.get(&format!("poster_{}_name", n.trim())).unwrap_or_default(),
            _ => info.name.to_string(),
        };
        let room = ctx.state.room.as_ref();
        let me = ctx.state.me.as_ref();
        Some(Self {
            id,
            name,
            wall,
            stickie: class.contains("post_it"),
            usage_policy,
            owner_id,
            owner_name,
            is_owner: me.is_some_and(|m| m.id == owner_id),
            rights: Rights {
                room_owner: room.is_some_and(|r| r.rights.owner),
                level: room.map_or(0, |r| r.rights.controller),
                any_controller: me.is_some_and(|m| m.security_level >= MODERATOR),
            },
        })
    }
}

impl ModuleDef<Client> for Infostand {
    const MANIFEST: Manifest = Manifest::new("game_infostand").describe("Furniture info and actions").deps(&["game_furni"]).layer(91);
}

impl Infostand {
    fn open(&mut self, ctx: &mut Ctx, target: Target) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(data) = FurniData::of(ctx, &boot, target) else {
            self.close();
            return;
        };
        let mut window = Window::new(boot.content.ui.furni_view.root.clone()).in_context(Context::Widgets);
        for name in HIDDEN {
            window.show(name, false);
        }
        window.show("name_extra_text", false);
        let (border_color, spacer_color) = match data.id {
            MIN_CLUB_FURNI_ID..=MAX_CLUB_FURNI_ID => BUILDER_CLUB_COLOR,
            MIN_TEMP_FURNI_ID..=MAX_TEMP_FURNI_ID => TEMP_COLOR,
            _ => BORDER_COLOR,
        };
        if let Some(border) = window.node_mut("info_border") {
            border.color = Some(border_color & 0xFF_FFFF);
        }
        for spacer in SPACERS {
            if let Some(n) = window.node_mut(spacer) {
                n.color = Some(spacer_color & 0xFF_FFFF);
            }
        }
        window.caption("name_text", data.name.clone());
        if let Some(name) = window.node_mut("name_text") {
            name.visible = true;
            name.rect.h = crate::windows::text_height(&boot.content.ui, &mut ctx.state.text, name) + TEXT_SPACER;
        }
        let owner = data.owner_id != 0;
        window.show("owner_region", owner);
        window.show("owner_spacer", owner);
        if owner {
            window.caption("owner_name", data.owner_name.clone());
            window.show("owner_link", true);
            window.show("temp_icon", false);
        }
        let rights = data.rights;
        let controller = rights.level >= ROOM_CONTROLLER;
        let can_move = controller || data.is_owner || rights.room_owner || rights.any_controller;
        let can_rotate = can_move && !data.wall;
        let can_use = boot.gamedata.variables.get(USE_BUTTON).is_some_and(|v| matches!(v.as_str(), "1" | "true"))
            && (data.usage_policy == POLICY_EVERYBODY || (data.usage_policy == POLICY_CONTROLLER && controller));
        let pickup = if data.stickie {
            Pickup::None
        } else if data.is_owner || rights.any_controller {
            Pickup::Full
        } else if rights.room_owner || rights.level >= GUILD_ADMIN {
            Pickup::Eject
        } else {
            Pickup::None
        };
        for button in BUTTONS {
            let visible = match button {
                "move" => can_move,
                "rotate" => can_rotate,
                "use" => can_use,
                "pickup" => pickup != Pickup::None,
                _ => false,
            };
            window.show(button, visible);
        }
        let key = if pickup == Pickup::Eject { "infostand.button.eject" } else { "infostand.button.pickup" };
        if let Some(text) = boot.gamedata.texts.get(key) {
            window.caption("pickup", text);
        }
        window.show("button_list", can_move || can_rotate || pickup != Pickup::None || can_use);
        crate::windows::autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        window.arrange();
        Self::fit(&mut window);
        window.arrange();
        self.pickup = pickup;
        self.window = Some(window);
        self.target = Some(target);
    }

    fn fit(window: &mut Window) {
        let Some(list) = window.node_mut("infostand_element_list") else { return };
        list.rect.h = list.extent;
        let list_h = list.rect.h;
        let buttons_w = window
            .node_mut("button_list")
            .filter(|b| b.visible)
            .map(|b| {
                let w = b.children.iter().filter(|c| c.visible).map(|c| c.rect.x + c.rect.w).max().unwrap_or(0);
                b.rect.w = w;
                w
            })
            .unwrap_or(0);
        let Some(border) = window.node_mut("info_border") else { return };
        border.rect.h = list_h + BORDER_PADDING;
        let border_w = border.rect.w;
        let width = border_w.max(buttons_w);
        window.root.rect.w = width;
        for child in &mut window.root.children {
            child.rect.x = width - child.rect.w;
        }
    }

    fn close(&mut self) {
        self.window = None;
        self.target = None;
    }

    fn act(&mut self, ctx: &mut Ctx, button: &str) {
        let Some(target) = self.target else { return };
        match (button, target) {
            ("use", t) => actions::use_object(ctx, t),
            ("rotate", Target::Furni(id)) => actions::rotate(ctx, id),
            ("move", t) => actions::start_move(ctx, t),
            ("pickup", t) => {
                if self.pickup != Pickup::None {
                    actions::pickup(ctx, t);
                }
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
        window.origin = (state.screen.width as i32 - RIGHT_GAP - b.w - b.x, state.screen.height as i32 - BOTTOM_GAP - b.h - b.y);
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
                WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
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
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
