mod carousel;

use assets::gamedata::{Gamedata, color_index};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ClaimProduct, HasClaimedProduct, ProductClaimState};
use proto::wire::Reader;
use render::Quad;
use ui::layout::Node;
use ui::skin::State as Look;

use self::carousel::Carousel;
use crate::content::localization::fill;
use crate::host::{Client, Ctx, Event, Frame};
use crate::imaging::furni_image::{FurniImages, FurniLook};
use crate::imaging::image_box::extent;
use crate::imaging::product_icon::{Catalogue, Product, ProductIcons};
use crate::windows::view_panel::{Layer, Panel, has, is_close};

const VIEW: &str = "special_items_display";
const LINK: &str = "special_items_display/";
const CLAIM_ANSWER: &str = "HasClaimedProductResponse";
const FURNI: &str = "furni";
const ITEMS: &str = "item_rotation";
const ITEM_PREFIX: &str = "special_item_";
const PAGES: &str = "page_list";
const PAGE_PREFIX: &str = "special_page_";
const PAGE_IMAGE: &str = "page_image";
const PAGE_ON: &str = "progress_disk_etched_on";
const PAGE_OFF: &str = "progress_disk_etched_off";
const SPACER: &str = "claim_spacer";
const CLAIM_BOX: &str = "claim_container";
const CLAIM: &str = "claim_btn";
const CLAIM_HEIGHT: i32 = 20;
const ICON: &str = "product_icon";
const ICON_SLOT: &str = "special_item_icon";
const TITLE: &str = "item_title";
const DESCRIPTION: &str = "item_desc";
const SPOTLIGHTS: [&str; 2] = ["spotlight_base_img", "spotlight_img"];
const FADED: [&str; 3] = [TITLE, DESCRIPTION, ICON];
const ORBIT: (f64, f64) = (216.0, 73.0);
const ORBIT_ORIGIN: (f64, f64) = (-38.0, -113.0);
const DIRECTION: i32 = 90;
const INITIAL_STATE: i32 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    furni_id: i32,
    class: String,
    name: String,
    description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Claim {
    NotApplicable,
    Fetching,
    Browsing,
    Claimable,
    Claimed,
}

struct Showcase {
    panel: Panel,
    items: Vec<Item>,
    images: Vec<(String, Vec<Quad>)>,
    painted: Option<(u64, u64)>,
    visited: Vec<bool>,
    carousel: Carousel,
    icons: ProductIcons,
    plaque: Option<usize>,
    free_claim: String,
    claim: Claim,
}

#[derive(Default)]
pub struct SpecialItems {
    open: Option<Showcase>,
    furni: FurniImages,
}

impl ModuleDef<Client> for SpecialItems {
    const MANIFEST: Manifest = Manifest::new("game_catalog_special_items")
        .describe("Showcase of the furni of a campaign with its free gift")
        .deps(&["game_catalog"])
        .autoload(41)
        .layer(113)
        .packets(&[CLAIM_ANSWER]);
}

fn items(gamedata: &Gamedata, key: &str) -> Vec<Item> {
    let list = gamedata.variables.get(&format!("special_items.{key}.items")).unwrap_or_default();
    let item = |entry: &str| {
        let mut parts = entry.split(',');
        let (item, kind, class) = (parts.next()?, parts.next()?, parts.next()?);
        let furni = gamedata.furnidata.find_floor(class).filter(|_| kind == FURNI)?;
        let text = |part: &str| gamedata.texts.get(&format!("special_items.{key}.body.{item}.{part}")).unwrap_or_default();
        let name = Some(text("title")).filter(|name| !name.is_empty()).unwrap_or_else(|| furni.name.to_string());
        Some(Item { furni_id: furni.id, class: furni.classname.to_string(), name, description: text("desc") })
    };
    list.split(';').filter_map(item).collect()
}

fn set_image(node: &mut Node, asset: &str) {
    node.vars.insert("asset_uri".into(), asset.into());
}

