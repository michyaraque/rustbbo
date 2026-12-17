pub(crate) mod badges;
pub(crate) mod badges_view;
mod model;
mod view;

use ahash::{AHashMap, AHashSet};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    Badge, InventoryItem, parse_achievement_level_up, parse_badges, parse_furni_list, parse_inventory_items, parse_user_badges,
    write_activated_badges,
};
use proto::wire::Reader;
use render::Quad;
use ui::layout::localize;

use self::badges::{Badges, badge_description, badge_name, rarity_key, rarity_tag_color};
use self::badges_view::{BadgeDetails, BadgeThumb};
use self::model::{Group, group};
use self::view::{Category, Click, InventoryView, Phase, Thumb, classify, icon_slot, thumb_name};
use crate::furni_image::{FurniImages, FurniLook};
use crate::host::{Client, Ctx, Event, Frame, Placement, ToolbarIcon};
use crate::windows::WindowPainter;

const ICON_CENTER: [f32; 2] = [20.0, 20.0];
const START: (i32, i32) = (120, 150);
const WHEEL_STEP: i32 = 21;
const GRID: &str = "item_grid";
const ICONS_PER_FRAME: usize = 6;
const WEAR: &str = "${inventory.badges.wearbadge}";
const CLEAR: &str = "${inventory.badges.clearbadge}";
const OWNER_LIMIT: i32 = 1000;

#[derive(Default)]
pub struct Inventory {
    view: Option<InventoryView>,
    category: Option<Category>,
    badges: Badges,
    visible: bool,
    requested: bool,
    loaded: bool,
    fragments: Vec<Option<Vec<InventoryItem>>>,
    items: Vec<InventoryItem>,
    groups: Vec<Group>,
    selected: usize,
    images: FurniImages,
    icons: AHashMap<(i32, bool), Vec<Quad>>,
    slot_names: Vec<String>,
    preview: Vec<Quad>,
    drag: Option<(i32, i32)>,
    pressed: Option<usize>,
    mover: Vec<Quad>,
}

impl ModuleDef<Client> for Inventory {
    const MANIFEST: Manifest =
        Manifest::new("game_inventory").describe("Furni inventory window and placement").autoload(39).layer(111).packets(&[
            "FurniList",
            "FurniListAddOrUpdate",
            "FurniListRemove",
            "FurniListInvalidate",
            "Badges",
            "UserBadges",
            "BadgeReceived",
            "AchievementNotification",
        ]);
}

impl Inventory {
    fn request(&mut self, ctx: &mut Ctx) {
        let composer = if ctx.state.room.is_some() { "RequestFurniInventory" } else { "RequestFurniInventoryWhenNotInRoom" };
        ctx.send(composer, |_| {});
        self.requested = true;
    }

    fn toggle(&mut self, ctx: &mut Ctx) {
        self.visible = !self.visible;
        if self.visible && !self.loaded && !self.requested {
            self.request(ctx);
        }
    }

    fn refresh(&mut self) {
        self.groups = group(&self.items);
        self.slot_names = (0..self.groups.len()).map(icon_slot).collect();
        let kinds: AHashSet<(i32, bool)> = self.groups.iter().map(|g| (g.type_id, g.wall)).collect();
        self.icons.retain(|k, _| kinds.contains(k));
        self.selected = self.selected.min(self.groups.len().saturating_sub(1));
        self.rebuild_thumbs();
    }

    fn phase(&self) -> Phase {
        match self.category.unwrap_or(Category::Furni) {
            Category::Furni if !self.loaded => Phase::Loading,
            Category::Furni if self.groups.is_empty() => Phase::Empty,
            Category::Badges if !self.badges.loaded => Phase::Loading,
            Category::Badges if self.badges.is_empty() => Phase::Empty,
            _ => Phase::Content,
        }
    }

    fn rebuild_thumbs(&mut self) {
        let phase = self.phase();
        let Some(view) = self.view.as_mut() else { return };
        view.set_furni_content(self.loaded && !self.groups.is_empty());
        view.set_phase(phase);
        if !self.loaded {
            return;
        }
        let thumbs: Vec<Thumb> =
            self.groups.iter().enumerate().map(|(i, g)| Thumb { count: g.count(), selected: i == self.selected }).collect();
        view.set_thumbs(&thumbs);
    }

