use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use proto::messages::{CollectibleItem, PetFigure};
use render::{Clip, DrawList, Quad};
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;

use super::names::{AVATAR_EFFECT, BADGE, CHAT_STYLE, CLOTHING, FLOOR_ITEM, PET, UNKNOWN, WALL_ITEM};
use crate::host::{Boot, State};
use crate::imaging::avatar_effect::{Canvas, EffectPreview};
use crate::imaging::figure_container::dressed;
use crate::imaging::furni_image::{FurniImages, FurniLook, item_class};
use crate::imaging::image_box;
use crate::imaging::likeness::{Cut, Likeness};
use crate::imaging::pet_image::{PetImages, pet_figure};
use crate::imaging::product_icon::{PetCanvas, Product, draw_pet};
use crate::modules::game_chat::bubble::{self, Bubble, BubblePainter, ChatKind, Images};
use crate::modules::game_inventory::badges_view::badge_url;

const VIEW: &str = "product_image";
const EFFECT_DROP: i32 = 50;
const BITMAP: &str = "bitmap";
const CONTAINER: &str = "container";
const PLACEHOLDER: &str = "placeholder_image";
const UNKNOWN_IMAGE: &str = "unknown_image";
const PRODUCT_IMAGE: &str = "product_preview";
const AVATAR_IMAGE: &str = "avatar_image_widget";
const BADGE_IMAGE: &str = "badge_image_widget";
const PET_IMAGE: &str = "pet_image_widget";
const EFFECT_IMAGE: &str = "effect_image_widget";
const PARTS: [&str; 7] = [PLACEHOLDER, UNKNOWN_IMAGE, PRODUCT_IMAGE, AVATAR_IMAGE, BADGE_IMAGE, PET_IMAGE, EFFECT_IMAGE];
const DRAWN: [&str; 5] = [PRODUCT_IMAGE, AVATAR_IMAGE, BADGE_IMAGE, PET_IMAGE, EFFECT_IMAGE];
const DECORATIONS: [i32; 3] = [3001, 3002, 4057];
const DIRECTION: i32 = 90;
const INITIAL_STATE: i32 = -1;
const SOUTH_EAST: u8 = 2;
const ALIASES: [(u32, &str); 7] = [
    (7, "Evil Frank"),
    (10, "Bonne Blonde"),
    (15, "Furni fairy"),
    (22, "Wacky Wired"),
    (35, "Quacky duck"),
    (70, "Pixel poo"),
    (100, "Bobba filtered"),
];
const TREASURE_STYLE: &str = "1020";
const TREASURE_TAPS: u32 = 22;
const TREASURE_CLUE: &str = "wf15";
const TREASURE_ANSWER: &str = "WacWacWacWacWac";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Subject {
    Placeholder,
    Unknown,
    Nothing,
    Furni(String),
    Avatar(String),
    Badge(String),
    Pet(PetFigure),
    ChatStyle { style: i32, name: String },
    Effect { figure: String, effect: u32 },
}

impl Subject {
    fn part(&self) -> Option<&'static str> {
        Some(match self {
            Self::Placeholder => PLACEHOLDER,
            Self::Unknown => UNKNOWN_IMAGE,
            Self::Nothing => return None,
            Self::Furni(_) | Self::ChatStyle { .. } => PRODUCT_IMAGE,
            Self::Avatar(_) => AVATAR_IMAGE,
            Self::Badge(_) => BADGE_IMAGE,
            Self::Pet(_) => PET_IMAGE,
            Self::Effect { .. } => EFFECT_IMAGE,
        })
    }
}

pub fn icon(item: &CollectibleItem) -> Product {
    match item.product_type {
        UNKNOWN | WALL_ITEM | FLOOR_ITEM | AVATAR_EFFECT | BADGE | CHAT_STYLE | PET | CLOTHING => {
            Product::reward(item.product_type, &item.item_type_id, &item.pet_figure)
        }
        _ => Product::Nothing,
    }
}

