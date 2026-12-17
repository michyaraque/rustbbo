mod model;
mod view;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{InventoryItem, parse_furni_list, parse_inventory_items};
use proto::wire::Reader;
use render::Quad;

use self::model::{Group, group};
use self::view::{Click, InventoryView, Phase, Thumb, classify, icon_slot};
use crate::furni_image::{FurniImages, FurniLook};
use crate::host::{Client, Ctx, Event, Frame, Placement, ToolbarIcon};
use crate::windows::WindowPainter;

const ICON_CENTER: [f32; 2] = [20.0, 20.0];
const START: (i32, i32) = (120, 150);
const WHEEL_STEP: i32 = 21;

#[derive(Default)]
pub struct Inventory {
    view: Option<InventoryView>,
    visible: bool,
    requested: bool,
    loaded: bool,
    fragments: Vec<Option<Vec<InventoryItem>>>,
    items: Vec<InventoryItem>,
    groups: Vec<Group>,
    selected: usize,
    images: FurniImages,
    icons: Vec<(String, Vec<Quad>)>,
    preview: Vec<Quad>,
    drag: Option<(i32, i32)>,
}

impl ModuleDef<Client> for Inventory {
    const MANIFEST: Manifest = Manifest::new("game_inventory")
        .describe("Furni inventory window and placement")
        .autoload(39)
        .layer(111)
        .packets(&["FurniList", "FurniListAddOrUpdate", "FurniListRemove", "FurniListInvalidate"]);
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
        self.selected = self.selected.min(self.groups.len().saturating_sub(1));
        self.rebuild_thumbs();
    }

    fn rebuild_thumbs(&mut self) {
        let Some(view) = self.view.as_mut() else { return };
        if !self.loaded {
            view.set_phase(Phase::Loading);
            return;
        }
        view.set_phase(if self.groups.is_empty() { Phase::Empty } else { Phase::Content });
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

    fn press(&mut self, x: i32, y: i32) {
        let Some(view) = self.view.as_ref().filter(|_| self.visible) else { return };
        if view.window.drag_handle(x, y) {
            self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
        }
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
            None => {}
        }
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
        let Some(Placement::Inventory { item, wall: false, .. }) = ctx.state.placing else { return };
        ctx.state.placing = None;
        ctx.send("PlaceObject", |w| {
            w.str(&format!("{item} {x} {y} 0"));
        });
    }

    fn draw_images(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        self.icons.resize_with(self.groups.len(), Default::default);
        for (i, (slot, group)) in self.icons.iter_mut().zip(&self.groups).enumerate() {
            slot.0 = icon_slot(i);
            slot.1.clear();
            let kind = if group.wall { gamedata.furnidata.wall(group.type_id) } else { gamedata.furnidata.floor(group.type_id) };
            if let Some(kind) = kind {
                let color = assets::gamedata::color_index(&kind.classname);
                self.images.icon(&mut ctx.state.assets, gamedata, &kind.classname, color, ICON_CENTER, &mut slot.1);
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
            Event::Release { .. } => self.drag = None,
            Event::Press { x, y } => self.press(x as i32, y as i32),
            Event::Hover { x, y } => {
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
        self.draw_images(ctx);
        let state = &mut *ctx.state;
        let Some(view) = self.view.as_ref() else { return };
        let slots: Vec<(&str, &[Quad])> = self.icons.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&view.window, &mut state.ui);
        for q in &self.preview {
            frame.overlay.push(*q);
        }
    }
}
