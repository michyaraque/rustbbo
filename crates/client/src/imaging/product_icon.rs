use std::hash::{Hash, Hasher};

use ahash::AHasher;
use assets::gamedata::{Gamedata, color_index};
use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use proto::messages::PetFigure;
use render::{ComposeKind, Quad, TexRect};
use ui::layout::Node;
use ui::param::{ALIGN_CENTER, ALIGN_MIDDLE};

use crate::content::{ChatSkins, UiContent};
use crate::engine::compose::{Compositions, ImageKey};
use crate::habbicons::library::ImageKey as HabbiconKey;
use crate::host::State;
use crate::imaging::furni_image::{FurniImages, item_class};
use crate::imaging::pet_image::{PetImages, PetLook, pet_figure, place};
use crate::imaging::portrait::Faces;
use crate::modules::game_inventory::badges_view::badge_url;
use crate::session::activity_points::icon_style;

const CONTAINER: &str = "container";
const STATIC_BITMAP: &str = "static_bitmap";
const BITMAP: &str = "bitmap";
const BADGE: &str = "badge_image_widget";
const PET: &str = "pet_image_widget";
const UNKNOWN: &str = "unknown_image";
const ICON: &str = "icon";
const SOUTH: u8 = 3;
const PET_DIRECTION: &str = "pet_image:direction";
const PET_SOUTH: i32 = 135;
const PET_SOUTH_EAST: i32 = 90;
const PET_SCALE: i32 = 64;
const PET_POSTURE: &str = "std";
const HEAD: Portrait = Portrait { scale: Scale::Large, dir: SOUTH, head_only: true };
const WALL_DECORATIONS: [i32; 3] = [3001, 3002, 4057];
const HABBICON_SIZE: f32 = 40.0;
const HABBICON_PLACEHOLDER: u32 = 0x8F_8F_8F;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Product {
    Unknown,
    Nothing,
    FloorItem(i32),
    WallItem(i32),
    AvatarEffect(i32),
    Badge(String),
    Bot(String),
    Pet(String),
    Currency(i32),
    ChatStyle(i32),
    Habbicon(i32),
}

impl Product {
    pub fn reward(category: i16, item: &str, figure: &str) -> Self {
        let number = item.trim().parse().ok();
        let numbered = |product: fn(i32) -> Self| number.map_or(Self::Nothing, product);
        match category {
            -1 => Self::Unknown,
            0 => numbered(Self::WallItem),
            1 | 11 => numbered(Self::FloorItem),
            2 => numbered(Self::AvatarEffect),
            4 => Self::Badge(item.to_owned()),
            6 if figure.is_empty() => Self::Unknown,
            6 => Self::Bot(figure.to_owned()),
            8 => numbered(Self::Currency),
            9 => numbered(Self::ChatStyle),
            10 => Self::Pet(figure.to_owned()),
            12 => numbered(Self::Habbicon),
            _ => Self::Nothing,
        }
    }
}

#[derive(Debug)]
enum Drawing {
    Furni { class: String, color: u16 },
    Pet(PetFigure),
    Head(String),
    Habbicon(i32),
}

#[derive(Debug)]
struct Slot {
    name: String,
    drawing: Drawing,
    area: (i32, i32),
    direction: i32,
    quads: Vec<Quad>,
}

impl Slot {
    fn center(&self) -> [f32; 2] {
        [(self.area.0 / 2) as f32, (self.area.1 / 2) as f32]
    }
}

pub struct Catalogue<'a> {
    pub ui: &'a UiContent,
    pub chat: &'a ChatSkins,
    pub gamedata: &'a Gamedata,
}

#[derive(Default)]
pub struct ProductIcons {
    slots: Vec<Slot>,
    furni: FurniImages,
    pets: PetImages,
    composer: Composer,
}

fn show<'a>(root: &'a mut Node, name: &str) -> Option<&'a mut Node> {
    let node = root.find_mut(name)?;
    node.visible = true;
    Some(node)
}

fn set_asset(node: &mut Node, asset: String) {
    node.kind = STATIC_BITMAP.into();
    node.vars.insert("asset_uri".into(), asset.into());
    node.vars.insert("pivot_point".into(), "center".into());
    for axis in ["stretched_x", "stretched_y"] {
        node.vars.insert(axis.into(), "false".into());
    }
}

