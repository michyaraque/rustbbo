use proto::messages::{CollectibleItem, GetRecyclerPrizes, PrizeProduct, RecyclerPrize, RecyclerPrizeContent, RecyclerPrizeLevel};
use render::Quad;
use ui::layout::Node;
use ui::window::Window;

use crate::collectibles::names::{CHAT_STYLE, FLOOR_ITEM, UNKNOWN, WALL_ITEM};
use crate::collectibles::preview::ProductPreview;
use crate::content::localization::fill;
use crate::host::{Boot, Ctx, State};
use crate::modules::game_catalog::pictures::Pictures;
use crate::modules::game_catalog::view::CatalogView;
use crate::windows::lists;

pub const WIDGET: &str = "recyclerPrizesWidget";
const LEVEL_VIEW: &str = "recycler_prizes_widget_level_item";
const LIST: &str = "itemList";
const PRODUCT_VIEW: &str = "productView";
const VIEWER: &str = "product_viewer";
const PREVIEW_SLOT: &str = "prize_preview";
const PRIZE: &str = "prize_";
const HIGHLIGHT: &str = "ITEM_HILIGHT";
const STARS: [&str; 8] = ["bronze", "silver", "gold", "diamond", "ruby", "pink", "green", "grey"];
const FLOOR: &str = "s";
const WALL: &str = "i";
const CHAT: &str = "chat_style";

pub struct Prizes {
    preview: ProductPreview,
    products: Vec<(CollectibleItem, String)>,
    selected: Option<usize>,
    shown: bool,
}

fn product_type(kind: &str) -> i16 {
    match kind {
        CHAT => CHAT_STYLE,
        WALL => WALL_ITEM,
        FLOOR => FLOOR_ITEM,
        _ => UNKNOWN,
    }
}

fn title(boot: &Boot, product: &PrizeProduct) -> String {
    let furnidata = &boot.gamedata.furnidata;
    let furni = match product.kind.as_str() {
        FLOOR => furnidata.floor(product.type_id),
        WALL => furnidata.wall(product.type_id),
        _ => None,
    };
    let bubble = || boot.content.products.name(&format!("chat_bubble_{}", product.type_id)).filter(|_| product.kind == CHAT);
    furni.map(|furni| furni.name.to_string()).or_else(|| bubble().map(str::to_owned)).unwrap_or_default()
}

fn star(level: i32) -> &'static str {
    usize::try_from(level - 1).ok().and_then(|index| STARS.get(index)).copied().unwrap_or(STARS[0])
}

impl Prizes {
    pub fn open(ctx: &mut Ctx, window: &mut Window, known: Option<&[RecyclerPrizeLevel]>) -> Self {
        if let Some(widget) = window.node_mut(PRODUCT_VIEW).and_then(|view| view.find_mut(VIEWER)) {
            ProductPreview::build(ctx.state, widget, PREVIEW_SLOT);
        }
        for part in ["ctlg_product_name", "ctlg_description"] {
            window.caption(part, "");
        }
        if known.is_none() {
            ctx.post(&GetRecyclerPrizes);
        }
        Self { preview: ProductPreview::new(PREVIEW_SLOT), products: Vec::new(), selected: None, shown: false }
    }

    pub fn is_filled(&self) -> bool {
        self.shown
    }

    pub fn fill(&mut self, ctx: &mut Ctx, view: &mut CatalogView, levels: &[RecyclerPrizeLevel]) {
        self.shown = true;
        let (Some(boot), Some(template)) = (ctx.state.boot.clone(), ctx.state.instantiate(LEVEL_VIEW)) else { return };
        let rows: Vec<Node> = levels.iter().map(|level| self.level(&boot, ctx.state, view, &template, level)).collect();
        if let Some(list) = lists::items_mut(&mut view.window.root, LIST) {
            list.children = rows;
        }
        if levels.first().is_some_and(|level| !level.prizes.is_empty()) {
            self.select(ctx.state, &mut view.window, 0);
        }
    }

