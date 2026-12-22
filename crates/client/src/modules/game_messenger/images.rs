use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use render::Quad;

use super::model::{Avatar, Item, Me};
use super::view::{HabbiconSlot, MessengerView, SEPARATOR, bubble_slot, group_slot, head_slot};
use crate::habbicons::{Habbicons, ImageKey};
use crate::host::Ctx;
use crate::imaging::group_badge;
use crate::imaging::portrait::Faces;
use crate::widgets::chat_bubble::Side;

const SOUTH_EAST: u8 = 2;
const SOUTH_WEST: u8 = 4;
const SEPARATOR_IMAGE: &str = "illumina_light_separator_png";
const SEPARATOR_REGION: (u16, u16, u16, u16) = (3, 0, 3, 2);
const SEPARATOR_LABEL: &str = "separator_label";
const CONVERSATION: &str = "conversation";
const HABBICON_SCALE: i32 = 2;
const HEAD: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: true };

#[derive(Debug, Clone)]
enum Source {
    Head(Vec<FigureEntry>),
    Badge(String),
    Body { figure: Vec<FigureEntry>, dir: u8 },
    Habbicon { id: i32, side: Side },
}

#[derive(Debug)]
struct Picture {
    slot: String,
    source: Source,
    quads: Vec<Quad>,
}

impl Picture {
    fn new(slot: String, source: Source) -> Self {
        Self { slot, source, quads: Vec::new() }
    }

    fn of_avatar(avatar: &Avatar) -> Self {
        if avatar.id < 0 {
            Self::new(group_slot(avatar.id), Source::Badge(avatar.figure.clone()))
        } else {
            Self::new(head_slot(avatar.id), Source::Head(parse_figure(&avatar.figure)))
        }
    }

    fn of_item(index: usize, item: &Item, me: &Me) -> Option<Self> {
        let Item::Bubble(bubble) = item else { return None };
        let (figure, dir) = if bubble.own { (&me.figure, SOUTH_EAST) } else { (&bubble.figure, SOUTH_WEST) };
        Some(Self::new(bubble_slot(index), Source::Body { figure: parse_figure(figure), dir }))
    }

    fn of_habbicon(slot: &HabbiconSlot) -> Self {
        Self::new(slot.name.clone(), Source::Habbicon { id: slot.id, side: slot.side })
    }
}

fn mirrored(side: Side, direction: i8) -> bool {
    let shown = match side {
        Side::Left => 1,
        Side::Right => -1,
    };
    direction != 0 && direction != shown
}

#[derive(Default)]
pub struct Images {
    composer: Composer,
    pictures: Vec<Picture>,
    separator: Vec<Quad>,
}

impl Images {
    pub fn rebuild(&mut self, avatars: &[Avatar], items: &[Item], habbicons: &[HabbiconSlot], me: &Me) {
        let mut previous = std::mem::take(&mut self.pictures);
        let wanted = avatars
            .iter()
            .map(Picture::of_avatar)
            .chain(items.iter().enumerate().filter_map(|(index, item)| Picture::of_item(index, item, me)))
            .chain(habbicons.iter().map(Picture::of_habbicon));
        self.pictures = wanted
            .map(|mut picture| {
                if let Some(old) = previous.iter_mut().find(|old| old.slot == picture.slot) {
                    picture.quads = std::mem::take(&mut old.quads);
                }
                picture
            })
            .collect();
    }

