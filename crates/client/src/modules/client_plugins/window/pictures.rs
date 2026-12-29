use std::borrow::Cow;

use ahash::AHashSet;
use assets::gamedata::{base_class, color_index};
use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use plugins::color::Color;
use plugins::ui::{Direction, Kind, SlotLook, SlotPicture, Widget};
use proto::messages::StuffValues;
use render::{Clip, Quad, TexRect};

use super::names::Name;
use super::page::STRANGE;
use crate::content::UiContent;
use crate::engine::assets::AssetStore;
use crate::host::State;
use crate::imaging::badge_display::badge_url;
use crate::imaging::furni_image::{FurniImages, FurniLook, IconLook, Posed, Side};
use crate::imaging::portrait::Faces;
use crate::imaging::product_icon::centred_image;
use crate::imaging::recolor_palette::recoloured;
use crate::modules::client_plugins::cover::Cover;
use crate::modules::client_plugins::desk::degrees;
use crate::modules::client_plugins::images::{OWNER_SIDE, is_badge};

const HEAD: (i32, i32) = (54, 62);
const AVATAR: (i32, i32) = (64, 110);
pub const FACE: (i32, i32) = (25, 25);
pub const ICON: i32 = 40;
pub const FURNI_VIEW: (i32, i32) = (130, 110);
const CELL_EDGE: f32 = 2.0;
const PLAIN_WRAPPING: (i32, i32) = (0, 0);
const DISABLED: u8 = 128;
const ANYBODY: &str = "pursearea_settings_icon";

