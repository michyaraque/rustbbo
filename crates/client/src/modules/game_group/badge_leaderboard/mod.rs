mod data;
mod rules;
mod view;
mod views;

use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{BadgeLeaderboardKind as Kind, BadgeLeaderboardResult, GetBadgeLeaderboard, GetExtendedProfile};
use proto::wire::Reader;
use render::Quad;
use ui::window::{Context, Window};

use self::data::{DataServer, Page};
use self::rules::Request;
use self::view::{Action, MENU, OWN_SLOT, View};
use crate::host::{Client, Ctx, Event, Frame};
use crate::localization::fill;
use crate::portrait::{Faces, face_crop};
use crate::windows::{WindowPainter, drop_list, text_width};

const UNCOMMON_ENABLED: &str = "badge_rarity.uncommon";
const FACE_DIRECTION: u8 = 2;
const FACE: Portrait = Portrait { scale: Scale::Large, dir: FACE_DIRECTION, head_only: true };
const ITEM_PREFIX: &str = "item_";

#[derive(Default)]
struct Face {
    figure: String,
    quads: Vec<Quad>,
}

#[derive(Default)]
pub struct BadgeLeaderboard {
    view: Option<View>,
    placed: bool,
    drag: Option<(i32, i32)>,
    kind: Kind,
    rarity: i32,
    page: i32,
    data: Option<Page>,
    server: DataServer,
    menu: Option<Window>,
    faces: Vec<(String, Face)>,
    composer: Composer,
    activate: bool,
}

impl ModuleDef<Client> for BadgeLeaderboard {
    const MANIFEST: Manifest = Manifest::new("game_group_badge_leaderboard").views(views::VIEWS)
        .describe("Badge leaderboard window")
        .deps(&["game_group_info"])
        .autoload(41)
        .layer(113)
        .packets(&["BadgeLeaderboardResult"]);
}

fn text(ctx: &Ctx, key: &str) -> String {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_default()
}