fn show_currency(root: &mut Node, ui: &UiContent, style: i32) {
    let Some(icon) = show(root, ICON) else { return };
    icon.style = style;
    let size = ui.theme.descriptions.get(ICON, style).and_then(|icon| ui.skins.get(&icon.asset)?.described_size(icon));
    let Some((width, height)) = size else { return };
    icon.params |= ALIGN_CENTER | ALIGN_MIDDLE;
    icon.resize_aligned(width, height);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetCanvas {
    pub area: (i32, i32),
    pub direction: i32,
    pub zoom: i32,
}

impl PetCanvas {
    pub fn of(node: &Node) -> Self {
        let direction = if node.var(PET_DIRECTION) == Some("south") { PET_SOUTH } else { PET_SOUTH_EAST };
        let zoom = node.var("pet_image:zoomX").and_then(|zoom| zoom.parse().ok()).unwrap_or(1);
        Self { area: (node.rect.w, node.rect.h), direction, zoom }
    }
}

pub fn draw_pet(
    pets: &mut PetImages,
    figure: &PetFigure,
    canvas: PetCanvas,
    gamedata: &Gamedata,
    assets: &mut crate::engine::assets::AssetStore,
    compositions: &mut Compositions,
    quads: &mut Vec<Quad>,
) {
    let look = PetLook { figure, direction: canvas.direction, scale: PET_SCALE, full_body: true, posture: Some(PET_POSTURE) };
    let Some(size) = pets.render(assets, gamedata, look, quads) else { return };
    let (width, height) = canvas.area;
    let centred = |w: i32, h: i32| (((width - w) / 2) as f32, ((height - h) / 2) as f32);
    let fits = size.w * canvas.zoom <= width && size.h * canvas.zoom <= height;
    let zoom = match (fits, canvas.zoom) {
        (true, zoom) => Some(zoom),
        (false, 1) => None,
        (false, zoom) => Some(zoom / 2),
    };
    if let Some(zoom) = zoom {
        let (x, y) = centred(size.w * zoom, size.h * zoom);
        place(quads, x, y, zoom as f32);
        return;
    }
    let half = ((size.w / 2).max(1), (size.h / 2).max(1));
    let mut hasher = AHasher::default();
    (PET, canvas.direction, figure.type_id, figure.palette_id, &figure.color).hash(&mut hasher);
    for part in &figure.custom_parts {
        (part.layer_id, part.part_id, part.palette_id).hash(&mut hasher);
    }
    let image = compositions.request_image(ImageKey(hasher.finish()), (half.0 as u32, half.1 as u32), ComposeKind::Half, quads);
    let (x, y) = centred(half.0, half.1);
    quads.clear();
    quads.push(Quad::sprite(image, x, y, false));
}

pub fn centred_image(image: TexRect, center: [f32; 2]) -> Quad {
    let x = (center[0] - f32::from(image.w) / 2.0).floor();
    let y = (center[1] - f32::from(image.h) / 2.0).floor();
    Quad::sprite(image, x, y, false)
}

impl ProductIcons {
    pub fn clear(&mut self) {
        self.slots.clear();
    }

    pub fn remove(&mut self, name: &str) {
        self.slots.retain(|slot| slot.name != name);
    }

    pub fn show(&mut self, widget: &mut Node, name: &str, product: &Product, catalogue: &Catalogue) {
        let mut root = catalogue.ui.product_icon.root.clone();
        self.fill_in(&mut root, name, product, catalogue);
        widget.kind = CONTAINER.into();
        widget.children = vec![root];
    }

    pub fn fill_in(&mut self, root: &mut Node, name: &str, product: &Product, catalogue: &Catalogue) {
        self.remove(name);
        for part in [BITMAP, BADGE, PET, UNKNOWN, ICON] {
            if let Some(node) = root.find_mut(part) {
                node.visible = false;
            }
        }
        if let Some((part, drawing)) = Self::fill(root, product, catalogue)
            && let Some(node) = show(root, part)
        {
            let PetCanvas { area, direction, .. } = PetCanvas::of(node);
            node.kind = BITMAP.into();
            node.name = name.into();
            self.slots.push(Slot { name: name.to_owned(), drawing, area, direction, quads: Vec::new() });
        }
    }

    fn fill(root: &mut Node, product: &Product, catalogue: &Catalogue) -> Option<(&'static str, Drawing)> {
        let furni = |wall: bool, id: i32| {
            let class = item_class(&catalogue.gamedata.furnidata, wall, id, "")?;
            Some((BITMAP, Drawing::Furni { color: color_index(&class), class }))
        };
        match product {
            Product::Unknown => {
                show(root, UNKNOWN);
            }
            Product::Nothing => {}
            Product::FloorItem(id) => return furni(false, *id),
            Product::WallItem(id) if WALL_DECORATIONS.contains(id) => {}
            Product::WallItem(id) => return furni(true, *id),
            Product::AvatarEffect(id) => {
                if let Some(node) = show(root, BITMAP) {
                    set_asset(node, format!("fx_icon_{id}_png"));
                }
            }
            Product::Badge(code) => {
                if let Some(node) = show(root, BADGE) {
                    set_asset(node, badge_url(code));
                }
            }
            Product::Pet(figure) => return Some((PET, Drawing::Pet(pet_figure(figure)))),
            Product::Bot(figure) => return Some((BITMAP, Drawing::Head(figure.clone()))),
            Product::Habbicon(id) => return Some((BITMAP, Drawing::Habbicon(*id))),
            Product::ChatStyle(id) => {
                let url = catalogue.chat.selector_preview(*id).and_then(|asset| catalogue.chat.bundle.url(&asset));
                if let (Some(url), Some(node)) = (url, show(root, BITMAP)) {
                    set_asset(node, url);
                }
            }
            Product::Currency(kind) => match icon_style(*kind, true, &catalogue.gamedata.variables) {
                0 => {}
                style => show_currency(root, catalogue.ui, style),
            },
        }
        None
    }

    pub fn draw(&mut self, state: &mut State) {
        let Some(boot) = state.boot.as_ref() else { return };
        let gamedata = &boot.gamedata;
        for slot in &mut self.slots {
            let center = slot.center();
            let Slot { drawing, quads, area, direction, .. } = slot;
            quads.clear();
            match drawing {
                Drawing::Furni { class, color } => self.furni.icon(&mut state.assets, gamedata, class, *color, center, quads),
                Drawing::Pet(figure) => {
                    let canvas = PetCanvas { area: *area, direction: *direction, zoom: 1 };
                    draw_pet(&mut self.pets, figure, canvas, gamedata, &mut state.assets, &mut state.compositions, quads);
                }
                Drawing::Head(figure) => {
                    let mut faces = Faces { avatar: &boot.content.avatar, gamedata, assets: &mut state.assets };
                    faces.cropped(&mut self.composer, &parse_figure(figure), HEAD, center, quads);
                }
                Drawing::Habbicon(id) => {
                    quads.push(match state.habbicons.library.image(&mut state.assets, HabbiconKey::preview(*id)) {
                        Some(image) => centred_image(image, center),
                        None => {
                            let corner = [center[0] - HABBICON_SIZE / 2.0, center[1] - HABBICON_SIZE / 2.0];
                            Quad::sprite(state.screen.white, corner[0], corner[1], false)
                                .scaled(HABBICON_SIZE, HABBICON_SIZE)
                                .tint(HABBICON_PLACEHOLDER, u8::MAX)
                        }
                    });
                }
            }
        }
    }

    pub fn bitmaps(&self) -> impl Iterator<Item = (&str, &[Quad])> {
        self.slots.iter().map(|slot| (slot.name.as_str(), slot.quads.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewards_become_products_by_category() {
        assert_eq!(Product::reward(1, "17", ""), Product::FloorItem(17));
        assert_eq!(Product::reward(11, "17", ""), Product::FloorItem(17));
        assert_eq!(Product::reward(4, "ACH_1", ""), Product::Badge("ACH_1".into()));
        assert_eq!(Product::reward(10, "0", "1 2 ffffff"), Product::Pet("1 2 ffffff".into()));
        assert_eq!(Product::reward(6, "0", ""), Product::Unknown);
        assert_eq!(Product::reward(8, "words", ""), Product::Nothing);
        assert_eq!((Product::reward(-1, "", ""), Product::reward(3, "", "")), (Product::Unknown, Product::Nothing));
    }
}
