mod bar;
pub mod licenses;
pub mod me_menu;
pub mod prog_menu;
mod promo;
mod submenu;
mod tint;
mod views;

use avatar::compose::Composer;
use avatar::figure::{FigureEntry, parse_figure};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{PerkAllowances, parse_guest_room_result};
use proto::wire::Reader;
use render::Quad;
use ui::window::Print;

use self::bar::{BarState, BottomBar, Features};
use self::promo::Promos;
use self::tint::tinted;
use crate::additions::AdditionUse;
use crate::engine::extensions::Listing;
use crate::host::{Client, Ctx, Event, Frame, ToolbarIcon};
use crate::imaging::portrait::{FaceIcon, Faces, ICON_SIZE};
use crate::session::unseen::UnseenCategory;
use crate::widgets::spotlight::Source;
use crate::windows::{WindowPainter, fade};

const ME_ICON: &str = "icon_me_menu";
const RECEPTION: &str = "RECEPTION";
const TOGGLE: &str = "TOGGLE";
const TRACKING_CATEGORY: &str = "Toolbar";
const TRACKING_ACTION: &str = "client.toolbar.clicked";
const ME_ICON_BOX: (i32, i32) = (44, 41);
const FEATURES: Features = Features { builders_club: true, games: false, stories: false, camera: false };
const CAMERA_PERK: &str = "CAMERA";
const CAMERA_POSITION: &str = "camera.launch.ui.position";
const BOTTOM_ICONS: &str = "bottom-icons";

#[derive(Default)]
pub struct Toolbar {
    bar: Option<BottomBar>,
    figure: (String, Vec<FigureEntry>),
    composer: Composer,
    head: Vec<Quad>,
    head_ready: Option<u64>,
    additions: u32,
    unseen_revision: Option<(u32, u32)>,
    camera: bool,
    promos: Option<Promos>,
    placed: Option<(Print, (i32, i32))>,
}

fn leave_room(ctx: &mut Ctx, bar: &mut BottomBar) {
    if ctx.state.room.is_some() {
        ctx.send("Quit", |_| {});
        ctx.state.room = None;
        ctx.emit(Event::RoomLeft);
        bar.set_state(BarState::Hotel);
    }
}

impl ModuleDef<Client> for Toolbar {
    const MANIFEST: Manifest =
        Manifest::new("client_toolbar").views(views::VIEWS).describe("Bottom bar with the main icons").autoload(30).layer(95).packets(&["GetGuestRoomResult", "PerkAllowances"]);
}

impl Toolbar {
    fn camera_allowed(ctx: &Ctx, perks: &PerkAllowances) -> bool {
        let position = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(CAMERA_POSITION));
        perks.is_allowed(CAMERA_PERK) && position.as_deref() == Some(BOTTOM_ICONS)
    }

    fn build(&self, ctx: &Ctx) -> Option<BottomBar> {
        let ui = &ctx.state.boot.as_ref()?.content.ui;
        let features = Features { camera: self.camera, ..FEATURES };
        let mut bar = BottomBar::new(ui.bottom_border.root.clone(), ui.bottom_bar.root.clone(), features);
        bar.set_state(Self::state(ctx));
        Some(bar)
    }

    fn state(ctx: &Ctx) -> BarState {
        if ctx.state.room.is_some() { BarState::Room } else { BarState::Hotel }
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some(bar) = self.bar.as_mut() else { return };
        let Some(item) = path.last() else { return };
        if item == "collapse_left" || item == "collapse_right" {
            bar.collapsed = item == "collapse_left";
            bar.wired_menu = ctx.state.wired_menu_button();
            bar.set_state(Self::state(ctx));
            return;
        }
        let Some(icon) = path.iter().rev().find(|n| bar.bar.root.find(n).is_some_and(|n| n.has_tag(TOGGLE))) else { return };
        if let Some(id) = BottomBar::addition(icon) {
            return ctx.emit(Event::Addition(AdditionUse::Icon(id)));
        }
        if icon == RECEPTION {
            leave_room(ctx, bar);
        } else {
            match ToolbarIcon::from_region(icon) {
                Some(icon) => ctx.emit(Event::Toolbar(icon)),
                None => log::info!("toolbar: {icon} is not ported yet"),
            }
        }
        Self::track_click(ctx, icon);
    }

    fn track_click(ctx: &mut Ctx, icon: &str) {
        ctx.send("EventLog", |w| {
            w.str(TRACKING_CATEGORY).str(icon).str(TRACKING_ACTION).str("").int(0);
        });
    }

    fn refresh_unseen(&mut self, ctx: &mut Ctx) {
        let revision = (ctx.state.unseen.revision(), ctx.state.pending.revision());
        if self.unseen_revision == Some(revision) {
            return;
        }
        let (Some(bar), Some(boot)) = (self.bar.as_mut(), ctx.state.boot.clone()) else { return };
        self.unseen_revision = Some(revision);
        let (unseen, pending) = (&ctx.state.unseen, &ctx.state.pending);
        let template = &boot.content.ui.unseen_counter.root;
        bar.set_unseen(ToolbarIcon::Inventory.region(), unseen.inventory_count() as i32, template);
        bar.set_unseen(ToolbarIcon::Games.region(), unseen.count(UnseenCategory::Games) as i32, template);
        bar.set_unseen(ToolbarIcon::Progression.region(), pending.progression(), template);
        bar.set_unseen(ToolbarIcon::MeMenu.region(), pending.me_menu(), template);
        crate::windows::autosize(&mut bar.bar, &boot.content.ui, &mut ctx.state.text);
    }

    fn refresh_additions(&mut self, ctx: &mut Ctx) {
        let revision = ctx.state.additions.toolbar.revision();
        if self.additions == revision {
            return;
        }
        let (Some(bar), Some(boot)) = (self.bar.as_mut(), ctx.state.boot.clone()) else { return };
        self.additions = revision;
        bar.set_additions(ctx.state.additions.toolbar.icons(), &boot.content.ui.unseen_counter.root);
        bar.set_state(Self::state(ctx));
        crate::windows::autosize(&mut bar.bar, &boot.content.ui, &mut ctx.state.text);
    }

    fn me_head(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let (Some(me), Some(boot)) = (state.me.as_ref(), state.boot.as_ref()) else { return };
        let epoch = state.assets.epoch();
        if self.figure.0 != me.figure {
            self.figure = (me.figure.clone(), parse_figure(&me.figure));
        } else if self.head_ready == Some(epoch) {
            return;
        }
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let ready = faces.icon(&mut self.composer, &self.figure.1, FaceIcon::MeMenu, &mut self.head);
        self.head_ready = ready.then_some(epoch);
        let (dx, dy) = ((ME_ICON_BOX.0 - ICON_SIZE) / 2, (ME_ICON_BOX.1 - ICON_SIZE) / 2);
        for q in &mut self.head {
            *q = q.translated(dx as f32, dy as f32);
        }
    }
}

