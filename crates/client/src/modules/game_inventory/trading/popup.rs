use assets::gamedata::color_index;
use proto::messages::{CollectibleItem, TradeItem};
use render::{Clip, Quad};
use ui::skin::Rect;
use ui::window::Window;

use super::model::Offered;
use super::view::{Side, TradeClick, classify};
use crate::collectibles::names::item_name;
use crate::collectibles::preview::ProductPreview;
use crate::content::dates;
use crate::content::localization::fill;
use crate::host::{Boot, Ctx, Frame, State};
use crate::imaging::furni_image::{FurniImages, FurniLook, item_class};
use crate::imaging::image_box;
use crate::imaging::item_overlay::Mark;
use crate::imaging::photos::data::{PhotoData, PhotoSource};
use crate::imaging::photos::extra_data::ExtraDataRequest;
use crate::modules::game_inventory::Inventory;
use crate::modules::game_sound::song_info;
use crate::windows::WindowPainter;

const VIEW: &str = "item_popup";
const NAME: &str = "item_name_text";
const IMAGE: &str = "item_image";
const ARROW: &str = "arrow_pointer";
const ARROW_ASSET: &str = "popup_arrow_left_png";
const ARROW_SIZE: (i32, i32) = (6, 11);
const PLAQUE: &str = "unique_item_overlay_widget";
const TOKEN_IMAGE: &str = "nft_image";
const TOKEN_ICON: &str = "nft_overlay_icon";
const TOKEN_SLOT: &str = "item_popup_token";
const TOKEN_MARGIN: i32 = 28;
const IMAGE_MARGIN: i32 = 10;
const BOUNDS_MARGIN: i32 = -5;
const MAX_WIDTH: i32 = 180;
const MAX_HEIGHT: i32 = 200;
const HIDE_DELAY_MS: f64 = 100.0;
const DIRECTION: i32 = 180;
const COINS_NAME: &str = "purse_coins";
const COINS_ICON: &str = "inventory_furni_icon_credits";
const SONG_NAME: &str = "songdisc.info";
const PHOTO_CLASS: &str = "external_image";
const POSTER: i32 = 6;
const TRAX_SONG: i32 = 8;
const ECOTRON_BOX: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cell {
    side: Side,
    index: usize,
}

enum Picture {
    Furni { class: String, state: i32 },
    Asset(String),
    PhotoName(ExtraDataRequest),
    Photo(String),
    Token,
    Empty,
}

struct Content {
    name: String,
    picture: Picture,
    mark: Option<Mark>,
    awaited_song: Option<i32>,
}

pub struct ItemPopup {
    window: Option<Window>,
    hovered: Option<Cell>,
    shown: Option<Cell>,
    picture: Picture,
    awaited_song: Option<i32>,
    hide_at: Option<f64>,
    plaque_lost: bool,
    painted: Option<u64>,
    furni: FurniImages,
    token: ProductPreview,
    quads: Vec<Quad>,
}

impl Default for ItemPopup {
    fn default() -> Self {
        Self {
            window: None,
            hovered: None,
            shown: None,
            picture: Picture::Empty,
            awaited_song: None,
            hide_at: None,
            plaque_lost: false,
            painted: None,
            furni: FurniImages::default(),
            token: ProductPreview::new(TOKEN_SLOT),
            quads: Vec::new(),
        }
    }
}

fn song_label(boot: &Boot, ctx: &mut Ctx, song: i32) -> Option<String> {
    let card = song_info(ctx, song)?;
    let text = boot.gamedata.texts.get(SONG_NAME).unwrap_or_default();
    Some(fill(&fill(&text, "name", &card.name), "author", &card.creator))
}

fn photo(boot: &Boot, state: &State, data: &str) -> Picture {
    let Some(photo) = PhotoData::parse(data) else { return Picture::Empty };
    let source = PhotoSource::configured(&boot.gamedata.variables);
    if let Some(id) = photo.external_id() {
        return Picture::PhotoName(ExtraDataRequest::start(&state.assets.http, &source.extra_data, id));
    }
    let name = photo.text("w", None);
    match source.image_base {
        Some(base) if !name.is_empty() => Picture::Photo(format!("{base}{name}")),
        _ => Picture::Empty,
    }
}

fn describe(boot: &Boot, ctx: &mut Ctx, item: &TradeItem) -> Content {
    let furnidata = &boot.gamedata.furnidata;
    let kind = if item.wall { furnidata.wall(item.type_id) } else { furnidata.floor(item.type_id) };
    let mut name = kind.map(|kind| kind.name.to_string()).unwrap_or_default();
    let mut awaited_song = None;
    match item.category {
        POSTER => name = boot.gamedata.texts.get(&format!("poster_{}_name", item.data.state)).unwrap_or_default(),
        ECOTRON_BOX => name = format!("{name} {}", dates::written(item.created)),
        TRAX_SONG => match song_label(boot, ctx, item.extra) {
            Some(label) => name = label,
            None => awaited_song = Some(item.extra),
        },
        _ => {}
    }
    if furnidata.wall(item.type_id).is_some_and(|kind| kind.classname.contains(PHOTO_CLASS)) {
        return Content { name, picture: photo(boot, ctx.state, &item.data.state), mark: None, awaited_song };
    }
    let class = item_class(furnidata, item.wall, item.type_id, &item.data.state);
    let picture = class.map_or(Picture::Empty, |class| Picture::Furni { class, state: item.data.state.parse().unwrap_or(0) });
    Content { name, picture, mark: Mark::limited(&item.data), awaited_song }
}