impl Showcase {
    fn open(ctx: &mut Ctx, key: &str) -> Option<Self> {
        let boot = ctx.state.boot.clone()?;
        let items = items(&boot.gamedata, key);
        if items.is_empty() {
            return None;
        }
        let free_claim = boot.gamedata.variables.get(&format!("special_items.{key}.free_claim")).unwrap_or_default();
        let mut panel = Panel::open(ctx, VIEW, Layer::Window)?.centred();
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        panel.title(&fill(&text("special_items.title"), "set_name", &text(&format!("special_items.{key}.title"))));
        panel.caption("set_title", text(&format!("special_items.{key}.header.title")));
        panel.caption("set_desc", text(&format!("special_items.{key}.header.desc")));
        let pages = panel.window.node_mut(PAGES)?;
        let page = pages.children.first()?.clone();
        pages.children = (0..items.len()).map(|index| Node { name: format!("{PAGE_PREFIX}{index}").into(), ..page.clone() }).collect();
        let ring = panel.window.node_mut(ITEMS)?;
        let stand = ring.children.first()?.clone();
        ring.children = (0..items.len())
            .map(|index| Node {
                kind: "bitmap".into(),
                name: format!("{ITEM_PREFIX}{index}").into(),
                children: Vec::new(),
                ..stand.clone()
            })
            .collect();
        let claim = if free_claim.is_empty() { Claim::NotApplicable } else { Claim::Fetching };
        if claim == Claim::Fetching {
            ctx.post(&HasClaimedProduct(free_claim.clone()));
        }
        let mut showcase = Self {
            panel,
            images: (0..items.len()).map(|index| (format!("{ITEM_PREFIX}{index}"), Vec::new())).collect(),
            painted: None,
            visited: vec![false; items.len()],
            carousel: Carousel::new(items.len()),
            items,
            icons: ProductIcons::default(),
            plaque: None,
            free_claim,
            claim,
        };
        showcase.show_claim(ctx);
        showcase.visit();
        Some(showcase)
    }

    fn visit(&mut self) {
        let target = self.carousel.target();
        self.visited[target] = true;
        if let Some(pages) = self.panel.window.node_mut(PAGES) {
            for (index, page) in pages.children.iter_mut().enumerate() {
                if let Some(image) = page.find_mut(PAGE_IMAGE) {
                    set_image(image, if index == target { PAGE_ON } else { PAGE_OFF });
                }
            }
        }
    }

    fn settle_claim(&mut self, ctx: &Ctx) {
        if self.claim == Claim::Browsing && self.visited.iter().all(|visited| *visited) {
            self.claim = Claim::Claimable;
        }
        self.show_claim(ctx);
    }

    fn show_claim(&mut self, ctx: &Ctx) {
        let applies = self.claim != Claim::NotApplicable;
        self.panel.show(CLAIM_BOX, applies);
        let wanted = if applies { CLAIM_HEIGHT } else { 0 };
        let height = self.panel.window.node_mut(SPACER).map_or(wanted, |spacer| std::mem::replace(&mut spacer.rect.h, wanted));
        if height != wanted {
            let (w, h) = (self.panel.window.root.rect.w, self.panel.window.root.rect.h);
            self.panel.window.root.resize(w, h + wanted - height);
        }
        let key = if self.claim == Claim::Claimed { "special_items.claimed" } else { "special_items.claim" };
        let caption = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_default();
        if let Some(button) = self.panel.window.node_mut(CLAIM) {
            button.set_caption(&caption);
            button.state = if self.claim == Claim::Claimable { Look::Default } else { Look::Disabled };
        }
        self.panel.resettle();
    }

    fn show_plaque(&mut self, ctx: &Ctx) {
        let shown = self.carousel.plaque();
        let Some(index) = shown.filter(|_| shown != self.plaque) else { return };
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        self.plaque = shown;
        let item = &self.items[index];
        self.panel.caption(TITLE, item.name.clone());
        self.panel.caption(DESCRIPTION, item.description.clone());
        let catalogue = Catalogue { ui: &boot.content.ui, chat: &boot.content.chat, gamedata: &boot.gamedata };
        if let Some(widget) = self.panel.window.node_mut(ICON) {
            self.icons.show(widget, ICON_SLOT, &Product::FloorItem(item.furni_id), &catalogue);
        }
    }

    fn turn(&mut self) {
        let window = &mut self.panel.window;
        if let Some(ring) = window.node_mut(ITEMS) {
            for (index, node) in ring.children.iter_mut().enumerate() {
                let place = self.carousel.place(index);
                node.rect.x = (place.x * ORBIT.0 + ORBIT_ORIGIN.0) as i32;
                node.rect.y = (place.y * ORBIT.1 + ORBIT_ORIGIN.1) as i32;
                node.blend = self.carousel.blend(index) as f32;
            }
        }
        for name in SPOTLIGHTS {
            if let Some(light) = window.node_mut(name) {
                light.blend = self.carousel.spotlight() as f32;
            }
        }
        let focus = self.carousel.focus() as f32;
        for name in FADED {
            if let Some(node) = window.node_mut(name) {
                fade(node, focus);
            }
        }
    }

