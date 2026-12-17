mod confirm;
mod price;
mod tree;
mod view;

use assets::gamedata::{FurniType, Gamedata, color_index};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    CatalogOffer, CatalogPage, FrontPageItem, FrontPageTarget, NotEnoughBalance, parse_catalog_index, parse_catalog_page,
    parse_not_enough_balance,
};
use proto::wire::Reader;
use render::Quad;

use self::confirm::{Answer, Confirmation, IMAGE_SLOT, Purchase};
use self::price::Price;
use self::tree::{Navigation, Row};
use self::view::{CANVAS, CatalogView, Click, Featured, Header, OfferCard, Product, RowView, classify, offer_slot};
use crate::furni_image::{FurniImages, FurniLook};
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Frame, ToolbarIcon};
use crate::room_preview::{Placement, RoomPreview, Subject};
use crate::windows::WindowPainter;

const START: (i32, i32) = (100, 5);
const MODE: &str = "NORMAL";
const CATALOGUE_URL: &str = "image.library.catalogue.url";
const CATALOGUE_FALLBACK: &str = "${image.library.url}catalogue/";
const DEEP_HIERARCHY: &str = "catalog.deep.hierarchy";
const WHEEL_STEP: i32 = 21;
const WALL: &str = "i";
const BADGE: &str = "b";
const PREVIEW_DIRECTION: i32 = 90;
const DUCKETS: i32 = 0;
const FRONT_LAYOUTS: [&str; 2] = ["frontpage4", "frontpage_featured"];
const IMAGE_LIBRARY: &str = "${image.library.url}";
const CURRENCY_NAME: &str = "%currencyname%";
const WALL_MIRRORED: i32 = 180;

#[derive(Default)]
pub struct Catalog {
    view: Option<CatalogView>,
    visible: bool,
    requested: bool,
    navigation: Option<Navigation>,
    rows: Vec<Row>,
    hovered: Option<usize>,
    page: Option<CatalogPage>,
    front_items: Vec<FrontPageItem>,
    loading: Option<i32>,
    selected: Option<usize>,
    extra: String,
    confirmation: Option<Confirmation>,
    images: FurniImages,
    icons: Vec<(String, Vec<Quad>)>,
    room: RoomPreview,
    canvas: Vec<Quad>,
    direction: i32,
    rotatable: Option<bool>,
    product_image: Vec<Quad>,
    drag: Option<(i32, i32)>,
    dirty: bool,
}

impl ModuleDef<Client> for Catalog {
    const MANIFEST: Manifest = Manifest::new("game_catalog")
        .describe("Catalogue window, pages and purchases")
        .autoload(40)
        .layer(112)
        .packets(&["CatalogIndex", "CatalogPage", "PurchaseOK", "PurchaseError", "NotEnoughBalance", "CatalogPublished"]);
}

fn catalogue_url(gamedata: &Gamedata) -> String {
    gamedata.variables.get(CATALOGUE_URL).filter(|u| !u.is_empty()).unwrap_or_else(|| CATALOGUE_FALLBACK.to_string())
}

fn alert(kind: AlertKind, title: impl Into<String>, summary: impl Into<String>) -> Event {
    Event::Alert(Alert { kind, title: title.into(), summary: summary.into() })
}

fn not_enough(gamedata: &Gamedata, balance: &NotEnoughBalance) -> Option<Event> {
    if balance.credits {
        return Some(alert(AlertKind::Confirm, "${catalog.alert.notenough.title}", "${catalog.alert.notenough.credits.description}"));
    }
    if !balance.points {
        return None;
    }
    let kind = balance.points_type.unwrap_or(DUCKETS);
    let key = gamedata.variables.get(&format!("activitypoint.name.{kind}")).unwrap_or_default();
    let name = gamedata.texts.get(&key).unwrap_or(key);
    let text = |key: &str| gamedata.texts.get(key).unwrap_or_default().replace(CURRENCY_NAME, &name);
    let dialog = if kind == DUCKETS { AlertKind::Confirm } else { AlertKind::Alert };
    Some(alert(dialog, text("catalog.alert.notenough.activitypoints.title"), text("catalog.alert.notenough.activitypoints.description")))
}