impl ItemPopup {
    fn window(&mut self, state: &mut State) -> Option<&mut Window> {
        if self.window.is_none() {
            let mut root = state.instantiate(VIEW)?;
            root.clipping = false;
            if let Some(arrow) = root.find_mut(ARROW) {
                arrow.kind = "static_bitmap".into();
                arrow.vars.insert("asset_uri".into(), ARROW_ASSET.into());
                (arrow.rect.w, arrow.rect.h) = ARROW_SIZE;
                arrow.rect.x = 1 - ARROW_SIZE.0;
            }
            if let Some(widget) = root.find_mut(TOKEN_IMAGE) {
                ProductPreview::build(state, widget, TOKEN_SLOT);
            }
            self.window = Some(Window::new(root));
        }
        self.window.as_mut()
    }

    fn show_part(&mut self, token: bool) {
        let Some(window) = self.window.as_mut() else { return };
        window.show(TOKEN_IMAGE, token);
        window.show(TOKEN_ICON, token);
        window.show(IMAGE, !token);
    }

    fn show_token(&mut self, state: &mut State, name: String, item: &CollectibleItem) {
        if self.window(state).is_none() {
            return;
        }
        self.show_part(true);
        self.plaque_lost = true;
        self.picture = Picture::Token;
        let Some(window) = self.window.as_mut() else { return };
        window.caption(NAME, name);
        window.show(PLAQUE, false);
        if let Some(widget) = window.node_mut(TOKEN_IMAGE) {
            self.token.show(widget, state, item);
            window.root.rect.h = window.root.find(TOKEN_IMAGE).map_or(0, |image| image.rect.y + image.rect.h) + TOKEN_MARGIN;
        }
    }

    fn show_content(&mut self, state: &mut State, content: Content) {
        let overlays = state.overlays();
        if self.window(state).is_none() {
            return;
        }
        self.show_part(false);
        self.plaque_lost |= content.mark.is_none();
        self.picture = content.picture;
        self.awaited_song = content.awaited_song;
        self.painted = None;
        self.quads.clear();
        let Some(window) = self.window.as_mut() else { return };
        window.caption(NAME, content.name);
        if let (Some(overlays), Some(widget)) = (overlays, window.node_mut(PLAQUE)) {
            overlays.mark(widget, content.mark.filter(|_| !self.plaque_lost));
        }
        if !matches!(self.picture, Picture::PhotoName(_) | Picture::Photo(_)) {
            self.fit((1, 1));
        }
    }

    fn fit(&mut self, (width, height): (i32, i32)) {
        let Some(window) = self.window.as_mut() else { return };
        let outer = window.root.rect.w;
        let Some(image) = window.node_mut(IMAGE) else { return };
        image.rect = Rect::new((outer - width) / 2, image.rect.y, width, height);
        window.root.rect.h = image.rect.y + height + IMAGE_MARGIN;
    }

    fn paint(&mut self, state: &mut State, boot: &Boot, time_ms: f64) {
        if let Picture::PhotoName(request) = &self.picture
            && let Some(answer) = request.poll()
        {
            let url = answer.ok().and_then(|body| Some(PhotoData::parse(&body)?.text("url", None))).filter(|url| !url.is_empty());
            self.picture = url.map_or(Picture::Empty, Picture::Photo);
        }
        let epoch = state.assets.epoch();
        if self.painted == Some(epoch) {
            return;
        }
        self.quads.clear();
        let mut size = None;
        match &self.picture {
            Picture::Token => return self.token.draw(state, time_ms),
            Picture::Empty | Picture::PhotoName(_) => return,
            Picture::Furni { class, state: look } => {
                let look = FurniLook { class, state: *look, color: color_index(class) };
                self.furni.oriented(&mut state.assets, &boot.gamedata, look, DIRECTION, [0.0, 0.0], &mut self.quads);
                if let Some([left, top, right, bottom]) = image_box::extent(&self.quads) {
                    let (width, height) = (((right - left) as i32).min(MAX_WIDTH), ((bottom - top) as i32).min(MAX_HEIGHT));
                    let clip = Clip::Rect { x: 0.0, y: 0.0, w: width as f32, h: height as f32 };
                    self.quads.iter_mut().for_each(|quad| *quad = quad.translated(-left, -top).clip(clip));
                    size = Some((width, height));
                }
            }
            Picture::Asset(name) => {
                if let Some(image) = state.assets.image(name, || boot.content.ui.url(name)) {
                    self.quads.push(Quad::sprite(image, 0.0, 0.0, false));
                    size = Some((i32::from(image.w).min(MAX_WIDTH), i32::from(image.h).min(MAX_HEIGHT)));
                }
            }
            Picture::Photo(url) => {
                if let Some(image) = state.assets.image(url, || boot.content.ui.url(url)) {
                    let (width, height) = (i32::from(image.w).min(MAX_WIDTH), i32::from(image.h).min(MAX_HEIGHT));
                    let scale = MAX_WIDTH as f32 / f32::from(image.w.max(1));
                    let clip = Clip::Rect { x: 0.0, y: 0.0, w: width as f32, h: height as f32 };
                    let scaled = Quad::sprite(image, 0.0, 0.0, false).scaled(f32::from(image.w) * scale, f32::from(image.h) * scale);
                    self.quads.push(scaled.clip(clip));
                    size = Some((width, height));
                }
            }
        }
        if let Some(size) = size {
            self.painted = Some(epoch);
            self.fit(size);
        }
    }