#[derive(Debug, Clone, PartialEq)]
pub enum Subject<'t> {
    Image(Cow<'t, str>),
    Owner,
    Avatar { figure: Cow<'t, str>, facing: Direction, is_head: bool },
    Furni(Cow<'t, str>, Option<Color>),
    FurniView(Cow<'t, str>, plugins::room::FurniLook, Side),
    Badge(Cow<'t, str>),
    Centred(Cow<'t, str>),
    SmallHead(Cow<'t, str>),
    Face(Cow<'t, str>),
    Client(Cow<'t, str>),
}

fn client_image(ui: &UiContent, assets: &mut AssetStore, name: &str) -> Option<TexRect> {
    let sprite = ui.sprite(name);
    let sheet = sprite.map_or(name, |sprite| &*sprite.sheet);
    let image = assets.image(sheet, || ui.url(sheet))?;
    match sprite.map(|sprite| sprite.area) {
        Some(area) => image.sub(area.x as u16, area.y as u16, area.w as u16, area.h as u16),
        None => Some(image),
    }
}

fn painted(color: Color) -> StuffValues {
    recoloured(&StuffValues::Legacy, color.number())
}

pub fn avatar_size(is_head: bool) -> (i32, i32) {
    if is_head { HEAD } else { AVATAR }
}

struct Picture {
    name: String,
    subject: Subject<'static>,
    is_enabled: bool,
    quads: Vec<Quad>,
}

#[derive(Default)]
pub struct Painter {
    badges: AHashSet<Box<str>>,
    composer: Composer,
    furni: FurniImages,
}

const MOST_BADGES: usize = 1_000;

impl Painter {
    fn may_get(&mut self, code: &str) -> bool {
        self.badges.contains(code) || (is_badge(code) && self.badges.len() < MOST_BADGES && self.badges.insert(code.into()))
    }

    pub fn draw(&mut self, state: &mut State, plugin: &Cover, subject: &Subject<'_>, out: &mut Vec<Quad>) {
        out.clear();
        let Some(boot) = state.boot.as_ref() else { return };
        let half = (ICON / 2) as f32;
        match subject {
            Subject::Image(file) => {
                let image = plugin.images().texture(&mut state.assets, plugin.package(), file);
                out.extend(image.map(|image| Quad::sprite(image, 0.0, 0.0, false)));
            }
            Subject::Owner => {
                let icon = plugin.images().owner(&mut state.assets, plugin.package());
                let icon = icon.or_else(|| state.assets.image(ANYBODY, || boot.content.ui.url(ANYBODY)));
                out.extend(icon.map(|image| centred_image(image, [OWNER_SIDE as f32 / 2.0; 2])));
            }
            Subject::Avatar { figure, facing, is_head } => {
                let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
                let portrait = Portrait { scale: Scale::Large, dir: *facing as u8, head_only: *is_head };
                let size = avatar_size(*is_head);
                let center = [(size.0 / 2) as f32, (size.1 / 2) as f32];
                faces.cropped(&mut self.composer, &parse_figure(figure), portrait, center, out);
            }
            Subject::Furni(name, paint) => {
                let values = paint.map(painted);
                let icon = IconLook { class: name, color: color_index(name), guild: None, values: values.as_ref(), wrapping: None };
                let before = out.len();
                self.furni.icon_of(&mut state.assets, &boot.gamedata, icon, [half, half], out);
                if out.len() == before {
                    let gift = IconLook { wrapping: Some(PLAIN_WRAPPING), ..icon };
                    self.furni.icon_of(&mut state.assets, &boot.gamedata, gift, [half, half], out);
                }
            }
            Subject::FurniView(name, look, side) => {
                let (width, height) = if *side == Side::Full { FURNI_VIEW } else { (ICON, ICON) };
                let center = [(width / 2) as f32, (height / 2) as f32];
                let first = || state.assets.peek(base_class(name))?.library.furni.as_ref()?.directions.first().copied().map(i32::from);
                let direction = look.direction.map(degrees).or_else(first).unwrap_or_default();
                let values = look.color.map(painted);
                let shown = FurniLook { class: name, state: look.state.unwrap_or_default(), color: color_index(name) };
                let furni = Posed { look: shown, direction, values: values.as_ref(), badge: None };
                self.furni.posed_at(&mut state.assets, &boot.gamedata, (furni, *side), center, out);
                let is_too_big = self.furni.preview_size().is_some_and(|size| size.0 > width || size.1 > height);
                if *side == Side::Full && is_too_big {
                    out.clear();
                    self.furni.posed_at(&mut state.assets, &boot.gamedata, (furni, Side::Half), center, out);
                }
                if out.is_empty() {
                    let icon = IconLook { class: name, color: shown.color, guild: None, values: values.as_ref(), wrapping: None };
                    self.furni.icon_of(&mut state.assets, &boot.gamedata, icon, center, out);
                }
                let edge = if *side == Side::Full { 0.0 } else { CELL_EDGE };
                if *side == Side::Half {
                    let over = self.furni.preview_size().map_or(0, |size| size.1 / 2 - (height - 2 * CELL_EDGE as i32)).max(0);
                    out.iter_mut().for_each(|quad| *quad = quad.translated(0.0, (over / 2) as f32));
                }
                let inside = Clip::Rect { x: edge, y: edge, w: width as f32 - 2.0 * edge, h: height as f32 - 2.0 * edge };
                out.iter_mut().for_each(|quad| *quad = quad.clip(inside));
            }
            Subject::Centred(file) => {
                let image = plugin.images().texture(&mut state.assets, plugin.package(), file);
                out.extend(image.map(|image| centred_image(image, [half, half])));
            }
            Subject::SmallHead(figure) => {
                let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
                let portrait = Portrait { scale: Scale::Small, dir: Direction::East as u8, head_only: true };
                faces.cropped(&mut self.composer, &parse_figure(figure), portrait, [half, half], out);
            }
            Subject::Face(figure) => {
                let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
                let Some(face) = faces.user_face(&mut self.composer, &mut state.compositions, &parse_figure(figure), |crop| crop) else { return };
                let corner = ((FACE.0 - face.w as i32) / 2, (FACE.1 - face.h as i32) / 2);
                let inside = Clip::Rect { x: 0.0, y: 0.0, w: FACE.0 as f32, h: FACE.1 as f32 };
                out.push(Quad::sprite(face, corner.0 as f32, corner.1 as f32, false).clip(inside));
            }
            Subject::Client(name) if name.contains(STRANGE) => {}
            Subject::Client(name) => out.extend(client_image(&boot.content.ui, &mut state.assets, name).map(|image| Quad::sprite(image, 0.0, 0.0, false))),
            Subject::Badge(code) if !self.may_get(code) => {}
            Subject::Badge(code) => {
                let ui = &boot.content.ui;
                let asset = badge_url(code);
                out.extend(state.assets.image(&asset, || ui.url(&asset)).map(|image| centred_image(image, [half, half])));
            }
        }
    }
}

fn subject_of(kind: &Kind) -> Option<Subject<'static>> {
    Some(match kind {
        Kind::Image(image) => Subject::Image(image.file().to_owned().into()),
        Kind::Avatar { figure, facing, is_head } => Subject::Avatar { figure: figure.clone().into(), facing: *facing, is_head: *is_head },
        Kind::Face { figure } => Subject::Face(figure.clone().into()),
        Kind::Furni { name } => Subject::Furni(name.clone().into(), None),
        Kind::FurniView { name, look } => Subject::FurniView(name.clone().into(), *look, Side::Full),
        Kind::Badge { code } => Subject::Badge(code.clone().into()),
        Kind::Slot(look) => match look.picture.clone()? {
            SlotPicture::Image(image) => Subject::Centred(image.file().to_owned().into()),
            SlotPicture::Furni(class) => Subject::Furni(class.into(), look.color),
            SlotPicture::FurniView(class, look) => Subject::FurniView(class.into(), look, Side::Half),
            SlotPicture::Badge(code) => Subject::Badge(code.into()),
            SlotPicture::Head(figure) => Subject::SmallHead(figure.into()),
        },
        _ => return None,
    })
}

#[derive(Default)]
pub struct Pictures {
    painter: Painter,
    shown: Vec<Picture>,
}

impl Pictures {
    pub fn clear(&mut self) {
        self.shown.clear();
    }

    pub fn show(&mut self, widget: &Widget) {
        if let Some(subject) = subject_of(&widget.kind) {
            let is_gone = matches!(&widget.kind, Kind::Slot(look) if look.count == Some(0));
            self.put(Name::Picture(widget.id).to_string(), subject, widget.is_enabled && !is_gone);
        }
        if let Kind::Slot(SlotLook { mark: Some(mark), .. }) = &widget.kind {
            self.put(Name::TabIcon(widget.id, 0).to_string(), Subject::Image(mark.file().to_owned().into()), true);
        }
        if let Kind::Tabs { heads, .. } = &widget.kind {
            for (index, head) in (0..).zip(heads) {
                if let Some(image) = &head.icon {
                    self.put(
                        Name::TabIcon(widget.id, index).to_string(),
                        Subject::Image(image.file().to_owned().into()),
                        widget.is_enabled,
                    );
                }
            }
        }
    }

    pub fn put(&mut self, name: String, subject: Subject<'static>, is_enabled: bool) {
        self.shown.push(Picture { name, subject, is_enabled, quads: Vec::new() });
    }

    pub fn draw(&mut self, state: &mut State, plugin: &Cover) {
        for picture in &mut self.shown {
            self.painter.draw(state, plugin, &picture.subject, &mut picture.quads);
            if !picture.is_enabled {
                picture.quads.iter_mut().for_each(|quad| quad.color[3] = quad.color[3].min(DISABLED));
            }
        }
    }

    pub fn bitmaps(&self) -> impl Iterator<Item = (&str, &[Quad])> {
        self.shown.iter().map(|picture| (picture.name.as_str(), picture.quads.as_slice()))
    }
}