fn is_wall(offer: &CatalogOffer) -> bool {
    offer.products.first().is_some_and(|p| p.kind == WALL)
}

fn furni_of<'a>(gamedata: &'a Gamedata, offer: &CatalogOffer) -> Option<&'a FurniType> {
    let product = offer.products.first()?;
    match product.kind.as_str() {
        WALL => gamedata.furnidata.wall(product.class_id),
        BADGE => None,
        _ => gamedata.furnidata.floor(product.class_id),
    }
}

impl Catalog {
    fn toggle(&mut self, ctx: &mut Ctx) {
        self.visible = !self.visible;
        if !self.visible {
            return;
        }
        if !self.requested {
            self.requested = true;
            ctx.send("GetCatalogIndex", |w| {
                w.str(MODE);
            });
        }
    }

    fn load_page(&mut self, ctx: &mut Ctx, page_id: i32, offer_id: i32) {
        if self.page.as_ref().is_some_and(|p| p.page_id == page_id) || self.loading == Some(page_id) {
            if offer_id > -1
                && let Some(index) = self.page.as_ref().and_then(|p| p.offers.iter().position(|o| o.id == offer_id))
            {
                self.select(ctx, Some(index));
            }
            return;
        }
        self.loading = Some(page_id);
        ctx.send("GetCatalogPage", |w| {
            w.int(page_id).int(offer_id).str(MODE);
        });
    }

    fn navigate(&mut self, ctx: &mut Ctx, page: Option<i32>) {
        if let Some(page) = page {
            self.load_page(ctx, page, -1);
        }
        self.refresh_tree(ctx);
    }

    fn follow(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(item) = self.front_items.get(index) else { return };
        let target = item.target.clone();
        let Some(nav) = self.navigation.as_mut() else { return };
        let (path, offer) = match target {
            FrontPageTarget::Page(name) => (nav.find(|n| n.visible && n.page_name == name), -1),
            FrontPageTarget::Offer(id) => (nav.find(|n| n.visible && n.offer_ids.contains(&id)), id),
            FrontPageTarget::Product(_) | FrontPageTarget::Unknown(_) => (None, -1),
        };
        let Some(page) = path.and_then(|p| nav.open_at(&p)) else { return };
        self.load_page(ctx, page, offer);
        self.refresh_tree(ctx);
    }

    fn refresh_tree(&mut self, ctx: &Ctx) {
        let (Some(nav), Some(view), Some(boot)) = (self.navigation.as_ref(), self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        let base = catalogue_url(&boot.gamedata);
        self.rows = nav.rows();
        let rows: Vec<RowView> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| {
                let node = nav.node(&row.path)?;
                Some(RowView {
                    row: row.clone(),
                    title: node.localization.clone(),
                    icon: (node.icon > 0).then(|| format!("{base}icon_{}.png", node.icon)),
                    hovered: self.hovered == Some(i),
                })
            })
            .collect();
        view.set_rows(&rows);
        view.select_tab(nav.tab());
    }

    fn rebuild_tabs(&mut self, ctx: &Ctx) {
        let (Some(nav), Some(view)) = (self.navigation.as_ref(), self.view.as_mut()) else { return };
        let titles: Vec<String> = nav.tabs().map(|(_, t)| t.localization.clone()).collect();
        view.set_tabs(&titles);
        self.refresh_tree(ctx);
    }

    fn tab_index(&self, visible_index: usize) -> Option<usize> {
        self.navigation.as_ref()?.tabs().nth(visible_index).map(|(i, _)| i)
    }