    pub fn refresh(&mut self, ctx: &mut Ctx, view: &MessengerView) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let conversation = view.window.rect_of(CONVERSATION);
        for picture in &mut self.pictures {
            let Some(rect) = view.window.rect_of(&picture.slot) else { continue };
            let listed = matches!(picture.source, Source::Body { .. } | Source::Habbicon { .. });
            if listed && conversation.is_none_or(|area| area.intersect(rect).is_empty()) {
                continue;
            }
            if let Source::Badge(code) = &picture.source {
                let mut image = group_badge::image_for(&ctx.state.assets, &ctx.state.social, code, true);
                if image.is_none() {
                    group_badge::ensure(ctx, code);
                    image = group_badge::image_for(&ctx.state.assets, &ctx.state.social, code, true);
                }
                picture.quads.clear();
                picture.quads.extend(image.map(|tex| {
                    let (x, y) = ((rect.w - i32::from(tex.w)) / 2, (rect.h - i32::from(tex.h)) / 2);
                    Quad::sprite(tex, x as f32, y as f32, false)
                }));
                continue;
            }
            let state = &mut *ctx.state;
            let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
            match &picture.source {
                Source::Head(figure) => {
                    let head = faces.avatar_image(&mut self.composer, &mut state.compositions, figure, HEAD, true, None);
                    picture.quads.clear();
                    picture.quads.extend(head.map(|tex| Quad::sprite(tex, 0.0, 0.0, false)));
                }
                Source::Body { figure, dir } => {
                    let portrait = Portrait { scale: Scale::Large, dir: *dir, head_only: false };
                    faces.canvas(&mut self.composer, figure, portrait, &mut picture.quads);
                }
                Source::Habbicon { id, side } => {
                    let Habbicons { library, .. } = &mut state.habbicons;
                    let image = library.image(&mut state.assets, ImageKey::preview(*id));
                    let mirror = mirrored(*side, library.direction(*id));
                    picture.quads.clear();
                    picture.quads.extend(image.map(|tex| {
                        let (w, h) = (i32::from(tex.w) * HABBICON_SCALE, i32::from(tex.h) * HABBICON_SCALE);
                        Quad::sprite(tex, 0.0, 0.0, mirror).scaled(w as f32, h as f32)
                    }));
                }
                Source::Badge(_) => {}
            }
        }
        self.draw_separator(ctx, view);
    }

    fn draw_separator(&mut self, ctx: &mut Ctx, view: &MessengerView) {
        self.separator.clear();
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let ui = &boot.content.ui;
        let Some(sheet) = ctx.state.assets.image(SEPARATOR_IMAGE, || ui.url(SEPARATOR_IMAGE)) else { return };
        let (x, y, w, h) = SEPARATOR_REGION;
        let (Some(tex), Some(canvas)) = (sheet.sub(x, y, w, h), view.window.root.find(SEPARATOR)) else { return };
        let label = view.window.root.find(SEPARATOR_LABEL).filter(|l| l.visible).map(|l| (l.rect.x, l.rect.x + l.rect.w));
        let line_y = canvas.rect.h / 2 - 1;
        for px in (0..canvas.rect.w).step_by(usize::from(w)) {
            let end = (px + i32::from(w)).min(canvas.rect.w);
            if label.is_none_or(|(left, right)| px >= right || end <= left) {
                self.separator.push(Quad::sprite(tex, px as f32, line_y as f32, false));
            }
        }
    }

    pub fn slots(&self) -> Vec<(&str, &[Quad])> {
        let pictures = self.pictures.iter().map(|p| (p.slot.as_str(), p.quads.as_slice()));
        pictures.chain([(SEPARATOR, self.separator.as_slice())]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avatar(id: i32, figure: &str) -> Avatar {
        Avatar { id, name: String::new(), figure: figure.into(), visible: true, indicator: false }
    }

    #[test]
    fn habbicons_face_the_other_speaker() {
        assert!(!mirrored(Side::Left, 1) && mirrored(Side::Right, 1));
        assert!(mirrored(Side::Left, -1) && !mirrored(Side::Right, -1));
        assert!(!mirrored(Side::Left, 0) && !mirrored(Side::Right, 0));
    }

    #[test]
    fn groups_show_their_badge_and_friends_their_head() {
        let mut images = Images::default();
        let me = Me { id: 1, name: String::new(), figure: String::new() };
        images.rebuild(&[avatar(2, "hd-180-1"), avatar(-5, "b01")], &[], &[], &me);
        assert!(matches!(&images.pictures[0].source, Source::Head(figure) if figure.len() == 1));
        assert!(matches!(&images.pictures[1].source, Source::Badge(code) if code == "b01"));
        assert_eq!(images.slots().iter().map(|s| s.0).collect::<Vec<_>>(), vec!["head_2", "group_-5", SEPARATOR]);
    }
}
