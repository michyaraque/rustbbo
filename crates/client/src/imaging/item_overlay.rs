use std::sync::Arc;

use proto::messages::StuffData;
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;
use ui::window::Tree;

use crate::host::State;

const GLYPH_WIDTHS: [i32; 10] = [5, 3, 5, 5, 5, 5, 5, 5, 5, 5];
const GLYPH_HEIGHT: i32 = 5;
const MAX_NUMBER: i32 = 999_999;
const CONTAINER: &str = "container";
const IMAGE: &str = "static_bitmap";
const IMAGE_ASSET: &str = "asset_uri";
const WIDGET_TYPE: &str = "widget_type";
const CHEST_NUMBER: &str = "chest_plaque_number_bitmap";
const CHEST_PLAQUE: &str = "chest_plaque_bitmap";
const LIMITED_NUMBER: &str = "unique_item_overlay_plaque_number_bitmap";
const LIMITED_PLAQUE: &str = "unique_item_overlay_plaque_background_bitmap";
const LIMITED_METAL: &str = "unique_item_label_plaque_metal";
const METAL_SIZE: i32 = 36;
const SERIAL_NUMBER: &str = "unique_item_serial_number_bitmap";
const SERIES_SIZE: &str = "unique_item_edition_size_bitmap";
const RARITY_NUMBER: &str = "rarity_item_overlay_plaque_number_bitmap";
const RARITY_LEVEL: &str = "level";
const SUPPLY_LEFT: &str = "items_left_count";
const SUPPLY_TOTAL: &str = "items_total_count";
const SHINE_INTERVAL_MS: f64 = 10_000.0;
const SHINE_LENGTH_MS: f64 = 250.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Limited { serial: i32, series: i32 },
    Supply { left: i32, series: i32 },
    Rarity(i32),
}

impl Mark {
    pub fn limited(data: &StuffData) -> Option<Self> {
        let (serial, series) = data.unique_serial.filter(|(serial, _)| *serial > 0)?;
        Some(Self::Limited { serial, series })
    }

    pub fn rarity(data: &StuffData) -> Option<Self> {
        data.rarity_level().map(Self::Rarity)
    }
}

#[derive(Debug)]
pub struct Overlays {
    limited_grid: Node,
    limited_preview: Node,
    supply: Node,
    rarity_grid: Node,
    rarity_preview: Node,
}

fn text(node: &mut Node, name: &str, number: i32) {
    if let Some(label) = node.find_mut(name) {
        label.caption = number.to_string();
    }
}

impl Overlays {
    fn load(state: &mut State) -> Option<Self> {
        Some(Self {
            limited_grid: state.instantiate("unique_item_overlay_griditem")?,
            limited_preview: state.instantiate("unique_item_overlay_preview")?,
            supply: state.instantiate("unique_item_overlay_supply")?,
            rarity_grid: state.instantiate("rarity_item_overlay_griditem")?,
            rarity_preview: state.instantiate("rarity_item_overlay_preview")?,
        })
    }

    pub fn mark(&self, widget: &mut Node, mark: Option<Mark>) {
        widget.visible = mark.is_some();
        let Some(mark) = mark else { return };
        let root = match (widget.var(WIDGET_TYPE), mark) {
            (Some("limited_item_overlay_grid"), Mark::Limited { serial, .. }) => {
                let mut root = self.limited_grid.clone();
                plaque(&mut root, serial);
                root
            }
            (Some("limited_item_overlay_preview"), Mark::Limited { serial, series }) => {
                let mut root = self.limited_preview.clone();
                number(&mut root, SERIAL_NUMBER, serial);
                number(&mut root, SERIES_SIZE, series);
                root
            }
            (Some("limited_item_overlay_supply"), Mark::Supply { left, series }) => {
                let mut root = self.supply.clone();
                text(&mut root, SUPPLY_LEFT, left);
                text(&mut root, SUPPLY_TOTAL, series);
                root
            }
            (Some("rarity_item_overlay_grid"), Mark::Rarity(level)) => {
                let mut root = self.rarity_grid.clone();
                number(&mut root, RARITY_NUMBER, level);
                root
            }
            (Some("rarity_item_overlay_preview"), Mark::Rarity(level)) => {
                let mut root = self.rarity_preview.clone();
                text(&mut root, RARITY_LEVEL, level);
                root
            }
            _ => return,
        };
        widget.kind = CONTAINER.into();
        widget.children = vec![root];
    }