fn uncommon(ctx: &Ctx) -> bool {
    ctx.state
        .boot
        .as_ref()
        .and_then(|b| b.gamedata.variables.get(UNCOMMON_ENABLED))
        .is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

impl BadgeLeaderboard {
    fn rarity_text(ctx: &Ctx, rarity: i32) -> String {
        text(ctx, rules::rarity_key(rarity, uncommon(ctx)))
    }

    fn options(ctx: &Ctx) -> Vec<String> {
        let mut options = vec![text(ctx, "badge_leaderboard.option.total_badges"), text(ctx, "badge_leaderboard.option.achievement_level")];
        for rarity in rules::rarities(uncommon(ctx)) {
            options.push(fill(&text(ctx, "badge_leaderboard.option.rarity"), "rarity", &Self::rarity_text(ctx, rarity)));
        }
        options
    }

    fn title(&self, ctx: &Ctx) -> String {
        match self.kind {
            Kind::BadgesByRarity => fill(&text(ctx, "badge_leaderboard.title.rarity"), "rarity", &Self::rarity_text(ctx, self.rarity)),
            Kind::AchievementLevel => text(ctx, "badge_leaderboard.title.achievement_level"),
            _ => text(ctx, "badge_leaderboard.title.total_badges"),
        }
    }

    fn can_go_next(&self) -> bool {
        rules::can_go_next(self.page, self.data.as_ref().map(|d| d.total_entries))
    }

    fn show(&mut self, ctx: &mut Ctx, request: Request) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let view = self.view.get_or_insert_with(|| View::build(&boot.content.ui.badge_leaderboard.root));
        let request = rules::normalize(request, uncommon(ctx));
        (self.kind, self.rarity, self.page) = (request.kind, request.rarity, request.page);
        self.data = None;
        view.clear();
        view.set_pager(self.page > 0, false);
        self.update_chrome(ctx);
        let mut out = Vec::new();
        let page = self.server.request(self.kind, self.rarity, self.page, ctx.time(), &mut out);
        self.send(ctx, out);
        if let Some(page) = page {
            self.on_page(ctx, page);
        }
        let Some(view) = self.view.as_mut() else { return };
        if !view.window.visible {
            view.window.visible = true;
            self.placed = false;
        }
        self.activate = true;
    }

    fn send(&self, ctx: &mut Ctx, requests: Vec<GetBadgeLeaderboard>) {
        for request in &requests {
            ctx.post(request);
        }
    }

    fn update_chrome(&mut self, ctx: &Ctx) {
        let (title, options) = (self.title(ctx), Self::options(ctx));
        let selection = rules::dropdown_index(self.kind, self.rarity, uncommon(ctx));
        let info = text(ctx, rules::info_key(self.kind, self.rarity));
        let (previous, next) = (self.page > 0, self.can_go_next());
        let Some(view) = self.view.as_mut() else { return };
        view.set_style(rules::frame_style(self.kind, self.rarity));
        view.set_menu(options, selection);
        view.set_title(&title);
        view.set_info(&rules::header_asset(self.kind, self.rarity), info, rules::header_offset(self.kind, self.rarity));
        view.set_pager(previous, next);
    }

    fn on_page(&mut self, ctx: &Ctx, page: Page) {
        self.data = Some(page);
        self.update_chrome(ctx);
        let (previous, next) = (self.page > 0, self.can_go_next());
        let (Some(view), Some(data)) = (self.view.as_mut(), self.data.as_ref()) else { return };
        view.fill(self.page, &data.entries, data.own.as_ref(), &rules::row_asset(self.kind, self.rarity));
        let mut faces: Vec<(String, Face)> =
            data.entries.iter().enumerate().map(|(i, e)| (view::slot(i), Face { figure: e.figure.clone(), ..Face::default() })).collect();
        if let Some(own) = &data.own {
            faces.push((OWN_SLOT.to_string(), Face { figure: own.figure.clone(), ..Face::default() }));
        }
        self.faces = faces;
        view.set_pager(previous, next);
    }

    fn hide(&mut self) {
        self.menu = None;
        self.drag = None;
        if let Some(view) = self.view.as_mut() {
            view.window.visible = false;
        }
    }

    fn open_menu(&mut self, ctx: &mut Ctx) {
        let (Some(view), Some(boot)) = (self.view.as_ref(), ctx.state.boot.clone()) else { return };
        let (Some(node), Some(rect)) = (view.window.root.find(MENU), view.window.rect_of(MENU)) else { return };
        let ui = &boot.content.ui;
        let mut popup = drop_list(ui, node, ui::dropmenu::selection(node).unwrap_or(usize::MAX)).in_context(Context::Popups);
        let widths: Vec<i32> = popup
            .root
            .children
            .iter()
            .filter_map(|item| {
                let label = item.children.iter().find(|c| !c.caption.is_empty())?;
                let right = item.rect.w - label.rect.x - label.rect.w;
                Some(label.rect.x + text_width(ui, &mut ctx.state.text, label) + right)
            })
            .collect();
        view::widen_menu(&mut popup, &widths);
        popup.origin = (rect.x, rect.y + rect.h);
        popup.arrange();
        self.menu = Some(popup);
    }

    fn pick(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(popup) = self.menu.take() else { return false };
        let picked = popup.hit(x, y).and_then(|p| p.last()?.strip_prefix(ITEM_PREFIX)?.parse::<usize>().ok());
        if let Some(index) = picked {
            let (kind, rarity) = rules::from_dropdown(index, uncommon(ctx));
            self.show(ctx, Request { kind, rarity, page: 0 });
        }
        popup.contains(x, y)
    }

    fn act(&mut self, ctx: &mut Ctx, action: Action) {
        match action {
            Action::Close => self.hide(),
            Action::Dropdown => self.open_menu(ctx),
            Action::Previous if self.page > 0 => self.show(ctx, Request { kind: self.kind, rarity: self.rarity, page: self.page - 1 }),
            Action::Next if self.can_go_next() => self.show(ctx, Request { kind: self.kind, rarity: self.rarity, page: self.page + 1 }),
            Action::Profile(slot) => {
                let Some(data) = self.data.as_ref() else { return };
                let entry = match slot {
                    Some(i) => data.entries.get(i),
                    None => data.own.as_ref(),
                };
                if let Some(entry) = entry {
                    ctx.post(&GetExtendedProfile { user_id: entry.user_id, open: true });
                }
            }
            Action::Previous | Action::Next => {}
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if self.pick(ctx, x, y) {
            return;
        }
        let Some(view) = self.view.as_ref().filter(|v| v.window.accepts(&ctx.state.ui, x, y)) else { return };
        if let Some(action) = view.window.hit(x, y).and_then(|p| view::classify(&p)) {
            self.act(ctx, action);
        }
    }

    fn draw_faces(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let (Some(boot), Some(view)) = (state.boot.as_ref(), self.view.as_mut()) else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        for (slot, face) in &mut self.faces {
            face.quads.clear();
            if face.figure.is_empty() {
                continue;
            }
            let figure = parse_figure(&face.figure);
            let crop = face_crop(FACE_DIRECTION, 1.0);
            if let Some(tex) = faces.avatar_image(&mut self.composer, &mut state.compositions, &figure, FACE, false, Some(crop)) {
                face.quads.push(Quad::sprite(tex, 0.0, 0.0, false));
                view.resize_face(slot, (tex.w as i32, tex.h as i32));
            }
        }
    }
}

impl Module<Client> for BadgeLeaderboard {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name != "BadgeLeaderboardResult" {
            return;
        }
        let Ok(result) = BadgeLeaderboardResult::parse(r) else { return };
        let mut out = Vec::new();
        let page = self.server.on_result(result, ctx.time(), &mut out);
        self.send(ctx, out);
        if let Some(page) = page {
            self.on_page(ctx, page);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ClientLink(link) => {
                if let Some(request) = rules::parse_link(link) {
                    self.show(ctx, request);
                }
            }
            &Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            &Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(w) = self.view.as_ref().map(|v| &v.window).filter(|w| w.visible && w.drag_handle(x, y)) {
                    self.drag = Some((x - w.origin.0, y - w.origin.1));
                }
            }
            Event::Release { .. } => self.drag = None,
            &Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(w) = self.view.as_mut().map(|v| &mut v.window).filter(|w| w.visible) {
                    if let Some((dx, dy)) = self.drag {
                        w.origin = (x - dx, y - dy);
                    }
                    w.hover(x, y, false);
                }
                if let Some(menu) = self.menu.as_mut() {
                    menu.hover(x, y, false);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.view.as_ref().is_some_and(|v| v.window.visible) {
            return;
        }
        self.draw_faces(ctx);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let screen = (ctx.state.screen.width as i32, ctx.state.screen.height as i32);
        let Some(view) = self.view.as_mut() else { return };
        if !self.placed {
            let b = view.window.root.rect;
            view.window.origin = ((screen.0 - b.w) / 2 - b.x, (screen.1 - b.h) / 2 - b.y);
            self.placed = true;
        }
        let state = &mut *ctx.state;
        let slots: Vec<(&str, &[Quad])> = self.faces.iter().map(|(n, f)| (n.as_str(), f.quads.as_slice())).collect();
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&slots);
        painter.window(&mut view.window, &mut state.ui);
        if self.activate {
            state.ui.activate(view.window.id());
            self.activate = false;
        }
        if let Some(menu) = self.menu.as_mut() {
            painter.window(menu, &mut state.ui);
        }
    }
}
