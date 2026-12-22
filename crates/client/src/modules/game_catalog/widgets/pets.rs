use assets::gamedata::Gamedata;
use proto::messages::{
    ApprovePetName, CatalogOffer, GetSellablePetPalettes, PetCustomPart, PetFigure, PetNameApproval, SellablePetPalette,
    SellablePetPalettes,
};
use ui::layout::Node;

use super::field;
use crate::content::pet_names::name_error;
use crate::engine::assets::AssetStore;
use crate::host::{AlertKind, Ctx, Focus, Frame};
use crate::imaging::pet_image::KEY_PREFIX;
use crate::imaging::product_icon::PetCanvas;
use crate::modules::game_catalog::pictures::{Drawing, Picture};
use crate::modules::game_catalog::price::Price;
use crate::modules::game_catalog::product::{alert, furni_of, offer_name};
use crate::modules::game_catalog::recolor::{CELL_ASSETS, CELL_SIZE};
use crate::modules::game_catalog::view::{Cells, PriceEdge, TEASER};
use crate::modules::game_catalog::{Catalog, NAME};
use crate::windows::WindowPainter;
use crate::windows::dropdown::{DropPopup, populate};

pub const NAME_FIELD: &str = "shop_pet_name";
const CLASSIC: &str = "petsWidget";
const MODERN: &str = "newPetsWidget";
const PARTS: &str = "petPreviewWidget";
const SHARED: [&str; 2] = ["purchaseWidget", "colourGridWidget"];
const COLOUR_GRID: &str = "colourGridWidget";
const PART_NAME: &str = "ctlg_product_name";
const PART_DESCRIPTION: &str = "ctlg_description";
const PART_GAP: i32 = 5;
const INPUT: &str = "name_input_text";
const BREEDS: &str = "type_drop_menu";
const BREED_NAME: &str = "pet_breed_text";
const ERROR_TITLE: &str = "${catalog.alert.purchaseerror.title}";
const NAME_MISSING: &str = "${catalog.alert.petname.empty}";
const FIRST_MODERN: i32 = 8;
const MAX_COLOURS: usize = 20;
const HORSE: i32 = 15;
const SOUTH_EAST: i32 = 90;
const SOUTH: i32 = 135;
const WHITE: u32 = 0xFF_FF_FF;
const HAIR: (i32, &str) = (2, "hair");
const TAIL: (i32, &str) = (3, "tail");
const NO_PART: i32 = -1;
const SAMPLE_PALETTE: i32 = 2;
const SAMPLE_BREED: i32 = 1;
const SHAMPOO: i32 = 13;
const CUSTOM_PART: i32 = 14;
const PART_SHAMPOO: i32 = 15;
const SADDLE: i32 = 16;
const FURRY: &[u32] = &[
    16743226, 16750435, 16764339, 16094464, 16498012, 16704690, 15586304, 16115545, 16513201, 8694111, 11585939, 14413767, 6664599,
    9553845, 12971486, 8358322, 10002885, 13292268, 10780600, 12623573, 14403561, 12418717, 14327229, 15517403, 14515069, 15764368,
    16366271, 11250603, 13948116, 16777215, 14256481, 14656129, 15848130, 14005087, 14337152, 15918540, 15118118, 15531929, 9764857,
    11258085,
];
const CROCODILE: &[u32] = &[
    16579283, 15378351, 8830016, 15257125, 9340985, 8949607, 6198292, 8703620, 9889626, 8972045, 12161285, 13162269, 8620113, 12616503,
    8628101, 13827840, 9764857,
];
const PALE: &[u32] = &[16777215, 15658734, 14540253];
const BEAR: &[u32] = &[16777215, 16053490, 15464440, 16248792, 15396319, 15007487];
const LION: &[u32] = &[16777215, 15658734, 14540253, 16767177, 16770205, 16751331];
const RHINO: &[u32] = &[13421772, 11447982, 16751331, 10149119, 16763290, 16743786];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Era {
    Classic,
    Modern,
}