    pub fn mark_named(&self, root: &mut Node, name: &str, mark: Option<Mark>) {
        if let Some(widget) = root.find_mut(name) {
            self.mark(widget, mark);
        }
    }
}

impl State {
    pub fn overlays(&mut self) -> Option<Arc<Overlays>> {
        if self.item_overlays.is_none() {
            self.item_overlays = Overlays::load(self).map(Arc::new);
        }
        self.item_overlays.clone()
    }
}

fn digits(number: i32) -> impl Iterator<Item = usize> {
    let shown = if (0..=MAX_NUMBER).contains(&number) { number.to_string() } else { String::new() };
    shown.into_bytes().into_iter().map(|digit| usize::from(digit - b'0'))
}

fn start(number: i32, width: i32) -> i32 {
    let total: i32 = digits(number).map(|digit| GLYPH_WIDTHS[digit]).sum();
    (width - (total - 1)) / 2
}

fn image(asset: String, rect: Rect) -> Node {
    let mut node = Node { kind: IMAGE.into(), rect, params: PARENT_CONTEXT, ..Node::default() };
    node.vars.insert(IMAGE_ASSET.into(), asset.into());
    node
}

fn number(root: &mut Node, name: &str, number: i32) {
    let Some(label) = root.find_mut(name) else { return };
    label.kind = CONTAINER.into();
    let mut x = start(number, label.rect.w);
    label.children = digits(number)
        .map(|digit| {
            let rect = Rect::new(x, 0, GLYPH_WIDTHS[digit], GLYPH_HEIGHT);
            x += rect.w;
            image(format!("unique_item_number_glyph_{digit}"), rect)
        })
        .collect();
}

fn plaque(root: &mut Node, serial: i32) {
    number(root, LIMITED_NUMBER, serial);
    if let Some(background) = root.find_mut(LIMITED_PLAQUE) {
        background.kind = CONTAINER.into();
        background.children = vec![image(LIMITED_METAL.into(), Rect::new(0, 0, METAL_SIZE, METAL_SIZE))];
    }
}

fn overlay(widget: &mut Node, root: Node) {
    widget.kind = CONTAINER.into();
    widget.children = vec![root];
    widget.visible = true;
}

pub fn chest(widget: &mut Node, layout: &Node, color: &str, contents: i32) {
    let mut root = layout.clone();
    number(&mut root, CHEST_NUMBER, contents);
    if let Some(plaque) = root.find_mut(CHEST_PLAQUE) {
        plaque.vars.insert(IMAGE_ASSET.into(), format!("chest_overlay_{color}_plaque").into());
    }
    overlay(widget, root);
}

pub fn limited(widget: &mut Node, layout: &Node, serial: i32) {
    let mut root = layout.clone();
    plaque(&mut root, serial);
    overlay(widget, root);
}

#[derive(Debug, Default)]
pub struct Shine {
    last_ms: Option<f64>,
    shown: i32,
}

impl Shine {
    fn row(&mut self, now_ms: f64) -> f64 {
        let last = *self.last_ms.get_or_insert(now_ms);
        let progress = (now_ms - last - SHINE_INTERVAL_MS) / SHINE_LENGTH_MS;
        if progress >= 1.0 {
            self.last_ms = Some(now_ms);
        }
        if (0.0..1.0).contains(&progress) { progress } else { 0.0 }
    }

    pub fn animate(&mut self, now_ms: f64, root: Option<&mut Tree>) {
        let progress = self.row(now_ms);
        let shown = |height: i32| (f64::from(METAL_SIZE - height) * progress) as i32;
        let step = shown(0);
        if step != self.shown {
            self.shown = step;
            if let Some(root) = root.filter(|root| root.find(LIMITED_PLAQUE).is_some()) {
                slide(root, &shown);
            }
        }
    }
}