impl Module<Client> for Toolbar {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "PerkAllowances" {
            let Ok(perks) = PerkAllowances::parse(r) else { return };
            self.camera = Self::camera_allowed(ctx, &perks);
            if let Some(bar) = self.bar.as_mut() {
                bar.features.camera = self.camera;
                bar.set_state(Self::state(ctx));
            }
            return;
        }
        let Some(bar) = self.bar.as_mut() else { return };
        if parse_guest_room_result(r).is_ok_and(|result| !result.forward) && ctx.state.room.is_some() {
            bar.wired_menu = ctx.state.wired_menu_button();
            bar.set_state(BarState::Room);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(bar) = self.bar.as_mut() else { return };
        match *event {
            Event::Hover { x, y } => bar.bar.hover(x as i32, y as i32, false),
            Event::Click { x, y } => {
                if let Some(path) = bar.bar.hit(x as i32, y as i32) {
                    self.click(ctx, &path);
                }
            }
            Event::RoomEntered { .. } => {
                bar.wired_menu = ctx.state.wired_menu_button();
                bar.set_state(BarState::Room);
            }
            Event::RoomLeft => bar.set_state(BarState::Hotel),
            Event::LeaveToHotelView => leave_room(ctx, bar),
            Event::WiredMenuButtonChanged => {
                bar.wired_menu = ctx.state.wired_menu_button();
                bar.set_state(Self::state(ctx));
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if self.promos.is_none() {
            self.promos = ctx.state.boot.as_ref().map(|boot| Promos::new(&boot.gamedata.variables));
        }
        if let Some(promos) = self.promos.as_mut() {
            promos.tick(ctx, dt);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.bar.is_none() {
            self.bar = self.build(ctx);
        }
        self.me_head(ctx);
        self.refresh_unseen(ctx);
        self.refresh_additions(ctx);
        let state = &mut *ctx.state;
        let (Some(bar), Some(boot)) = (self.bar.as_mut(), state.boot.as_ref()) else { return };
        bar.place(state.screen.width as i32, state.screen.height as i32);
        state.extensions.set_listing(match (&state.room, state.cinematic.controls_camera()) {
            (None, _) => Listing::LandingView,
            (Some(_), true) => Listing::Cinematic,
            (Some(_), false) => Listing::Room,
        });
        state.hud.toolbar_right = bar.bar.bounds().x + bar.bar.bounds().w;
        state.hud.toolbar_area = bar.area();
        let placed = (bar.bar.root.print(), bar.bar.origin);
        if self.placed != Some(placed) {
            self.placed = Some(placed);
            for icon in ToolbarIcon::ALL {
                state.hud.icons[icon.index()] = bar.bar.rect_of(icon.region()).filter(|r| r.w > 0);
            }
        }
        let bounced = state.hud.bounce.and_then(|(icon, dy)| bar.bar.node_mut(icon.region()).map(|n| (icon, dy, n.rect.y)));
        if let Some((icon, dy, y)) = bounced
            && let Some(node) = bar.bar.node_mut(icon.region())
        {
            node.rect.y = y + dy;
        }
        let ui = &boot.content.ui;
        state.ui.claim_rect(bar.border.bounds(), ui::window::Pointer::Arrow);
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        let look = state.additions.bar;
        let start = painter.out.quads.len();
        painter.paint_tree(&bar.border.root, bar.border.origin);
        if let Some(color) = look.color {
            for (area, color) in tinted(bar.border.bounds(), color) {
                let quad = Quad::sprite(state.screen.white, area.x as f32, area.y as f32, false);
                painter.out.push(quad.scaled(area.w as f32, area.h as f32).tint(color, u8::MAX));
            }
        }
        fade(&mut painter.out.quads[start..], look.transparency);
        let slots = [(ME_ICON, self.head.as_slice())];
        painter.with_bitmaps(&slots).window(&mut bar.bar, &mut state.ui);
        state.spotlight.offer(Source::Toolbar, &bar.bar);
        if let Some((icon, _, y)) = bounced
            && let Some(node) = bar.bar.node_mut(icon.region())
        {
            node.rect.y = y;
        }
    }
}