    fn place(&mut self, cell: Rect) {
        let Some(window) = self.window.as_mut() else { return };
        let height = window.root.rect.h;
        if let Some(arrow) = window.node_mut(ARROW) {
            arrow.rect.y = (height - ARROW_SIZE.1) / 2;
        }
        window.origin = (cell.x + cell.w + BOUNDS_MARGIN - window.root.rect.x, cell.y + (cell.h - height) / 2 - window.root.rect.y);
    }

    pub fn close(&mut self) {
        (self.shown, self.hovered, self.hide_at) = (None, None, None);
    }
}

impl Inventory {
    fn trade_cell(&self, x: i32, y: i32) -> Option<Cell> {
        if !self.trading.sub_view && !self.wired.sub_view {
            return None;
        }
        let path = self.view.as_ref().filter(|_| self.visible)?.window.hit(x, y)?;
        match classify(&path)? {
            TradeClick::Item(side, index) => Some(Cell { side, index }),
            _ => None,
        }
    }

    pub(in crate::modules::game_inventory) fn hover_trade_cell(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let cell = self.trade_cell(x, y);
        if std::mem::replace(&mut self.trading.popup.hovered, cell) == cell {
            return;
        }
        match cell {
            Some(cell) => self.show_trade_item(ctx, cell),
            None => self.trading.popup.hide_at = Some(ctx.time() * 1000.0 + HIDE_DELAY_MS),
        }
    }

    fn show_trade_item(&mut self, ctx: &mut Ctx, cell: Cell) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let parties = if self.wired.sub_view {
            (&self.wired.model.own, &self.wired.model.wired)
        } else {
            (&self.trading.model.own, &self.trading.model.other)
        };
        let party = if cell.side == Side::Own { parties.0 } else { parties.1 };
        let popup = &mut self.trading.popup;
        match party.cells().nth(cell.index) {
            Some(Offered::Token(stack)) => popup.show_token(ctx.state, item_name(&boot.gamedata, &stack.item), &stack.item),
            Some(Offered::Coins(_)) if cell.side == Side::Other => {
                let name = boot.gamedata.texts.get(COINS_NAME).unwrap_or_default();
                let content = Content { name, picture: Picture::Asset(COINS_ICON.into()), mark: None, awaited_song: None };
                popup.show_content(ctx.state, content);
            }
            Some(Offered::Furni(group)) => {
                let content = describe(&boot, ctx, group.peek());
                popup.show_content(ctx.state, content);
            }
            Some(Offered::Coins(_)) | None => return,
        }
        popup.shown = Some(cell);
        popup.hide_at = None;
    }

    pub(in crate::modules::game_inventory) fn draw_trade_popup(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let popup = &mut self.trading.popup;
        let Some(cell) = popup.shown else { return };
        let now_ms = ctx.time() * 1000.0;
        let anchor = self.view.as_ref().and_then(|view| view.window.rect_of(&cell.side.item(cell.index)));
        let Some(anchor) = anchor.filter(|_| popup.hide_at.is_none_or(|at| now_ms < at)) else {
            popup.close();
            return;
        };
        let Some(boot) = ctx.state.boot.clone() else { return };
        if let Some(song) = popup.awaited_song.filter(|song| ctx.state.sound.songs.contains_key(song)) {
            popup.awaited_song = None;
            let label = song_label(&boot, ctx, song).unwrap_or_default();
            if let Some(window) = popup.window.as_mut() {
                window.caption(NAME, label);
            }
        }
        popup.paint(ctx.state, &boot, now_ms);
        popup.place(anchor);
        let ItemPopup { window: Some(window), quads, token, .. } = popup else { return };
        let state = &mut *ctx.state;
        crate::windows::autosize(window, &boot.content.ui, &mut state.text);
        let slots = [(IMAGE, quads.as_slice()), (TOKEN_SLOT, token.quads())];
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .passive(window, &mut state.ui);
    }
}