#[derive(Default)]
struct Taps {
    product: (i16, String),
    count: u32,
}

impl Taps {
    fn tap(&mut self, item: &CollectibleItem) -> Option<&'static str> {
        if self.count > 0 && self.product.0 == item.product_type && self.product.1 == item.item_type_id {
            self.count += 1;
        } else {
            self.product = (item.product_type, item.item_type_id.clone());
            self.count = 1;
        }
        if item.product_type != CHAT_STYLE {
            return None;
        }
        ALIASES.iter().find(|(taps, _)| *taps == self.count).map(|(_, name)| *name)
    }

    fn finds_treasure(&self) -> bool {
        self.count == TREASURE_TAPS && self.product.0 == CHAT_STYLE && self.product.1 == TREASURE_STYLE
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Treasure {
    pub clue: &'static str,
    pub answer: &'static str,
}

pub struct ProductPreview {
    slot: &'static str,
    subject: Subject,
    canvas: PetCanvas,
    offset: (i32, i32),
    taps: Taps,
    painted: Option<u64>,
    furni: FurniImages,
    pets: PetImages,
    likeness: Likeness,
    composer: Composer,
    effect: EffectPreview,
    list: DrawList,
    quads: Vec<Quad>,
}

fn subject(boot: &Boot, state: &State, item: &CollectibleItem, alias: Option<&str>) -> Subject {
    let id = item.item_type_id.trim().parse::<i32>().ok();
    let me = state.me.as_ref();
    let furni = |wall: bool, id: i32| item_class(&boot.gamedata.furnidata, wall, id, "").map_or(Subject::Nothing, Subject::Furni);
    match (item.product_type, id) {
        (UNKNOWN, _) => Subject::Unknown,
        (CLOTHING, _) => {
            let figures = &boot.content.avatar.figure;
            let sets: Vec<_> = item
                .figure_set_ids
                .iter()
                .filter_map(|id| u32::try_from(*id).ok())
                .filter_map(|id| figures.find_set(id).map(|(kind, _)| (kind, id)))
                .collect();
            Subject::Avatar(me.map_or_else(String::new, |me| dressed(&me.figure, &me.gender, &sets)))
        }
        (FLOOR_ITEM, Some(id)) => furni(false, id),
        (WALL_ITEM, Some(id)) if !DECORATIONS.contains(&id) => furni(true, id),
        (BADGE, _) => Subject::Badge(item.item_type_id.clone()),
        (PET, _) => Subject::Pet(pet_figure(&item.pet_figure)),
        (CHAT_STYLE, Some(style)) => {
            let name = alias.map_or_else(|| me.map_or_else(String::new, |me| me.name.clone()), str::to_owned);
            Subject::ChatStyle { style, name }
        }
        (AVATAR_EFFECT, Some(effect)) => {
            let figure = me.map_or_else(String::new, |me| me.figure.clone());
            u32::try_from(effect).map_or(Subject::Nothing, |effect| Subject::Effect { figure, effect })
        }
        _ => Subject::Nothing,
    }
}

impl ProductPreview {
    pub fn new(slot: &'static str) -> Self {
        Self {
            slot,
            subject: Subject::Nothing,
            canvas: PetCanvas { area: (0, 0), direction: DIRECTION, zoom: 1 },
            offset: (0, 0),
            taps: Taps::default(),
            painted: None,
            furni: FurniImages::default(),
            pets: PetImages::default(),
            likeness: Likeness::new(Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: false }, Cut::Whole),
            composer: Composer::default(),
            effect: EffectPreview::default(),
            list: DrawList::default(),
            quads: Vec::new(),
        }
    }

    pub fn slot(&self) -> &'static str {
        self.slot
    }

    pub fn quads(&self) -> &[Quad] {
        if matches!(self.subject, Subject::Avatar(_)) { self.likeness.quads() } else { &self.quads }
    }

    pub fn prepare(root: &mut Node, slot: &str) {
        for part in DRAWN {
            if let Some(node) = root.find_mut(part) {
                let rect = Rect::new(0, 0, node.rect.w, node.rect.h);
                node.kind = CONTAINER.into();
                node.children = vec![Node { kind: BITMAP.into(), name: slot.into(), rect, params: PARENT_CONTEXT, ..Node::default() }];
            }
        }
    }

    pub fn build(state: &mut State, widget: &mut Node, slot: &str) {
        let Some(mut root) = state.instantiate(VIEW) else { return };
        root.resize(widget.rect.w, widget.rect.h);
        (root.rect.x, root.rect.y) = (0, 0);
        for (part, drop) in [(AVATAR_IMAGE, 0), (EFFECT_IMAGE, EFFECT_DROP)] {
            if let Some(node) = root.find_mut(part) {
                node.rect.x = (widget.rect.w - node.rect.w) / 2;
                node.rect.y = (widget.rect.h - node.rect.h) / 2 + drop;
            }
        }
        Self::prepare(&mut root, slot);
        widget.kind = CONTAINER.into();
        widget.children = vec![root];
    }

    pub fn show_placeholder(&mut self, root: &mut Node) {
        self.display(root, Subject::Placeholder);
    }

    pub fn clear(&mut self, root: &mut Node) {
        self.display(root, Subject::Nothing);
    }

    pub fn show(&mut self, root: &mut Node, state: &State, item: &CollectibleItem) -> Option<Treasure> {
        let boot = state.boot.as_ref()?;
        let alias = self.taps.tap(item);
        self.display(root, subject(boot, state, item, alias));
        self.taps.finds_treasure().then_some(Treasure { clue: TREASURE_CLUE, answer: TREASURE_ANSWER })
    }

    fn display(&mut self, root: &mut Node, subject: Subject) {
        let shown = subject.part();
        for part in PARTS {
            let Some(node) = root.find_mut(part) else { continue };
            node.visible = shown == Some(part);
            if node.visible {
                self.canvas = PetCanvas::of(node);
                if part == BADGE_IMAGE {
                    self.canvas.zoom = number(node, "badge_image:zoom_x").unwrap_or(1);
                }
                let offset = |axis: &str| number(node, axis).unwrap_or(0);
                self.offset = (offset("room_previewer:offsetx"), offset("room_previewer:offsety"));
            }
        }
        self.subject = subject;
        self.painted = None;
        self.quads.clear();
    }

    pub fn draw(&mut self, state: &mut State, time_ms: f64) {
        let epoch = state.assets.epoch();
        let animated = matches!(self.subject, Subject::Effect { .. } | Subject::Avatar(_) | Subject::ChatStyle { .. });
        if self.painted == Some(epoch) && !animated {
            return;
        }
        let Some(boot) = state.boot.clone() else { return };
        let (gamedata, area) = (&boot.gamedata, self.canvas.area);
        self.quads.clear();
        match &self.subject {
            Subject::Placeholder | Subject::Unknown | Subject::Nothing => {
                self.painted = Some(epoch);
                return;
            }
            Subject::Furni(class) => {
                let look = FurniLook { class, state: INITIAL_STATE, color: assets::gamedata::color_index(class) };
                self.furni.oriented(&mut state.assets, gamedata, look, DIRECTION, [0.0, 0.0], &mut self.quads);
                image_box::centre(&mut self.quads, area);
            }
            Subject::Avatar(figure) => {
                self.likeness.show(&mut self.composer, state, figure);
                return;
            }
            Subject::Badge(code) => {
                let url = badge_url(code);
                if let Some(image) = state.assets.image(&url, || boot.content.ui.url(&url)) {
                    let zoom = self.canvas.zoom as f32;
                    self.quads.push(Quad::sprite(image, 0.0, 0.0, false).scaled(f32::from(image.w) * zoom, f32::from(image.h) * zoom));
                    image_box::centre(&mut self.quads, area);
                }
            }
            Subject::Pet(figure) => {
                let (assets, compositions) = (&mut state.assets, &mut state.compositions);
                draw_pet(&mut self.pets, figure, self.canvas, gamedata, assets, compositions, &mut self.quads);
            }
            Subject::ChatStyle { style, name } => {
                let font_scale = bubble::font_scale(state.chat_style.font_mode);
                let max_width = bubble::max_width(state.preferences.chat.bubble_width);
                self.list.clear();
                let mut painter = BubblePainter {
                    skins: &boot.content.chat,
                    avatar: &boot.content.avatar,
                    gamedata,
                    compositions: &mut state.compositions,
                    assets: &mut state.assets,
                    text: &mut state.text,
                    out: &mut self.list,
                    font_scale,
                };
                if painter.images(*style) == Images::Loading {
                    return;
                }
                let bubble = Bubble { name, text: "", style: *style, figure: None, color: None, text_color: None, user_x: 0.0, kind: ChatKind::Speak, hide_name: false };
                let Some(layout) = painter.layout(&bubble, max_width, None) else { return };
                painter.draw(&layout, 0.0, 0.0, 0, (None, &mut self.composer), None);
                let (width, height) = (layout.bounds[2], layout.bounds[3]);
                let (x, y) = (((area.0 as f32 - width) / 2.0).trunc(), ((area.1 as f32 - height) / 2.0).trunc());
                let clip = Clip::Rect { x, y, w: width, h: height };
                self.quads.extend(self.list.quads.drain(..).map(|quad| quad.translated(x, y).clip(clip)));
            }
            Subject::Effect { figure, effect } => {
                let canvas = Canvas { size: area, offset: self.offset };
                let content = &boot.content.avatar;
                let entries = parse_figure(figure);
                self.effect.paint(content, gamedata, &mut state.assets, &entries, *effect, time_ms, canvas, &mut self.quads);
            }
        }
        self.painted = (!self.quads.is_empty()).then_some(epoch);
    }
}