impl Era {
    fn of(type_id: i32) -> Self {
        if type_id < FIRST_MODERN { Self::Classic } else { Self::Modern }
    }

    fn holders(self) -> (&'static str, &'static str) {
        match self {
            Self::Classic => (CLASSIC, MODERN),
            Self::Modern => (MODERN, CLASSIC),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purchase {
    Idle,
    Approving { gift: bool },
}

pub struct PetShop {
    type_id: i32,
    era: Era,
    product_code: String,
    palettes: Option<Vec<SellablePetPalette>>,
    palette: usize,
    colour: usize,
    name: String,
    purchase: Purchase,
    popup: Option<DropPopup>,
    drawn: Option<PetFigure>,
    coloured: bool,
}

fn type_of(product_code: &str) -> i32 {
    let digits = product_code.len() - product_code.bytes().rev().take_while(u8::is_ascii_digit).count();
    match digits {
        _ if product_code.is_empty() => 0,
        0 | 1 => -1,
        _ => product_code[digits..].parse().unwrap_or(-1),
    }
}

fn colours(type_id: i32) -> &'static [u32] {
    match type_id {
        0 | 1 => FURRY,
        2 => CROCODILE,
        3 | 5 => PALE,
        4 => BEAR,
        6 => LION,
        7 => RHINO,
        _ => &[],
    }
}

pub fn prune(page: &mut Node, offers: &[CatalogOffer]) {
    if page.find(CLASSIC).is_none() || page.find(MODERN).is_none() {
        return;
    }
    let Some(offer) = offers.first() else {
        for name in [CLASSIC, MODERN] {
            page.take(name);
        }
        return;
    };
    let (kept, dropped) = Era::of(type_of(&offer.localization)).holders();
    let mut spare = page.take(dropped);
    let Some(kept) = page.find_mut(kept) else { return };
    for name in SHARED {
        let Some(holder) = kept.find_mut(name).filter(|holder| holder.children.is_empty()) else { continue };
        if let Some(donor) = spare.as_mut().and_then(|spare| spare.find_mut(name)) {
            holder.children = std::mem::take(&mut donor.children);
        }
    }
}

fn library_palette(
    assets: &AssetStore,
    gamedata: &Gamedata,
    type_id: i32,
    wanted: impl Fn(&assets::palette::Palette) -> bool,
) -> Option<i32> {
    let name = gamedata.pets.name(type_id)?;
    let library = &assets.peek(&format!("{KEY_PREFIX}{name}"))?.library;
    library.palettes.iter().find(|palette| wanted(palette))?.id.parse().ok()
}

fn horse_parts(assets: &AssetStore, gamedata: &Gamedata) -> Vec<PetCustomPart> {
    let part = |(layer_id, tag): (i32, &str)| {
        let palette =
            library_palette(assets, gamedata, HORSE, |palette| palette.master && palette.tags.iter().any(|other| **other == *tag));
        PetCustomPart { layer_id, part_id: NO_PART, palette_id: palette.unwrap_or(NO_PART) }
    };
    vec![part(HAIR), part(TAIL)]
}

fn figure(type_id: i32, palette_id: i32, color: u32, custom_parts: Vec<PetCustomPart>) -> PetFigure {
    PetFigure { type_id, palette_id, color: format!("{color:06X}"), breed_id: 0, custom_parts }
}

impl PetShop {
    pub fn open(ctx: &mut Ctx, page: &mut Node, offers: &[CatalogOffer]) -> Option<Self> {
        let offer = offers.first()?;
        let type_id = type_of(&offer.localization);
        let era = Era::of(type_id);
        let holder = page.find_mut(era.holders().0)?;
        if let Some(input) = holder.find_mut(INPUT) {
            input.caption.clear();
        }
        if let Some(menu) = holder.find_mut(BREEDS) {
            menu.visible = false;
        }
        if let Some(name) = holder.find_mut(BREED_NAME) {
            name.caption.clear();
        }
        ctx.post(&GetSellablePetPalettes(offer.localization.clone()));
        Some(Self {
            type_id,
            era,
            product_code: offer.localization.clone(),
            palettes: None,
            palette: 0,
            colour: 0,
            name: String::new(),
            purchase: Purchase::Idle,
            popup: None,
            drawn: None,
            coloured: false,
        })
    }

    fn chosen(&self) -> Option<SellablePetPalette> {
        self.palettes.as_ref()?.get(self.palette).copied()
    }

    fn color(&self) -> u32 {
        match self.era {
            Era::Classic => colours(self.type_id).get(self.colour).copied().unwrap_or(WHITE),
            Era::Modern => WHITE,
        }
    }

    fn breed_key(&self, palette: SellablePetPalette) -> String {
        format!("pet.breed.{}.{}", self.type_id, palette.breed_id)
    }

    fn figure(&self, assets: &AssetStore, gamedata: &Gamedata) -> Option<PetFigure> {
        let parts = if self.type_id == HORSE { horse_parts(assets, gamedata) } else { Vec::new() };
        Some(figure(self.type_id, self.chosen()?.palette_id, self.color(), parts))
    }

    fn canvas(&self) -> PetCanvas {
        let (direction, zoom) = match (self.era, self.type_id) {
            (Era::Classic, _) => (SOUTH_EAST, 2),
            (Era::Modern, HORSE) => (SOUTH_EAST, 1),
            (Era::Modern, _) => (SOUTH, 2),
        };
        PetCanvas { area: (0, 0), direction, zoom }
    }

    fn order(&self) -> Option<String> {
        if self.era == Era::Classic && self.colour >= colours(self.type_id).len() {
            return None;
        }
        Some(format!("{}\n{}\n{:06X}", self.name, self.chosen()?.palette_id, self.color()))
    }
}

impl Catalog {
    fn redraw_pet(&mut self, ctx: &Ctx) {
        let (Some(pets), Some(boot)) = (self.widgets.pets.as_mut(), ctx.state.boot.as_ref()) else { return };
        let figure = pets.figure(&ctx.state.assets, &boot.gamedata);
        if figure == pets.drawn {
            return;
        }
        pets.drawn.clone_from(&figure);
        let picture = figure.map_or(Picture::Empty, |figure| Picture::Drawn(Drawing::Pet { figure, canvas: pets.canvas() }));
        self.drawings.show(TEASER.to_string(), picture);
    }

    fn colour_pets(&mut self, ctx: &Ctx) {
        let (Some(pets), Some(view), Some(boot)) = (self.widgets.pets.as_mut(), self.view.as_mut(), ctx.state.boot.as_ref()) else {
            return;
        };
        if pets.coloured {
            return;
        }
        let cells = Cells { assets: CELL_ASSETS, size: Some(CELL_SIZE) };
        if pets.era == Era::Classic {
            view.set_colour_cells(colours(pets.type_id), Some(pets.colour), cells);
            pets.coloured = true;
            return;
        }
        let Some(palettes) = &pets.palettes else { return };
        let library = boot.gamedata.pets.name(pets.type_id).and_then(|name| ctx.state.assets.peek(&format!("{KEY_PREFIX}{name}")));
        let Some(library) = library else { return };
        let pairs: Vec<(u32, u32)> = palettes
            .iter()
            .take(MAX_COLOURS)
            .filter_map(|palette| library.library.palette(&palette.palette_id.to_string()))
            .map(|palette| (palette.primary, palette.secondary))
            .collect();
        view.window.show(COLOUR_GRID, pairs.len() > 1);
        view.set_colour_pairs(&pairs, Some(pets.colour), cells);
        pets.coloured = true;
    }

    fn name_breed(&mut self, ctx: &Ctx) {
        let (Some(pets), Some(view), Some(boot)) = (self.widgets.pets.as_ref(), self.view.as_mut(), ctx.state.boot.as_ref()) else {
            return;
        };
        let name = |palette: SellablePetPalette| {
            let key = pets.breed_key(palette);
            boot.gamedata.texts.get(&key).unwrap_or(key)
        };
        match pets.era {
            Era::Modern => view.window.caption(BREED_NAME, pets.chosen().map(name).unwrap_or_default()),
            Era::Classic => {
                let breeds: Vec<String> = pets.palettes.iter().flatten().copied().map(name).collect();
                view.window.show(BREEDS, breeds.len() > 1);
                populate(&mut view.window, BREEDS, breeds, pets.palette as i32);
            }
        }
        view.window.arrange();
    }

    pub(super) fn palettes_received(&mut self, ctx: &Ctx, answer: SellablePetPalettes) {
        let Some(pets) = self.widgets.pets.as_mut().filter(|pets| pets.product_code == answer.product_code) else { return };
        let type_id = pets.type_id;
        pets.palettes = Some(answer.palettes.into_iter().filter(|palette| palette.type_id == type_id && palette.sellable).collect());
        pets.palette = 0;
        pets.coloured = false;
        self.name_breed(ctx);
        self.dirty = true;
    }

    pub(super) fn name_answered(&mut self, ctx: &mut Ctx, approval: &PetNameApproval) {
        let Some(pets) = self.widgets.pets.as_mut() else { return };
        let Purchase::Approving { gift } = std::mem::replace(&mut pets.purchase, Purchase::Idle) else { return };
        let texts = ctx.state.boot.as_ref().map(|boot| &boot.gamedata.texts);
        if let Some(problem) = texts.and_then(|texts| name_error(texts, approval.status, &approval.info)) {
            ctx.emit(alert(AlertKind::Alert, ERROR_TITLE, problem));
            return;
        }
        let Some(order) = pets.order() else { return };
        self.extra = order;
        self.confirm(ctx, gift);
    }

    pub(in crate::modules::game_catalog) fn buy_pet(&mut self, ctx: &mut Ctx, gift: bool) -> bool {
        let Some(pets) = self.widgets.pets.as_mut() else { return false };
        if pets.purchase != Purchase::Idle {
            return true;
        }
        if pets.name.is_empty() {
            ctx.emit(alert(AlertKind::Alert, ERROR_TITLE, NAME_MISSING));
        } else if pets.order().is_some() {
            pets.purchase = Purchase::Approving { gift };
            ctx.post(&ApprovePetName(pets.name.clone()));
        }
        true
    }

    pub(in crate::modules::game_catalog) fn pet_picture(&self) -> Option<Picture> {
        let pets = self.widgets.pets.as_ref()?;
        let canvas = PetCanvas { zoom: 1, ..pets.canvas() };
        pets.drawn.clone().map(|figure| Picture::Drawn(Drawing::Pet { figure, canvas }))
    }

    pub(super) fn click_pets(&mut self, ctx: &mut Ctx, path: &[String]) -> bool {
        let (Some(pets), Some(view), Some(boot)) = (self.widgets.pets.as_mut(), self.view.as_ref(), ctx.state.boot.clone()) else {
            return false;
        };
        let named = |name: &str| path.iter().any(|part| part == name);
        if named(INPUT) {
            ctx.state.focus = Some(Focus::new(NAME, NAME_FIELD, pets.name.clone()));
        } else if named(BREEDS) {
            pets.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, &view.window, BREEDS, ctx.state.ui.desktop);
        } else {
            return false;
        }
        true
    }

    pub(in crate::modules::game_catalog) fn click_breed_popup(&mut self, ctx: &Ctx, x: i32, y: i32) -> bool {
        let Some(pets) = self.widgets.pets.as_mut() else { return false };
        let Some(popup) = pets.popup.take() else { return false };
        let Some(index) = popup.picked(x, y) else { return popup.window.contains(x, y) };
        pets.palette = index;
        self.name_breed(ctx);
        self.redraw_pet(ctx);
        true
    }

    pub(in crate::modules::game_catalog) fn hover_breed_popup(&mut self, x: i32, y: i32) {
        if let Some(popup) = self.widgets.pets.as_mut().and_then(|pets| pets.popup.as_mut()) {
            popup.window.hover(x, y, false);
        }
    }

    pub(in crate::modules::game_catalog) fn pick_pet_colour(&mut self, ctx: &Ctx, index: usize) -> bool {
        let Some(pets) = self.widgets.pets.as_mut() else { return false };
        pets.colour = index;
        pets.coloured = false;
        if pets.era == Era::Modern {
            pets.palette = index;
        }
        self.name_breed(ctx);
        self.dirty = true;
        true
    }

    pub(super) fn observe_pet_name(&mut self, ctx: &Ctx) {
        let (Some(pets), Some(view)) = (self.widgets.pets.as_mut(), self.view.as_mut()) else { return };
        let typed = field(ctx, NAME_FIELD);
        let focused = typed.is_some();
        if let Some(text) = typed {
            pets.name = text;
        }
        if let Some(input) = view.window.node_mut(INPUT) {
            input.caption.clone_from(&pets.name);
            input.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
        }
    }

    pub(super) fn prepare_pets(&mut self, ctx: &mut Ctx) {
        self.colour_pets(ctx);
        self.redraw_pet(ctx);
    }

    pub(super) fn show_pet_offer(&mut self, ctx: &Ctx) {
        let price = self.selected.and_then(|index| self.page.as_ref()?.offers.get(index)).map(Price::of);
        let Some(view) = self.view.as_mut() else { return };
        for (widget, edge) in [(CLASSIC, PriceEdge::Bottom), (MODERN, PriceEdge::Bottom), (PARTS, PriceEdge::Top)] {
            view.price_teaser(widget, price.as_ref(), edge);
        }
        if let Some(pets) = self.widgets.pets.as_mut() {
            pets.drawn = None;
        }
        if self.view.as_ref().is_some_and(|view| view.has(PARTS)) {
            self.show_pet_part(ctx);
        }
    }

    fn show_pet_part(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let offer = self.selected.and_then(|index| self.page.as_ref()?.offers.get(index));
        let furni = offer.and_then(|offer| furni_of(&boot.gamedata, offer));
        let name = offer.map(|offer| offer_name(&boot.gamedata, &boot.content.products, offer)).unwrap_or_default();
        if let Some(view) = self.view.as_mut() {
            view.window.caption(PART_NAME, name);
            if offer.is_some() {
                view.window.caption(PART_DESCRIPTION, furni.map(|furni| furni.description.to_string()).unwrap_or_default());
            }
            let bottom = view.window.node_mut(PART_NAME).map(|name| name.rect.y + name.rect.h);
            if let (Some(bottom), Some(description)) = (bottom.filter(|_| offer.is_some()), view.window.node_mut(PART_DESCRIPTION)) {
                description.rect.y = bottom + PART_GAP;
            }
        }
        let sample = match furni {
            Some(furni) => part_sample(&ctx.state.assets, &boot.gamedata, furni.special_type, &furni.custom_params),
            None => offer.is_none().then(|| figure(HORSE, SAMPLE_PALETTE, WHITE, Vec::new())),
        };
        let canvas = PetCanvas { area: (0, 0), direction: SOUTH_EAST, zoom: 1 };
        let picture = sample.map_or(Picture::Empty, |figure| Picture::Drawn(Drawing::Pet { figure, canvas }));
        self.drawings.show(TEASER.to_string(), picture);
    }

    pub(super) fn draw_breed_popup(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(popup), Some(boot)) = (self.widgets.pets.as_mut().and_then(|pets| pets.popup.as_mut()), state.boot.as_ref()) else {
            return;
        };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut popup.window, &mut state.ui);
    }
}