    fn level(&mut self, boot: &Boot, state: &State, view: &CatalogView, template: &Node, level: &RecyclerPrizeLevel) -> Node {
        let texts = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        let mut row = template.clone();
        let rare = level.id != 1;
        let odds = fill(&texts("recycler.prizes.odds"), "odds", &format!("1:{}", level.odds));
        for (name, caption, visible) in [
            ("level_title", Some(texts(&format!("recycler.prizes.category.{}", level.id))), true),
            ("level_chances", rare.then_some(odds), rare),
            ("level_splitter", None, level.id > 1),
        ] {
            if let Some(node) = row.find_mut(name) {
                node.visible = visible;
                if let Some(caption) = caption {
                    node.caption = caption;
                }
            }
        }
        if let Some(icon) = row.find_mut("star_icon") {
            icon.vars.insert("asset_uri".into(), format!("star_small_{}", star(level.id)).into());
        }
        let pictures = Pictures::new(boot, &state.assets.aliases);
        if let Some(grid) = row.find_mut("itemGrid") {
            grid.children = level.prizes.iter().map(|prize| self.cell(boot, &pictures, view, prize)).collect();
        }
        row
    }

    fn cell(&mut self, boot: &Boot, pictures: &Pictures, view: &CatalogView, prize: &RecyclerPrize) -> Node {
        let index = self.products.len();
        let name = format!("{PRIZE}{index}");
        let (item, title, picture, bundled) = match &prize.content {
            RecyclerPrizeContent::Single(product) => {
                let item = CollectibleItem {
                    product_type: product_type(&product.kind),
                    item_type_id: product.type_id.to_string(),
                    ..CollectibleItem::default()
                };
                (item, title(boot, product), pictures.prize(product), None)
            }
            RecyclerPrizeContent::Deal(products) => {
                let item = CollectibleItem { product_type: UNKNOWN, item_type_id: "-1".into(), ..CollectibleItem::default() };
                (item, String::new(), pictures.deal(), Some(products.len()))
            }
        };
        self.products.push((item, title));
        view.plain_cell(&name, picture.asset(), bundled)
    }

    fn select(&mut self, state: &State, window: &mut Window, index: usize) {
        let before = self.selected.replace(index);
        for (index, lit) in before.map(|index| (index, false)).into_iter().chain([(index, true)]) {
            if let Some(highlight) = window.node_mut(&format!("{PRIZE}{index}")).and_then(|cell| cell.find_tag_mut(HIGHLIGHT)) {
                highlight.visible = lit;
            }
        }
        let Some((item, title)) = self.products.get(index) else { return };
        window.caption("ctlg_product_name", title.clone());
        if let Some(root) = window.node_mut(PRODUCT_VIEW) {
            self.preview.show(root, state, item);
        }
    }

    pub fn click(&mut self, state: &State, window: &mut Window, path: &[String]) -> bool {
        let Some(index) = path.iter().find_map(|name| name.strip_prefix(PRIZE)?.parse().ok()) else { return false };
        self.select(state, window, index);
        true
    }

    pub fn draw(&mut self, ctx: &mut Ctx) {
        let now_ms = ctx.time() * 1000.0;
        self.preview.draw(ctx.state, now_ms);
    }

    pub fn slots<'a>(&'a self, slots: &mut Vec<(&'a str, &'a [Quad])>) {
        slots.push((self.preview.slot(), self.preview.quads()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_levels_take_the_first_star() {
        assert_eq!([1, 5, 8, 9, 0].map(star), ["bronze", "ruby", "grey", "bronze", "bronze"]);
    }

    #[test]
    fn prizes_are_previewed_by_their_kind() {
        assert_eq!(["s", "i", "chat_style", "deal"].map(product_type), [FLOOR_ITEM, WALL_ITEM, CHAT_STYLE, UNKNOWN]);
    }
}