fn number(node: &Node, key: &str) -> Option<i32> {
    node.var(key)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(product_type: i16, id: &str) -> CollectibleItem {
        CollectibleItem { product_type, item_type_id: id.into(), ..CollectibleItem::default() }
    }

    #[test]
    fn a_bubble_seen_again_and_again_changes_its_name() {
        let mut taps = Taps::default();
        let bubble = item(CHAT_STYLE, TREASURE_STYLE);
        let names: Vec<_> = (1..=22).filter_map(|_| taps.tap(&bubble)).collect();
        assert_eq!(names, ["Evil Frank", "Bonne Blonde", "Furni fairy", "Wacky Wired"]);
        assert!(taps.finds_treasure());
        assert_eq!((taps.tap(&item(CHAT_STYLE, "5")), taps.count), (None, 1));
        assert_eq!((1..=7).filter_map(|_| taps.tap(&item(FLOOR_ITEM, "5"))).count(), 0);
    }

    #[test]
    fn only_the_part_of_the_product_is_shown() {
        let nodes = PARTS.map(|name| Node { name: name.into(), ..Node::default() });
        let mut root = Node { children: nodes.into(), ..Node::default() };
        let shown = |root: &Node| root.children.iter().filter(|node| node.visible).map(|node| node.name.to_string()).collect::<Vec<_>>();
        let mut preview = ProductPreview::new("slot");
        preview.show_placeholder(&mut root);
        assert_eq!(shown(&root), [PLACEHOLDER]);
        preview.display(&mut root, Subject::Badge("DEMO1".into()));
        assert_eq!(shown(&root), [BADGE_IMAGE]);
        preview.clear(&mut root);
        assert!(shown(&root).is_empty());
    }

    #[test]
    fn products_without_an_icon_stay_empty() {
        assert_eq!(icon(&item(CLOTHING, "12")), Product::FloorItem(12));
        assert_eq!((icon(&item(6, "1")), icon(&item(8, "1"))), (Product::Nothing, Product::Nothing));
        assert_eq!(icon(&item(UNKNOWN, "")), Product::Unknown);
    }
}
