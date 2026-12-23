use std::borrow::Cow;

use ahash::AHashSet;
use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use plugins::ui::{Direction, Kind, Widget};
use render::Quad;

use super::names::Name;
use crate::host::State;
use crate::imaging::badge_display::badge_url;
use crate::imaging::furni_image::FurniImages;
use crate::imaging::portrait::Faces;
use crate::imaging::product_icon::centred_image;
use crate::modules::client_plugins::cover::Cover;
use crate::modules::client_plugins::images::{OWNER_SIDE, is_badge};

const HEAD: (i32, i32) = (54, 62);
const AVATAR: (i32, i32) = (64, 110);
/// The side of the pictures of furni and badges.
pub const ICON: i32 = 40;
const DISABLED: u8 = 128;
/// What goes in the title of the windows of a plugin without an icon.
const ANYBODY: &str = "pursearea_settings_icon";

#[derive(Debug, Clone, PartialEq)]
pub enum Subject<'t> {
    Image(Cow<'t, str>),
    /// The icon of the plugin itself, small.
    Owner,
    Avatar { figure: Cow<'t, str>, facing: Direction, is_head: bool },
    Furni(Cow<'t, str>),
    Badge(Cow<'t, str>),
}

/// The room an avatar takes, whole or only its head.
pub fn avatar_size(is_head: bool) -> (i32, i32) {
    if is_head { HEAD } else { AVATAR }
}

struct Picture {
    name: String,
    subject: Subject<'static>,
    is_enabled: bool,
    quads: Vec<Quad>,
}

/// Draws the pictures of a view: the images of the plugin, avatars, furni and badges.
#[derive(Default)]
pub struct Painter {
    badges: AHashSet<Box<str>>,
    composer: Composer,
    furni: FurniImages,
}

const MOST_BADGES: usize = 1_000;

impl Painter {
    /// Whether the picture of a badge can be asked for: a view cannot ask the hotel for new ones without end.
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
            Subject::Furni(name) => {
                let color = assets::gamedata::color_index(name);
                self.furni.icon(&mut state.assets, &boot.gamedata, name, color, [half, half], out);
            }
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
        Kind::Furni { name } => Subject::Furni(name.clone().into()),
        Kind::Badge { code } => Subject::Badge(code.clone().into()),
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
            self.put(Name::Picture(widget.id).to_string(), subject, widget.is_enabled);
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