    fn paint(&mut self, ctx: &mut Ctx, furni: &mut FurniImages) {
        let assets = &ctx.state.assets;
        let missing = self.images.iter().any(|(_, quads)| quads.is_empty());
        let seen = (assets.epoch(), if missing { assets.arrivals() } else { 0 });
        if self.painted.replace(seen) == Some(seen) {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let stand =
            self.panel.window.root.find(ITEMS).and_then(|ring| ring.children.first()).map_or((0, 0), |node| (node.rect.w, node.rect.h));
        for (item, (_, quads)) in self.items.iter().zip(&mut self.images) {
            quads.clear();
            let look = FurniLook { class: &item.class, state: INITIAL_STATE, color: color_index(&item.class) };
            furni.oriented(&mut ctx.state.assets, &boot.gamedata, look, DIRECTION, [0.0, 0.0], quads);
            if let Some([left, _, right, bottom]) = extent(quads) {
                let (x, y) = (((stand.0 as f32 - (right - left)) / 2.0).floor() - left, stand.1 as f32 - bottom);
                quads.iter_mut().for_each(|quad| *quad = quad.translated(x, y));
            }
        }
    }
}

fn fade(node: &mut Node, blend: f32) {
    node.blend = blend;
    node.children.iter_mut().for_each(|child| fade(child, blend));
}

impl Module<Client> for SpecialItems {
    fn update(&mut self, _ctx: &mut Ctx, dt: f32) {
        if let Some(showcase) = self.open.as_mut().filter(|showcase| showcase.carousel.moving()) {
            showcase.carousel.advance(f64::from(dt) * 1000.0);
        }
    }

    fn packet(&mut self, ctx: &mut Ctx, _name: &str, r: &mut Reader) {
        let (Ok(answer), Some(showcase)) = (ProductClaimState::parse(r), self.open.as_mut()) else { return };
        if answer.claim == showcase.free_claim && showcase.claim == Claim::Fetching {
            showcase.claim = if answer.claimed { Claim::Claimed } else { Claim::Browsing };
            showcase.settle_claim(ctx);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::ClientLink(link) = event {
            if let Some(key) = link.strip_prefix(LINK) {
                self.open = Showcase::open(ctx, key.split('/').next().unwrap_or_default());
            }
            return;
        }
        let Some(showcase) = self.open.as_mut() else { return };
        let Some(path) = showcase.panel.clicked(&ctx.state.ui, event) else { return };
        if is_close(&path) {
            self.open = None;
            return;
        }
        let page = path.iter().find_map(|name| name.strip_prefix(PAGE_PREFIX)?.parse().ok());
        if has(&path, "next_button") {
            showcase.carousel.next();
        } else if has(&path, "previous_button") {
            showcase.carousel.previous();
        } else if let Some(page) = page {
            showcase.carousel.go_to(page);
        } else {
            if has(&path, CLAIM) && showcase.claim == Claim::Claimable {
                ctx.post(&ClaimProduct(showcase.free_claim.clone()));
                showcase.claim = Claim::Claimed;
                showcase.show_claim(ctx);
            }
            return;
        }
        showcase.visit();
        showcase.settle_claim(ctx);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(showcase) = self.open.as_mut() else { return };
        showcase.show_plaque(ctx);
        showcase.panel.settle(ctx.state);
        showcase.turn();
        showcase.paint(ctx, &mut self.furni);
        showcase.icons.draw(ctx.state);
        let images = showcase.images.iter().map(|(name, quads)| (name.as_str(), quads.as_slice()));
        let slots: Vec<(&str, &[Quad])> = images.chain(showcase.icons.bitmaps()).collect();
        showcase.panel.draw(ctx, frame, &slots);
    }
}

#[cfg(test)]
mod tests {
    use assets::gamedata::Furnidata;

    use super::*;

    #[test]
    fn a_set_lists_the_furni_that_exist() {
        let furnidata = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":7,"classname":"lamp","name":"Demo lamp"}]},"wallitemtypes":{"furnitype":[]}}"#,
        );
        let mut gamedata = Gamedata {
            variables: Default::default(),
            texts: Default::default(),
            furnidata: furnidata.unwrap(),
            resources: Default::default(),
            pets: Default::default(),
        };
        gamedata.variables.set("special_items.demo.items", "one,furni,lamp;two,furni,missing;three,badge,lamp;bad");
        gamedata.texts.extend("special_items.demo.body.one.desc=Shines");
        let found = items(&gamedata, "demo");
        assert_eq!(found, [Item { furni_id: 7, class: "lamp".into(), name: "Demo lamp".into(), description: "Shines".into() }]);
        assert!(items(&gamedata, "other").is_empty());
    }
}
