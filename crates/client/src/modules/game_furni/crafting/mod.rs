mod bench;
mod icons;
mod info;
mod progress;
mod view;
mod views;

use assets::gamedata::Furnidata;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    Craft, CraftSecret, CraftableProducts, CraftedProduct, CraftingRecipe, CraftingRecipesAvailable, CraftingResult, GetCraftableProducts,
    GetCraftingRecipe, GetCraftingRecipesAvailable,
};
use proto::wire::{Reader, WireResult};

use self::bench::{Bench, MixerClick, Mode, Stock};
use self::icons::{Icons, Look};
use self::info::{Icon, Info};
use self::progress::{Advance, Progress};
use self::view::{Cell, Crafter, CraftingView, Grid, Press};
use super::actions;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::session::owned_furni::{FurniKind, OwnedFurni};
use crate::windows::WindowPainter;
use crate::windows::dialog::named;

const NAME: &str = "game_furni_crafting";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Recipe {
    kind: FurniKind,
    code: String,
    product: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Request {
    #[default]
    None,
    Inventory,
    Products,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Work {
    #[default]
    Idle,
    Preparing(Progress),
    Sent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Supplies {
    #[default]
    Current,
    Changing,
    Requested,
}

#[derive(Default)]
struct Table {
    recipes: Vec<Recipe>,
    selected: Option<Recipe>,
    bench: Bench,
    work: Work,
    supplies: Supplies,
    icons: Icons,
}

#[derive(Default)]
pub struct Crafting {
    furni_id: Option<i32>,
    request: Request,
    view: Option<CraftingView>,
    table: Table,
}

impl ModuleDef<Client> for Crafting {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Crafting table with its recipes, ingredients and secret mixtures")
        .deps(&["game_furni"])
        .later(&["game_inventory"])
        .packets(&["CraftableProducts", "CraftingRecipe", "CraftingRecipesAvailable", "CraftingResult", "FurniListInvalidate"])
        .layer(156);
}

fn kind_of(furnidata: &Furnidata, class: &str) -> Option<FurniKind> {
    let floor = furnidata.find_floor(class).map(|kind| FurniKind { type_id: kind.id, wall: false });
    floor.or_else(|| furnidata.find_wall(class).map(|kind| FurniKind { type_id: kind.id, wall: true }))
}

fn name_of(furnidata: &Furnidata, kind: FurniKind) -> &str {
    let data = if kind.wall { furnidata.wall(kind.type_id) } else { furnidata.floor(kind.type_id) };
    data.map(|data| &*data.name).unwrap_or_default()
}

fn look(available: bool) -> Look {
    if available { Look::Available } else { Look::Missing }
}

impl Table {
    fn is_busy(&self) -> bool {
        self.work != Work::Idle
    }

    fn accepts_ingredients(&self) -> bool {
        !self.is_busy() && self.supplies == Supplies::Current
    }

    fn load(&mut self, state: &State, products: CraftableProducts) {
        let Some(boot) = state.boot.as_ref() else { return };
        let furnidata = &boot.gamedata.furnidata;
        let stock = products.ingredient_classes.iter().filter_map(|class| kind_of(furnidata, class));
        self.bench.fill(stock.map(|kind| Stock::new(kind, state.owned_furni.items(kind))).collect());
        let recipe = |product: CraftedProduct| {
            Some(Recipe { kind: kind_of(furnidata, &product.class)?, code: product.recipe_code, product: product.product_code })
        };
        self.recipes = products.recipes.into_iter().filter_map(recipe).collect();
    }

    fn show_recipes(&mut self, state: &State, view: &mut CraftingView) {
        let Some(boot) = state.boot.as_ref() else { return };
        view.fill(Grid::Recipes, self.recipes.iter().map(|recipe| Cell { name: name_of(&boot.gamedata.furnidata, recipe.kind), count: 0 }));
        self.icons.set(Grid::Recipes, self.recipes.iter().map(|recipe| (recipe.kind, Look::Available)));
    }

    fn show_bench(&mut self, state: &State, view: &mut CraftingView) {
        let Some(boot) = state.boot.as_ref() else { return };
        let name = |kind| name_of(&boot.gamedata.furnidata, kind);
        let (stock, mixer) = (self.bench.stock(), self.bench.mixer());
        view.fill(Grid::Stock, stock.iter().map(|stock| Cell { name: name(stock.kind), count: stock.count() }));
        view.fill(Grid::Mixer, mixer.iter().map(|mixed| Cell { name: name(mixed.kind), count: 0 }));
        self.icons.set(Grid::Stock, stock.iter().map(|stock| (stock.kind, look(stock.count() > 0))));
        self.icons.set(Grid::Mixer, mixer.iter().map(|mixed| (mixed.kind, look(mixed.item.is_some()))));
    }
}

impl Crafting {
    fn open(&mut self, ctx: &mut Ctx, furni_id: i32) {
        if self.view.is_some() {
            return;
        }
        self.furni_id = Some(furni_id);
        if self.request == Request::None {
            self.request = Request::Inventory;
            ctx.state.owned_furni.watch();
        }
    }

    fn hide(&mut self) {
        self.view = None;
        self.table = Table::default();
    }

    fn leave(&mut self, state: &mut State) {
        if self.furni_id.is_some() {
            state.owned_furni = OwnedFurni::Unwatched;
            *self = Self::default();
        }
    }

    fn inform(&mut self, state: &mut State, info: Info) {
        let (Some(boot), Some(view)) = (state.boot.clone(), self.view.as_mut()) else { return };
        match info.icon() {
            Icon::Kept => {}
            Icon::Empty => self.table.icons.show_info(None),
            Icon::Shown(kind) => self.table.icons.show_info(Some(kind)),
        }
        let texts = &boot.gamedata.texts;
        view.describe(info.texts(texts, |kind| name_of(&boot.gamedata.furnidata, kind).into()));
        let owner = self.furni_id.is_some_and(|id| actions::is_owner(state, id));
        let crafter = if owner { Crafter::Owner } else { Crafter::Visitor };
        view.button(info.button(), crafter, |key| texts.get(key).unwrap_or_default());
        view.settle(state);
    }

    fn refresh_bench(&mut self, state: &mut State) {
        if let Some(view) = self.view.as_mut() {
            self.table.show_bench(state, view);
            view.settle(state);
        }
    }

    fn title(&mut self, title: &str) {
        if let Some(view) = self.view.as_mut() {
            view.title(title);
        }
    }

    fn products(&mut self, ctx: &mut Ctx, products: CraftableProducts) {
        self.request = Request::None;
        if self.furni_id.is_none() {
            return;
        }
        if products.is_empty() {
            return self.hide();
        }
        if self.view.is_none() {
            self.view = CraftingView::open(ctx.state);
            self.inform(ctx.state, Info::Start);
        }
        self.table.load(ctx.state, products);
        self.table.supplies = Supplies::Current;
        if let Some(view) = self.view.as_mut() {
            self.table.show_recipes(ctx.state, view);
        }
        self.refresh_bench(ctx.state);
    }

    fn select_recipe(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(recipe) = self.table.recipes.get(index).cloned().filter(|_| !self.table.is_busy()) else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.title(name_of(&boot.gamedata.furnidata, recipe.kind));
        ctx.post(&GetCraftingRecipe(recipe.code.clone()));
        self.table.selected = Some(recipe);
    }

    fn show_recipe(&mut self, state: &mut State, recipe: &CraftingRecipe) {
        let Some(boot) = state.boot.clone().filter(|_| self.view.is_some()) else { return };
        self.table.bench.enter(Mode::Public);
        self.inform(state, Info::RecipeEmpty);
        self.table.bench.clear_mixer();
        let mut complete = true;
        for ingredient in &recipe.0 {
            let Some(kind) = kind_of(&boot.gamedata.furnidata, &ingredient.class) else { return self.refresh_bench(state) };
            let count = usize::try_from(ingredient.count).unwrap_or(0);
            complete &= self.table.bench.show_ingredient(kind, count, state.owned_furni.items(kind));
        }
        self.refresh_bench(state);
        if let Some(kind) = self.table.selected.as_ref().map(|selected| selected.kind) {
            self.inform(state, if complete { Info::RecipeComplete(kind) } else { Info::RecipeIncomplete(kind) });
        }
    }

    fn mix(&mut self, ctx: &mut Ctx, index: usize) {
        if !self.table.accepts_ingredients() || !self.table.bench.mix_stock(index) {
            return;
        }
        self.title("");
        self.mixture_changed(ctx);
    }

    fn click_mixed(&mut self, ctx: &mut Ctx, index: usize) {
        if !self.table.accepts_ingredients() {
            return;
        }
        match self.table.bench.click_mixed(index) {
            MixerClick::Missing(kind) => self.inform(ctx.state, Info::NotInInventory(kind)),
            MixerClick::Removed => self.mixture_changed(ctx),
            MixerClick::Nothing => {}
        }
    }

    fn mixture_changed(&mut self, ctx: &mut Ctx) {
        self.refresh_bench(ctx.state);
        let items = self.table.bench.mixed_items();
        if items.is_empty() {
            return self.inform(ctx.state, Info::MixerEmpty);
        }
        self.table.icons.show_info(None);
        self.inform(ctx.state, Info::Working);
        if let Some(furni_id) = self.furni_id {
            ctx.post(&GetCraftingRecipesAvailable { furni_id, items });
        }
    }

    fn prepare(&mut self, now_ms: f64) {
        self.table.work = Work::Preparing(Progress::start(now_ms));
        if let Some(view) = self.view.as_mut() {
            view.start_progress();
        }
    }

    fn cancel(&mut self) {
        self.table.work = Work::Idle;
        if let Some(view) = self.view.as_mut() {
            view.stop_progress();
            view.show_button();
        }
    }

    fn craft(&mut self, ctx: &mut Ctx) {
        self.table.work = Work::Sent;
        if let Some(view) = self.view.as_mut() {
            view.stop_progress();
        }
        let (Some(furni_id), Some(boot)) = (self.furni_id, ctx.state.boot.clone()) else { return };
        match self.table.bench.mode() {
            Mode::Secret => {
                let items = self.table.bench.mixed_items();
                self.inform(ctx.state, Info::Working);
                self.table.supplies = Supplies::Changing;
                ctx.post(&CraftSecret { furni_id, items });
            }
            Mode::Public => {
                let known = |recipe: &&Recipe| boot.content.products.name(&recipe.product).is_some();
                let Some(recipe_code) = self.table.selected.as_ref().filter(known).map(|recipe| recipe.code.clone()) else { return };
                self.inform(ctx.state, Info::Working);
                self.table.supplies = Supplies::Changing;
                ctx.post(&Craft { furni_id, recipe_code });
            }
            Mode::None => {}
        }
    }

    fn crafted(&mut self, state: &mut State, result: &CraftingResult) {
        self.table.work = Work::Idle;
        self.table.bench.clear_mixer();
        self.refresh_bench(state);
        match &result.product {
            Some(product) => {
                let furnidata = state.boot.as_ref().map(|boot| &boot.gamedata.furnidata);
                let kind =
                    furnidata.and_then(|data| data.find_floor(&product.class)).map(|kind| FurniKind { type_id: kind.id, wall: false });
                if let Some(kind) = kind {
                    self.inform(state, Info::Crafted(kind));
                }
            }
            None => {
                self.table.supplies = Supplies::Current;
                self.inform(state, Info::MixerEmpty);
            }
        }
    }

    fn receive(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "CraftableProducts" => self.products(ctx, CraftableProducts::parse(r)?),
            "CraftingRecipe" => self.show_recipe(ctx.state, &CraftingRecipe::parse(r)?),
            "CraftingRecipesAvailable" => {
                let available = CraftingRecipesAvailable::parse(r)?;
                self.inform(ctx.state, Info::of_mixture(available.count, available.complete));
            }
            "CraftingResult" => self.crafted(ctx.state, &CraftingResult::parse(r)?),
            _ => {
                if let (Some(furni_id), Supplies::Changing) = (self.furni_id, self.table.supplies) {
                    self.table.supplies = Supplies::Requested;
                    ctx.send("RequestFurniInventory", |_| {});
                    ctx.post(&GetCraftableProducts(furni_id));
                }
            }
        }
        Ok(())
    }

    fn press(&mut self, ctx: &mut Ctx, press: Press) {
        match press {
            Press::Cell(Grid::Recipes, index) => self.select_recipe(ctx, index),
            Press::Cell(Grid::Stock, index) => self.mix(ctx, index),
            Press::Cell(Grid::Mixer, index) => self.click_mixed(ctx, index),
            Press::Craft => self.prepare(ctx.time() * 1000.0),
            Press::Cancel => self.cancel(),
        }
    }
}

impl Module<Client> for Crafting {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.receive(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::Crafting } => return self.open(ctx, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => return self.leave(ctx.state),
            _ => {}
        }
        let Some(view) = self.view.as_mut() else { return };
        view.follow(&ctx.state.ui, event);
        match *event {
            Event::Press { x, y } => {
                if let Some(press) = view.pressed(&ctx.state.ui, x as i32, y as i32) {
                    self.press(ctx, press);
                }
            }
            Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let closed = view.window.accepts(&ctx.state.ui, x, y)
                    && view.window.hit(x, y).is_some_and(|path| named(&path, "header_button_close"));
                if closed {
                    self.hide();
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(furni_id) = self.furni_id else { return };
        if !ctx.state.furni.floor.contains_key(&furni_id) {
            return self.leave(ctx.state);
        }
        if self.request == Request::Inventory && ctx.state.owned_furni.is_listed() {
            self.request = Request::Products;
            ctx.post(&GetCraftableProducts(furni_id));
        }
        let Work::Preparing(progress) = &mut self.table.work else { return };
        match progress.advance(ctx.time() * 1000.0) {
            Advance::Waiting => {}
            Advance::Moved(done) => {
                if let Some(view) = self.view.as_mut() {
                    view.progress(done);
                }
            }
            Advance::Finished => self.craft(ctx),
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(view) = self.view.as_mut() else { return };
        view.fit(state.screen.size());
        self.table.icons.paint(state, |grid| view.visible(grid));
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&self.table.icons.bitmaps())
            .window(&mut view.window, &mut state.ui);
    }
}
