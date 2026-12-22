use assets::gamedata::{Furnidata, color_index};
use proto::messages::WornCollectibles;
use render::Quad;
use ui::layout::Node;
use ui::window::{Frame as Desktop, Window};

use crate::host::{Ctx, Event, Frame, State};
use crate::imaging::furni_image::FurniImages;
use crate::imaging::image_box;
use crate::windows::{WindowPainter, text_height};

const VIEW: &str = "worn_collectible_cards";
const PURCHASABLE_CLOTHING: i32 = 23;
const FOOTER: &str = "collectible_footer";
const PORTRAIT_BACKGROUND: &str = "portrait_background";
const PORTRAIT_LINK: &str = "avatar_image_profile_link";
const TOKEN_ICON: &str = "icon_nft";
const ICON: &str = "icon";
const CLOSE_DELAY: f64 = 0.18;
const ESCAPE: i32 = 27;
const TEXT_PADDING: i32 = 4;
const CARD_PADDING: i32 = 10;
const SIDE_GAP: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trigger {
    Token,
    Limited,
}

impl Trigger {
    const ALL: [Self; 2] = [Self::Token, Self::Limited];

    fn node(self) -> &'static str {
        match self {
            Self::Token => "nft_trigger",
            Self::Limited => "ltd_trigger",
        }
    }

    fn icon(self) -> (&'static str, &'static str) {
        match self {
            Self::Token => ("nft_icon", "icon_nft_small"),
            Self::Limited => ("ltd_icon", "icon_ltd"),
        }
    }

    fn at(path: &[String]) -> Option<Self> {
        Self::ALL.into_iter().find(|trigger| path.iter().any(|name| name == trigger.node()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Limited {
    class: String,
    name: String,
    serial: i32,
    size: i32,
}

impl Limited {
    fn number(&self) -> String {
        if self.size > 0 { format!("{} / {}", self.serial, self.size) } else { self.serial.to_string() }
    }
}

struct Cards {
    trigger: Trigger,
    window: Window,
    pinned: bool,
    closes_at: Option<f64>,
    icons: Vec<(String, String, Vec<Quad>)>,
    placed: bool,
}

#[derive(Default)]
pub struct WornCards {
    token: String,
    limited: Vec<Limited>,
    open: Option<Cards>,
    tall: Option<(i32, i32)>,
    furni: FurniImages,
}

fn limited_items(worn: &WornCollectibles, furnidata: &Furnidata) -> Vec<Limited> {
    let mut found: Vec<Limited> = Vec::new();
    for item in worn.items.iter().filter(|item| item.serial_number > 0) {
        let set = item.set_id.to_string();
        let furni = furnidata
            .types()
            .filter_map(|(furni, wall)| (!wall).then_some(furni))
            .find(|furni| furni.special_type == PURCHASABLE_CLOTHING && furni.custom_params.split(',').any(|id| id.trim() == set));
        let Some(furni) = furni else { continue };
        let limited = Limited {
            class: furni.classname.to_string(),
            name: furni.name.to_string(),
            serial: item.serial_number,
            size: item.series_size,
        };
        if !found.iter().any(|known| known.name == limited.name && known.serial == limited.serial) {
            found.push(limited);
        }
    }
    found
}

fn set_image(node: &mut Node, asset: &str) {
    node.kind = "static_bitmap".into();
    node.vars.insert("asset_uri".into(), asset.into());
    for axis in ["stretched_x", "stretched_y"] {
        node.vars.insert(axis.into(), "false".into());
    }
}

fn show_triggers(window: &mut Window, shown: [bool; 2], tall: (i32, i32)) {
    let any = shown.contains(&true);
    window.show(FOOTER, any);
    for (trigger, visible) in Trigger::ALL.into_iter().zip(shown) {
        window.show(trigger.node(), visible);
        let (icon, asset) = trigger.icon();
        if let Some(node) = window.node_mut(icon) {
            set_image(node, asset);
        }
    }
    let Some(footer) = window.root.find(FOOTER).map(|node| node.rect) else { return };
    for (part, whole) in [(PORTRAIT_BACKGROUND, tall.0), (PORTRAIT_LINK, tall.1)] {
        if let Some(rect) = window.root.find(part).map(|node| node.rect) {
            window.root.resize_child(part, rect.w, if any { footer.y - rect.y } else { whole });
        }
    }
    if let [true, false] | [false, true] = shown
        && let Some(node) = window.node_mut(if shown[0] { Trigger::Token.node() } else { Trigger::Limited.node() })
    {
        node.rect.x = (footer.w - node.rect.w) / 2;
        node.rect.y = (footer.h - node.rect.h) / 2;
    }
}

impl WornCards {
    pub fn update(&mut self, window: &mut Window, worn: &WornCollectibles, furnidata: &Furnidata) {
        self.open = None;
        self.token.clone_from(&worn.figure);
        self.limited = limited_items(worn, furnidata);
        let height = |part: &str| window.root.find(part).map_or(0, |node| node.rect.h);
        let tall = *self.tall.get_or_insert((height(PORTRAIT_BACKGROUND), height(PORTRAIT_LINK)));
        show_triggers(window, [!self.token.is_empty(), !self.limited.is_empty()], tall);
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn hover(&mut self, ctx: &mut Ctx, path: &[String], x: i32, y: i32) {
        let trigger = Trigger::at(path);
        if let Some(trigger) = trigger {
            self.show(ctx.state, trigger);
        }
        let now = ctx.time();
        let Some(cards) = self.open.as_mut() else { return };
        if trigger.is_some() || cards.window.contains(x, y) {
            cards.closes_at = None;
        } else if !cards.pinned && cards.closes_at.is_none() {
            cards.closes_at = Some(now + CLOSE_DELAY);
        }
    }

    pub fn event(&mut self, ui: &Desktop, path: &[String], event: &Event) {
        let Some(cards) = self.open.as_ref() else { return };
        let outside = |x: f32, y: f32| !cards.window.accepts(ui, x as i32, y as i32) && Trigger::at(path) != Some(cards.trigger);
        let closes = match *event {
            Event::KeyDown { code } => code == ESCAPE,
            Event::Press { x, y } => outside(x, y),
            _ => false,
        };
        if closes {
            self.open = None;
        }
    }

    pub fn click(&mut self, state: &mut State, path: &[String]) -> bool {
        let Some(trigger) = Trigger::at(path) else { return false };
        if self.open.as_ref().is_some_and(|cards| cards.trigger == trigger && cards.pinned) {
            self.open = None;
            return true;
        }
        self.show(state, trigger);
        if let Some(cards) = self.open.as_mut() {
            cards.pinned = true;
        }
        true
    }

    fn show(&mut self, state: &mut State, trigger: Trigger) {
        if self.open.as_ref().is_some_and(|cards| cards.trigger == trigger) {
            return;
        }
        self.open = None;
        let Some(mut root) = state.instantiate(VIEW) else { return };
        let (Some(boot), false) = (state.boot.clone(), root.children.is_empty()) else { return };
        let template = root.children.remove(0);
        let mut icons = Vec::new();
        let mut add = |name: String, number: String, class: Option<&str>| {
            let mut card = template.clone();
            let mut height = 0;
            for (part, caption) in [("item_name", name), ("serial", number)] {
                if let Some(label) = card.find_mut(part) {
                    label.caption = caption;
                    label.rect.h = text_height(&boot.content.ui, &mut state.text, label) + TEXT_PADDING;
                    height += label.rect.h;
                }
            }
            card.rect.h = card.rect.h.max(height + CARD_PADDING);
            let mut top = (card.rect.h - height) / 2;
            for part in ["item_name", "serial"] {
                if let Some(label) = card.find_mut(part) {
                    label.rect.y = top;
                    top += label.rect.h;
                }
            }
            let card_height = card.rect.h;
            if let Some(icon) = card.find_mut(ICON) {
                icon.rect.y = (card_height - icon.rect.h) / 2;
                match class {
                    None => set_image(icon, TOKEN_ICON),
                    Some(class) => {
                        let slot = format!("{VIEW}:{}", icons.len());
                        icon.kind = "bitmap".into();
                        icon.name = slot.as_str().into();
                        icons.push((slot, class.to_owned(), Vec::new()));
                    }
                }
            }
            root.children.push(card);
        };
        match trigger {
            Trigger::Token => {
                let name = boot.gamedata.texts.get("infostand.text.nft_avatar").unwrap_or_else(|| "NFT Avatar".into());
                add(name, format!("#{}", self.token), None);
            }
            Trigger::Limited => {
                for item in &self.limited {
                    add(item.name.clone(), item.number(), Some(&item.class));
                }
            }
        }
        let mut window = Window::new(root);
        window.arrange();
        window.root.rect.h = window.root.extent.min(state.screen.size().1);
        self.open = Some(Cards { trigger, window, pinned: false, closes_at: None, icons, placed: false });
    }

    pub fn draw(&mut self, state: &mut State, owner: &Window, frame: &mut Frame, now: f64) {
        if self.open.as_ref().and_then(|cards| cards.closes_at).is_some_and(|at| now >= at) {
            self.open = None;
        }
        let (Some(cards), Some(boot)) = (self.open.as_mut(), state.boot.clone()) else { return };
        if !std::mem::replace(&mut cards.placed, true) {
            let (border, Some(trigger)) = (owner.bounds(), owner.rect_of(cards.trigger.node())) else { return };
            let (size, screen) = (cards.window.root.rect, state.screen.size());
            let left = border.x - size.w - SIDE_GAP;
            let x = if left >= 0 { left } else { border.x + border.w + SIDE_GAP };
            let y = trigger.y + (trigger.h - size.h) / 2;
            cards.window.origin = (x.min(screen.0 - size.w).max(0), y.min(screen.1 - size.h).max(0));
        }
        for (slot, class, quads) in &mut cards.icons {
            quads.clear();
            let Some(area) = cards.window.rect_of(slot) else { continue };
            self.furni.icon(&mut state.assets, &boot.gamedata, class, color_index(class), [0.0, 0.0], quads);
            image_box::centre(quads, (area.w, area.h));
        }
        let slots: Vec<(&str, &[Quad])> = cards.icons.iter().map(|(slot, _, quads)| (slot.as_str(), quads.as_slice())).collect();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&mut cards.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::WornCollectible;

    use super::*;

    #[test]
    fn worn_sets_are_named_by_the_clothing_furni_that_gives_them() {
        let furnidata = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[
                {"id":1,"classname":"chair","name":"Chair","specialtype":1,"customparams":"30"},
                {"id":2,"classname":"clothing_cap","name":"Cap","specialtype":23,"customparams":"29, 30"}]},
                "wallitemtypes":{"furnitype":[]}}"#,
        )
        .unwrap();
        let item = |set_id, serial_number, series_size| WornCollectible { set_id, serial_number, series_size };
        let worn =
            WornCollectibles { items: vec![item(30, 5, 100), item(29, 5, 100), item(30, 0, 0), item(77, 1, 1)], ..Default::default() };
        let found = limited_items(&worn, &furnidata);
        assert_eq!(found.iter().map(|item| (item.name.as_str(), item.number())).collect::<Vec<_>>(), [("Cap", "5 / 100".to_string())]);
        assert_eq!(Limited { size: 0, ..found[0].clone() }.number(), "5");
    }
}