fn numbers(list: Option<&&str>) -> Vec<i32> {
    list.map(|list| list.split(',').map(|number| number.parse().unwrap_or(NO_PART)).collect()).unwrap_or_default()
}

fn part_sample(assets: &AssetStore, gamedata: &Gamedata, category: i32, params: &str) -> Option<PetFigure> {
    let params: Vec<&str> = params.split(' ').collect();
    let type_id: i32 = params.first()?.parse().ok()?;
    let (first, second, third) = (numbers(params.get(1)), numbers(params.get(2)), numbers(params.get(3)));
    let at = |numbers: &[i32], index: usize| numbers.get(index).copied().unwrap_or(NO_PART);
    let sample = |parts: Vec<PetCustomPart>| Some(figure(type_id, SAMPLE_PALETTE, WHITE, parts));
    match category {
        SHAMPOO => {
            let tag = params.get(1)?;
            let dyed = |palette: &assets::palette::Palette| palette.breed == SAMPLE_BREED && palette.tag_name() == *tag;
            let palette = library_palette(assets, gamedata, type_id, dyed).unwrap_or(NO_PART);
            let parts = if type_id == HORSE { horse_parts(assets, gamedata) } else { Vec::new() };
            Some(figure(type_id, palette, WHITE, parts))
        }
        CUSTOM_PART if params.len() >= 4 => {
            let part = |(index, layer_id): (usize, &i32)| PetCustomPart {
                layer_id: *layer_id,
                part_id: at(&second, index),
                palette_id: at(&third, index),
            };
            sample(first.iter().enumerate().map(part).collect())
        }
        PART_SHAMPOO if params.len() >= 3 => {
            let part =
                |(index, layer_id): (usize, &i32)| PetCustomPart { layer_id: *layer_id, part_id: NO_PART, palette_id: at(&second, index) };
            sample(first.iter().enumerate().map(part).collect())
        }
        SADDLE if params.len() >= 4 => {
            sample(vec![PetCustomPart { layer_id: at(&first, 0), part_id: at(&second, 0), palette_id: at(&third, 0) }])
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shop(type_id: i32, palettes: &[i32]) -> PetShop {
        let palette = |palette_id: &i32| SellablePetPalette { type_id, breed_id: 1, palette_id: *palette_id, sellable: true, rare: false };
        PetShop {
            type_id,
            era: Era::of(type_id),
            product_code: String::new(),
            palettes: Some(palettes.iter().map(palette).collect()),
            palette: 0,
            colour: 0,
            name: "Biscuit".into(),
            purchase: Purchase::Idle,
            popup: None,
            drawn: None,
            coloured: false,
        }
    }

    #[test]
    fn the_pet_type_ends_the_product_code() {
        assert_eq!((type_of("a0 pet0"), type_of("a0 pet15"), type_of(""), type_of("pet"), type_of("12")), (0, 15, 0, -1, -1));
    }

    #[test]
    fn orders_carry_the_name_the_palette_and_the_colour() {
        let mut dog = shop(0, &[3, 4]);
        (dog.palette, dog.colour) = (1, 0);
        assert_eq!(dog.order().as_deref(), Some("Biscuit\n4\nFF7B3A"));
        assert_eq!(shop(9, &[7]).order().as_deref(), Some("Biscuit\n7\nFFFFFF"));
        assert_eq!(shop(9, &[]).order(), None);
    }

    #[test]
    fn only_the_half_of_the_page_for_the_pet_stays() {
        let named = |name: &str, children: Vec<Node>| Node { name: name.into(), children, ..Node::default() };
        let half = |name: &str, filled: Vec<Node>| named(name, vec![named("purchaseWidget", filled)]);
        let page = || named("", vec![half(CLASSIC, vec![named("buy", Vec::new())]), half(MODERN, Vec::new())]);
        let offer = |code: &str| CatalogOffer { localization: code.into(), ..CatalogOffer::default() };
        let mut modern = page();
        prune(&mut modern, &[offer("a0 pet9")]);
        assert!(modern.find(CLASSIC).is_none() && modern.find("buy").is_some());
        let mut classic = page();
        prune(&mut classic, &[offer("a0 pet2")]);
        assert!(classic.find(MODERN).is_none() && classic.find("buy").is_some());
        let mut empty = page();
        prune(&mut empty, &[]);
        assert!(empty.children.is_empty());
    }
}