    fn describe(&self, ctx: &Ctx) -> Option<(String, String, String, u16)> {
        let group = self.groups.get(self.selected)?;
        let gamedata = &ctx.state.boot.as_ref()?.gamedata;
        let kind = if group.wall { gamedata.furnidata.wall(group.type_id) } else { gamedata.furnidata.floor(group.type_id) }?;
        Some((
            kind.name.to_string(),
            kind.description.to_string(),
            kind.classname.to_string(),
            assets::gamedata::color_index(&kind.classname),
        ))
    }

    fn place(&mut self, ctx: &mut Ctx) {
        let Some(group) = self.groups.get(self.selected) else { return };
        if ctx.state.room.is_none() {
            return;
        }
        let item = group.items.last().expect("groups are never empty");
        ctx.state.placing = Some(Placement::Inventory { item: item.id, type_id: item.type_id, wall: item.wall });
        self.visible = false;
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_ref().filter(|_| self.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if view.window.drag_handle(x, y) {
            self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
            return;
        }
        match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Select(i)) => {
                self.selected = i;
                self.pressed = Some(i);
                self.rebuild_thumbs();
            }
            Some(Click::Preview) => self.place(ctx),
            _ => {}
        }
    }

    fn drag_out(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(index) = self.pressed else { return };
        let inside = self.view.as_ref().and_then(|v| v.window.rect_of(&thumb_name(index))).is_some_and(|r| r.contains(x, y));
        if !inside {
            self.pressed = None;
            self.place(ctx);
        }
    }

    fn draw_mover(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.mover.clear();
        let Some(Placement::Inventory { type_id, wall, .. }) = ctx.state.placing else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        let valid =
            if wall { ctx.state.hover_wall.is_some() } else { crate::placement::floor_ghost(ctx.state, gamedata, type_id).is_some() };
        let kind = if wall { gamedata.furnidata.wall(type_id) } else { gamedata.furnidata.floor(type_id) };
        let (Some(kind), false) = (kind, valid) else { return };
        let (mx, my) = ctx.state.ui.mouse;
        let color = assets::gamedata::color_index(&kind.classname);
        self.images.icon(&mut ctx.state.assets, gamedata, &kind.classname, color, [mx as f32, my as f32], &mut self.mover);
        frame.overlay.quads.extend_from_slice(&self.mover);
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Close) => self.visible = false,
            Some(Click::Select(i)) => {
                self.selected = i;
                self.rebuild_thumbs();
            }
            Some(Click::Place) => self.place(ctx),
            Some(Click::Tab(category)) => self.show_category(ctx, category),
            Some(Click::Badge(code)) => {
                self.badges.select(&code);
                self.refresh_badges(ctx);
            }
            Some(Click::WearBadge) => self.toggle_badge(ctx),
            Some(Click::Preview) => {}
            None => {}
        }
    }

    fn show_category(&mut self, ctx: &mut Ctx, category: Category) {
        self.category = Some(category);
        if let Some(view) = self.view.as_mut() {
            view.show_category(category);
        }
        if category == Category::Badges && !self.badges.loaded && !self.badges.requested {
            self.badges.requested = true;
            ctx.send("GetBadges", |_| {});
        }
        self.refresh_badges(ctx);
    }

    fn toggle_badge(&mut self, ctx: &mut Ctx) {
        let Some(code) = self.badges.selected.clone() else { return };
        let Some(worn) = self.badges.toggle(&code) else { return };
        let codes: Vec<&str> = worn.iter().map(String::as_str).collect();
        ctx.send("SetActivatedBadges", |w| write_activated_badges(w, &codes));
        self.refresh_badges(ctx);
    }

    fn refresh_badges(&mut self, ctx: &Ctx) {
        let phase = self.phase();
        if let Some(view) = self.view.as_mut() {
            view.set_phase(phase);
        }
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        let texts = |k: &str| boot.gamedata.texts.get(k);
        let selected = self.badges.selected.as_deref();
        fn thumb<'a>(b: &'a badges::OwnedBadge, selected: Option<&str>) -> BadgeThumb<'a> {
            BadgeThumb { code: &b.badge.code, selected: Some(b.badge.code.as_str()) == selected, unseen: b.unseen }
        }
        let inactive: Vec<BadgeThumb> = self.badges.inactive().map(|b| thumb(b, selected)).collect();
        let worn: Vec<BadgeThumb> = self.badges.worn().map(|b| thumb(b, selected)).collect();
        view.set_badges(&inactive, &worn);
        let local = |t: &str| localize(t, texts);
        let details = selected.and_then(|code| self.badges.get(code)).map(|b| {
            let code = &b.badge.code;
            let rarity =
                texts("badge.rarity.badge").unwrap_or_default().replace("%rarity%", &texts(rarity_key(b.badge.rarity)).unwrap_or_default());
            let count = b.badge.owner_count;
            BadgeDetails {
                code: code.clone(),
                name: badge_name(texts, code),
                description: badge_description(texts, code),
                rarity,
                rarity_color: rarity_tag_color(b.badge.rarity),
                owners: (count > 0 && count < OWNER_LIMIT)
                    .then(|| texts("badge.owner_count").unwrap_or_default().replace("%count%", &count.to_string())),
                button: local(if self.badges.is_worn(code) { CLEAR } else { WEAR }),
                enabled: self.badges.can_toggle(code),
            }
        });
        view.set_badge_details(details.as_ref(), &local(WEAR));
    }

    fn place_on_wall(&mut self, ctx: &mut Ctx, x: f32, y: f32) {
        let Some(Placement::Inventory { item, wall: true, .. }) = ctx.state.placing else { return };
        if ctx.state.over_ui(x, y) {
            return;
        }
        let Some(spot) = ctx.state.hover_wall else { return };
        ctx.state.placing = None;
        ctx.send("PlaceObject", |w| {
            w.str(&format!("{item} {}", spot.to_location_string()));
        });
    }

    fn place_on_tile(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(Placement::Inventory { item, type_id, wall: false }) = ctx.state.placing else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(ghost) = crate::placement::floor_ghost(ctx.state, &boot.gamedata, type_id).filter(|g| (g.x, g.y) == (x, y)) else {
            return;
        };
        ctx.state.placing = None;
        ctx.send("PlaceObject", |w| {
            w.str(&format!("{item} {x} {y} {}", ghost.wire_direction()));
        });
    }

    fn draw_images(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        let grid = self.view.as_ref().and_then(|v| v.window.rect_of(GRID));
        let mut budget = ICONS_PER_FRAME;
        for (i, group) in self.groups.iter().enumerate() {
            let key = (group.type_id, group.wall);
            if budget == 0 || self.icons.contains_key(&key) {
                continue;
            }
            let visible = match (grid, self.view.as_ref().and_then(|v| v.window.rect_of(&thumb_name(i)))) {
                (Some(grid), Some(thumb)) => grid.intersect(thumb).w > 0 && grid.intersect(thumb).h > 0,
                _ => false,
            };
            if !visible {
                continue;
            }
            budget -= 1;
            let kind = if group.wall { gamedata.furnidata.wall(group.type_id) } else { gamedata.furnidata.floor(group.type_id) };
            let Some(kind) = kind else { continue };
            let mut quads = Vec::new();
            let color = assets::gamedata::color_index(&kind.classname);
            self.images.icon(&mut ctx.state.assets, gamedata, &kind.classname, color, ICON_CENTER, &mut quads);
            if !quads.is_empty() {
                self.icons.insert(key, quads);
            }
        }
        self.preview.clear();
        let (Some((_, _, class, color)), Some(view)) = (self.describe(ctx), self.view.as_ref()) else { return };
        if let Some(rect) = view.window.rect_of("furni_preview_widget") {
            let center = [(rect.x + rect.w / 2) as f32, (rect.y + rect.h / 2) as f32];
            let state = self.groups.get(self.selected).and_then(|g| g.first().data.state.parse().ok()).unwrap_or(0);
            self.images.preview(&mut ctx.state.assets, gamedata, FurniLook { class: &class, state, color }, center, &mut self.preview);
        }
    }
}