fn slide(node: &mut Node, row: &impl Fn(i32) -> i32) {
    if &*node.name == LIMITED_PLAQUE {
        let height = node.rect.h;
        if let Some(metal) = node.children.first_mut() {
            metal.rect.y = -row(height);
        }
        return;
    }
    node.children.iter_mut().for_each(|child| slide(child, row));
}

#[cfg(test)]
mod tests {
    use proto::messages::StuffValues;

    use super::*;

    fn named(name: &str, children: Vec<Node>) -> Node {
        Node { name: name.into(), rect: Rect::new(0, 0, 24, 7), children, ..Node::default() }
    }

    fn widget(kind: &str) -> Node {
        let mut node = Node::default();
        node.vars.insert(WIDGET_TYPE.into(), kind.into());
        node
    }

    fn overlays() -> Overlays {
        Overlays {
            limited_grid: named("", vec![named(LIMITED_PLAQUE, Vec::new()), named(LIMITED_NUMBER, Vec::new())]),
            limited_preview: named("", vec![named(SERIAL_NUMBER, Vec::new()), named(SERIES_SIZE, Vec::new())]),
            supply: named("", vec![named(SUPPLY_LEFT, Vec::new()), named(SUPPLY_TOTAL, Vec::new())]),
            rarity_grid: named("", vec![named(RARITY_NUMBER, Vec::new())]),
            rarity_preview: named("", vec![named(RARITY_LEVEL, Vec::new())]),
        }
    }

    #[test]
    fn numbers_are_centred_without_leading_zeros() {
        assert_eq!(digits(105).collect::<Vec<_>>(), [1, 0, 5]);
        assert_eq!(digits(0).collect::<Vec<_>>(), [0]);
        assert_eq!(digits(1_000_000).count(), 0);
        assert_eq!(start(105, 24), 6);
    }

    #[test]
    fn each_widget_shows_its_own_overlay() {
        let overlays = overlays();
        let mut grid = widget("limited_item_overlay_grid");
        overlays.mark(&mut grid, Some(Mark::Limited { serial: 12, series: 90 }));
        assert_eq!(grid.find(LIMITED_NUMBER).map(|node| node.children.len()), Some(2));
        overlays.mark(&mut grid, None);
        assert!(!grid.visible);
        let mut preview = widget("rarity_item_overlay_preview");
        overlays.mark(&mut preview, Some(Mark::Rarity(4)));
        assert_eq!(preview.find(RARITY_LEVEL).map(|node| node.caption.as_str()), Some("4"));
        let mut supply = widget("limited_item_overlay_supply");
        overlays.mark(&mut supply, Some(Mark::Supply { left: 3, series: 50 }));
        assert_eq!(supply.find(SUPPLY_TOTAL).map(|node| node.caption.as_str()), Some("50"));
    }

    #[test]
    fn marks_come_from_the_stuff_data() {
        let limited = StuffData { unique_serial: Some((7, 100)), ..StuffData::default() };
        assert_eq!(Mark::limited(&limited), Some(Mark::Limited { serial: 7, series: 100 }));
        assert_eq!(Mark::rarity(&limited), None);
        let rare = StuffData { values: StuffValues::Map(vec![("rarity".into(), "0".into())]), ..StuffData::default() };
        assert_eq!((Mark::limited(&rare), Mark::rarity(&rare)), (None, Some(Mark::Rarity(0))));
    }

    #[test]
    fn the_metal_slides_for_a_moment_every_ten_seconds() {
        let mut root = Tree::new(named("", Vec::new()));
        limited(&mut root, &named("", vec![named(LIMITED_PLAQUE, Vec::new())]), 5);
        let mut shine = Shine::default();
        let mut at = |now: f64, root: &mut Tree| {
            shine.animate(now, Some(root));
            root.find(LIMITED_PLAQUE).map(|node| node.children[0].rect.y)
        };
        assert_eq!(at(0.0, &mut root), Some(0));
        assert_eq!(at(10_125.0, &mut root), Some(-14));
        assert_eq!(at(10_300.0, &mut root), Some(0));
        assert_eq!(at(20_000.0, &mut root), Some(0));
    }
}