    fn show_page(&mut self, ctx: &Ctx) {
        let (Some(page), Some(view), Some(boot)) = (self.page.as_ref(), self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        let base = catalogue_url(&boot.gamedata);
        let image = |i: usize| page.images.get(i).filter(|n| !n.is_empty()).map(|n| format!("{base}{n}.gif"));
        let text = |i: usize| page.texts.get(i).map(|t| t.replace("\r\n", "\n")).unwrap_or_default();
        let node = self.navigation.as_ref().and_then(|nav| nav.page_node(page.page_id));
        let title = node.map(|n| n.localization.clone()).unwrap_or_default();
        let icon = node.filter(|n| n.icon > 0).map(|n| format!("{base}icon_{}.png", n.icon));
        let front = FRONT_LAYOUTS.contains(&page.layout.as_str());
        let description = if front { String::new() } else { text(0) };
        view.set_header(Header { title: &title, icon, description: &description, image: image(0) });
        if front {
            let items: Vec<Featured> = self
                .front_items
                .iter()
                .map(|i| Featured { title: i.name.clone(), image: (!i.image.is_empty()).then(|| format!("{IMAGE_LIBRARY}{}", i.image)) })
                .collect();
            view.show_front_page(&items, &text(1));
        } else {
            let cards: Vec<OfferCard> = page.offers.iter().map(|o| OfferCard { price: Price::of(o), selected: false }).collect();
            view.show_page(&cards, image(1), &text(1));
        }
        self.selected = None;
        if page.offer_id > -1 {
            let index = page.offers.iter().position(|o| o.id == page.offer_id);
            self.select(ctx, index);
        }
        self.dirty = true;
    }

    fn select(&mut self, ctx: &Ctx, index: Option<usize>) {
        let (Some(page), Some(view), Some(boot)) = (self.page.as_ref(), self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        let offer = index.and_then(|i| page.offers.get(i));
        self.selected = offer.and(index);
        view.select_offer(self.selected);
        self.direction = PREVIEW_DIRECTION;
        self.rotatable = None;
        let product = offer.map(|o| {
            let furni = furni_of(&boot.gamedata, o);
            if is_wall(o) {
                self.extra = o.products[0].extra.clone();
            }
            Product {
                name: furni.map(|f| f.name.to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| o.localization.clone()),
                description: furni.map(|f| f.description.to_string()).unwrap_or_default(),
                price: Price::of(o),
                giftable: o.giftable,
                rent: o.rent,
                in_room: furni.is_some(),
            }
        });
        view.set_product(product.as_ref());
        self.dirty = true;
    }

    fn buy(&mut self, ctx: &Ctx) {
        let (Some(page), Some(index), Some(boot)) = (self.page.as_ref(), self.selected, ctx.state.boot.as_ref()) else { return };
        let Some(offer) = page.offers.get(index) else { return };
        let furni = furni_of(&boot.gamedata, offer);
        let name = furni.map(|f| f.name.to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| offer.localization.clone());
        let class = furni.map(|f| f.classname.to_string()).unwrap_or_default();
        let purchase = Purchase {
            page_id: page.page_id,
            offer_id: offer.id,
            extra: self.extra.clone(),
            quantity: 1,
            color: color_index(&class),
            class,
        };
        let screen = (ctx.state.screen.width as i32, ctx.state.screen.height as i32);
        self.confirmation = Some(Confirmation::new(&boot.content.ui.catalog, purchase, &name, Price::of(offer), screen));
    }

    fn answer(&mut self, ctx: &mut Ctx, answer: Answer) {
        let Some(confirmation) = self.confirmation.as_mut() else { return };
        match answer {
            Answer::Cancel => self.confirmation = None,
            Answer::Buy if !confirmation.pending => {
                confirmation.send();
                let p = confirmation.purchase.clone();
                ctx.send("PurchaseFromCatalog", |w| {
                    w.int(p.page_id).int(p.offer_id).str(&p.extra).int(p.quantity);
                });
            }
            Answer::Buy => {}
        }
    }

    fn rotate(&mut self, ctx: &mut Ctx, left: bool) {
        let (Some(page), Some(boot)) = (self.page.as_ref(), ctx.state.boot.clone()) else { return };
        let Some(offer) = self.selected.and_then(|i| page.offers.get(i)) else { return };
        if is_wall(offer) {
            self.direction = if self.direction == WALL_MIRRORED { PREVIEW_DIRECTION } else { WALL_MIRRORED };
            return;
        }
        let Some(kind) = furni_of(&boot.gamedata, offer) else { return };
        let allowed = RoomPreview::allowed_directions(&mut ctx.state.assets, &boot.gamedata, &kind.classname);
        self.direction = assets::furni::rotate_direction(&allowed, self.direction, left);
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(c) = self.confirmation.as_ref()
            && c.window.accepts(&ctx.state.ui, x, y)
        {
            if c.window.drag_handle(x, y) {
                self.drag = None;
            }
            return;
        }
        let Some(view) = self.view.as_ref().filter(|_| self.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        if view.window.drag_handle(x, y) {
            self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
            return;
        }
        match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Offer(i)) => self.select(ctx, Some(i)),
            Some(Click::Featured(i)) => self.follow(ctx, i),
            _ => {}
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(c) = self.confirmation.as_ref()
            && c.window.accepts(&ctx.state.ui, x, y)
        {
            if let Some(answer) = c.window.hit(x, y).and_then(|p| confirm::classify(&p)) {
                self.answer(ctx, answer);
            }
            return;
        }
        let Some(view) = self.view.as_ref().filter(|_| self.visible) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        match view.window.hit(x, y).and_then(|p| classify(&p)) {
            Some(Click::Close) => self.visible = false,
            Some(Click::Tab(i)) => {
                let page = self.tab_index(i).and_then(|tab| self.navigation.as_mut()?.select_tab(tab));
                self.navigate(ctx, page);
            }
            Some(Click::Row(i)) => {
                let page = self.rows.get(i).map(|r| r.path.clone()).and_then(|path| self.navigation.as_mut()?.activate(&path));
                self.navigate(ctx, page);
            }
            Some(Click::Buy) => self.buy(ctx),
            Some(Click::Rotate(left)) => self.rotate(ctx, left),
            Some(Click::Gift | Click::Offer(_) | Click::Featured(_)) | None => {}
        }
    }

    fn hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        if let Some(c) = self.confirmation.as_mut() {
            c.window.hover(x, y, false);
        }
        let Some(view) = self.view.as_mut().filter(|_| self.visible) else { return };
        if let Some((dx, dy)) = self.drag {
            view.window.origin = (x - dx, y - dy);
        }
        view.window.hover(x, y, false);
        let row = view.window.accepts(&ctx.state.ui, x, y).then(|| view.window.hit(x, y)).flatten().and_then(|p| match classify(&p) {
            Some(Click::Row(i)) => Some(i),
            _ => None,
        });
        if row != self.hovered {
            self.hovered = row;
            self.refresh_tree(ctx);
        }
    }

    fn draw_images(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let gamedata = &boot.gamedata;
        let (Some(page), Some(view)) = (self.page.as_ref(), self.view.as_ref()) else { return };
        self.icons.resize_with(page.offers.len(), Default::default);
        self.icons.truncate(page.offers.len());
        for (i, (slot, offer)) in self.icons.iter_mut().zip(&page.offers).enumerate() {
            slot.0 = offer_slot(i);
            slot.1.clear();
            let size = view.window.rect_of(&slot.0).map_or([36.0, 36.0], |r| [r.w as f32, r.h as f32]);
            if let Some(kind) = furni_of(gamedata, offer) {
                let color = color_index(&kind.classname);
                self.images.icon(&mut ctx.state.assets, gamedata, &kind.classname, color, [size[0] / 2.0, size[1] / 2.0], &mut slot.1);
            }
        }
        self.canvas.clear();
        if let Some(offer) = self.selected.and_then(|i| page.offers.get(i))
            && let Some(kind) = furni_of(gamedata, offer)
            && let Some(rect) = view.canvas_rect()
        {
            let placement = if is_wall(offer) { Placement::Wall } else { Placement::Floor };
            let look = FurniLook { class: &kind.classname, state: 0, color: color_index(&kind.classname) };
            let subject = Subject { look, direction: self.direction, placement };
            let white = ctx.state.screen.white;
            self.room.paint(&boot, &mut ctx.state.assets, white, (rect.w, rect.h), subject, &mut self.canvas);
            if self.rotatable.is_none() && placement == Placement::Floor {
                let allowed = RoomPreview::allowed_directions(&mut ctx.state.assets, gamedata, &kind.classname);
                if !allowed.is_empty() {
                    self.rotatable = Some(allowed.len() > 1);
                }
            }
        }
        self.product_image.clear();
        if let Some(c) = self.confirmation.as_ref()
            && let Some(rect) = c.window.rect_of(IMAGE_SLOT)
        {
            let p = &c.purchase;
            let look = FurniLook { class: &p.class, state: 0, color: p.color };
            let center = [(rect.w / 2) as f32, (rect.h / 2) as f32];
            self.images.preview(&mut ctx.state.assets, gamedata, look, center, &mut self.product_image);
        }
    }
}

impl Module<Client> for Catalog {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "CatalogIndex" => {
                let Ok(index) = parse_catalog_index(r) else { return };
                let deep = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(DEEP_HIERARCHY)).is_none_or(|v| v != "false");
                self.navigation = Some(Navigation::new(index.root, deep));
                self.page = None;
                self.loading = None;
                self.rebuild_tabs(ctx);
                let page = self.tab_index(0).and_then(|tab| self.navigation.as_mut()?.select_tab(tab));
                self.navigate(ctx, page);
            }
            "CatalogPage" => {
                let Ok(page) = parse_catalog_page(r) else { return };
                if page.catalog_type != MODE {
                    return;
                }
                self.loading = None;
                if !page.front_page.is_empty() {
                    self.front_items = page.front_page.clone();
                }
                self.page = Some(page);
                self.show_page(ctx);
            }
            "PurchaseOK" => self.confirmation = None,
            "PurchaseError" => {
                let code = r.int().unwrap_or(0);
                let summary = if code > 0 {
                    format!("${{catalog.alert.purchaseerror.description.{code}}}")
                } else {
                    "${catalog.alert.purchaseerror.description}".to_string()
                };
                ctx.emit(alert(AlertKind::Alert, "${catalog.alert.purchaseerror.title}", summary));
                self.confirmation = None;
            }
            "NotEnoughBalance" => {
                let (Ok(balance), Some(boot)) = (parse_not_enough_balance(r), ctx.state.boot.clone()) else { return };
                if let Some(event) = not_enough(&boot.gamedata, &balance) {
                    ctx.emit(event);
                }
            }
            "CatalogPublished" => {
                self.requested = false;
                self.navigation = None;
                self.page = None;
                if self.visible {
                    self.visible = false;
                    self.toggle(ctx);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Toolbar(ToolbarIcon::Catalogue) => self.toggle(ctx),
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Release { .. } => self.drag = None,
            Event::Hover { x, y } => self.hover(ctx, x as i32, y as i32),
            Event::Wheel { steps, x, y } => {
                if let Some(view) = self.view.as_mut().filter(|_| self.visible) {
                    view.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.visible && self.confirmation.is_none() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if self.view.is_none() {
            let Some(mut view) = CatalogView::new(&ui.catalog) else {
                log::warn!("catalogue window layout is incomplete");
                self.visible = false;
                return;
            };
            view.window.origin = START;
            self.view = Some(view);
            self.rebuild_tabs(ctx);
            if self.page.is_some() {
                self.show_page(ctx);
            }
        }
        if self.dirty {
            self.dirty = false;
            if let Some(view) = self.view.as_mut() {
                crate::windows::autosize(&mut view.window, ui, &mut ctx.state.text);
            }
        }
        self.draw_images(ctx);
        if let (Some(rotatable), Some(view)) = (self.rotatable, self.view.as_mut()) {
            view.set_rotatable(rotatable);
        }
        let state = &mut *ctx.state;
        if self.visible
            && let Some(view) = self.view.as_ref()
        {
            let mut slots: Vec<(&str, &[Quad])> = self.icons.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect();
            slots.push((CANVAS, &self.canvas));
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(&view.window, &mut state.ui);
        }
        if let Some(c) = self.confirmation.as_mut() {
            crate::windows::autosize(&mut c.window, ui, &mut state.text);
            let slots: [(&str, &[Quad]); 1] = [(IMAGE_SLOT, &self.product_image)];
            WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(&c.window, &mut state.ui);
        }
    }
}