impl Module<Client> for Inventory {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "FurniList" => {
                let Ok(fragment) = parse_furni_list(r) else { return };
                let total = fragment.total.max(1) as usize;
                if self.fragments.len() != total {
                    self.fragments = vec![None; total];
                }
                if let Some(slot) = self.fragments.get_mut(fragment.index.max(0) as usize) {
                    *slot = Some(fragment.items);
                }
                if self.fragments.iter().all(Option::is_some) {
                    self.items = std::mem::take(&mut self.fragments).into_iter().flatten().flatten().collect();
                    self.loaded = true;
                    self.requested = false;
                    self.refresh();
                }
            }
            "FurniListAddOrUpdate" if self.loaded => {
                for item in parse_inventory_items(r).unwrap_or_default() {
                    match self.items.iter_mut().find(|i| i.id == item.id) {
                        Some(existing) => *existing = item,
                        None => self.items.push(item),
                    }
                }
                self.refresh();
            }
            "FurniListRemove" => {
                if let Ok(id) = r.int() {
                    self.items.retain(|i| i.id != id);
                    self.refresh();
                }
            }
            "Badges" => {
                if let Ok(fragment) = parse_badges(r) {
                    self.badges.add_fragment(fragment);
                    self.refresh_badges(ctx);
                }
            }
            "UserBadges" => {
                let Ok(user) = parse_user_badges(r) else { return };
                if ctx.state.me.as_ref().is_none_or(|me| me.id != user.user_id) {
                    return;
                }
                for b in user.badges {
                    self.badges.update(Badge { id: 0, code: b.code, owner_count: b.owner_count, rarity: b.rarity }, true, false);
                }
                self.refresh_badges(ctx);
            }
            "AchievementNotification" => {
                if let Ok(up) = parse_achievement_level_up(r) {
                    self.badges.update(up.badge, false, true);
                    self.badges.remove(&up.removed_badge);
                    self.refresh_badges(ctx);
                }
            }
            "BadgeReceived" => {
                if let Ok(badge) = Badge::parse(r) {
                    self.badges.update(badge, false, true);
                    self.refresh_badges(ctx);
                }
            }
            "FurniListInvalidate" => {
                self.loaded = false;
                if self.visible {
                    self.request(ctx);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Toolbar(ToolbarIcon::Inventory) => self.toggle(ctx),
            Event::Click { x, y } => {
                self.place_on_wall(ctx, x, y);
                self.click(ctx, x as i32, y as i32);
            }
            Event::Release { .. } => {
                self.drag = None;
                self.pressed = None;
            }
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::DoubleClick { x, y } => {
                let hit = self.view.as_ref().filter(|_| self.visible).and_then(|v| v.window.hit(x as i32, y as i32));
                if let Some(Click::Select(_)) = hit.and_then(|p| classify(&p)) {
                    self.place(ctx);
                }
            }
            Event::Hover { x, y } => {
                self.drag_out(ctx, x as i32, y as i32);
                let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
                if let Some((dx, dy)) = self.drag {
                    view.window.origin = (x as i32 - dx, y as i32 - dy);
                }
                view.window.hover(x as i32, y as i32, false);
            }
            Event::Wheel { steps, x, y } => {
                if let Some(view) = self.view.as_mut().filter(|_| self.visible) {
                    view.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            Event::TileClicked { x, y } => self.place_on_tile(ctx, x, y),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_mover(ctx, frame);
        if !self.visible {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if self.view.is_none() {
            let mut view = InventoryView::new(ui.inventory.root.clone(), ui.inventory_thumb.root.clone());
            view.window.origin = START;
            self.view = Some(view);
            self.rebuild_thumbs();
        }
        if let Some((name, description, _, _)) = self.describe(ctx)
            && let Some(view) = self.view.as_mut()
        {
            view.set_preview(name, description);
        }
        if let Some(view) = self.view.as_mut() {
            crate::windows::autosize(&mut view.window, ui, &mut ctx.state.text);
        }
        let furni = self.category.is_none_or(|c| c == Category::Furni);
        if furni {
            self.draw_images(ctx);
        }
        let state = &mut *ctx.state;
        let Some(view) = self.view.as_ref() else { return };
        let slots: Vec<(&str, &[Quad])> = self
            .groups
            .iter()
            .zip(&self.slot_names)
            .filter_map(|(g, name)| self.icons.get(&(g.type_id, g.wall)).map(|q| (name.as_str(), q.as_slice())))
            .collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&view.window, &mut state.ui);
        if furni {
            for q in &self.preview {
                frame.overlay.push(*q);
            }
        }
    }
}
