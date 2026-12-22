use super::super::actions::GuideStatus;
use super::{Avatar, Sprite};

pub(super) const BUBBLE_DEPTH: f64 = -0.02;
const TYPING: [&str; 2] = ["user_typing_png", "user_typing_small_png"];
const MUTED: [&str; 2] = ["user_muted_png", "user_muted_small_png"];
const GUIDE: &str = "user_guide_bubble_png";
const GUIDE_REQUESTER: &str = "user_guide_requester_bubble_png";

fn fixed_bubble(s: &mut Sprite, asset: &'static str, x: f64, y: f64) {
    s.visible = true;
    s.alpha = 255.0;
    s.asset = Some(asset);
    s.x = x;
    s.y = y;
    s.depth = BUBBLE_DEPTH;
}

pub(super) fn typing_update(s: &mut Sprite, avatar: Avatar) {
    let (x, y) = if avatar.small() { (3.0, -42.0) } else { (14.0, -83.0) };
    fixed_bubble(s, avatar.pick(TYPING), x, y + avatar.lift(avatar.unit()));
}

pub(super) fn muted_update(s: &mut Sprite, avatar: Avatar) {
    let (x, y) = if avatar.small() { (-12.0, -66.0) } else { (-15.0, -110.0) };
    fixed_bubble(s, avatar.pick(MUTED), x, y + avatar.lift(avatar.unit()));
}

pub(super) fn guide_update(s: &mut Sprite, avatar: Avatar, status: GuideStatus) {
    let asset = if status == GuideStatus::Guide { GUIDE } else { GUIDE_REQUESTER };
    let y = if avatar.small() { -80.0 } else { -120.0 };
    fixed_bubble(s, asset, -19.0, y + avatar.lift(avatar.unit()));
}

#[cfg(test)]
mod tests {
    use super::super::fixture::LARGE;
    use super::super::{Additions, Model, Posture};
    use super::*;

    #[test]
    fn typing_sits_above_the_head_and_lowers_when_seated() {
        let mut a = Additions::default();
        a.frame(Model { typing: true, ..Model::default() }, 1, LARGE, 0.0);
        let s = *a.sprites().next().unwrap();
        assert_eq!((s.asset, s.x, s.y, s.alpha, s.depth), (Some("user_typing_png"), 14.0, -83.0, 255.0, -0.02));
        let seated = Avatar { posture: Posture::Sit, scale: 32, ..LARGE };
        a.frame(Model { typing: true, ..Model::default() }, 2, seated, 16.0);
        let s = *a.sprites().next().unwrap();
        assert_eq!((s.asset, s.x, s.y), (Some("user_typing_small_png"), 3.0, -26.0));
    }

    #[test]
    fn muting_hides_the_typing_bubble() {
        let mut a = Additions::default();
        a.frame(Model { typing: true, muted: true, ..Model::default() }, 1, LARGE, 0.0);
        let assets: Vec<_> = a.sprites().map(|s| s.asset).collect();
        assert_eq!(assets, vec![Some("user_muted_png")]);
    }

    #[test]
    fn guide_bubbles_follow_the_status() {
        let mut a = Additions::default();
        a.frame(Model { guide: GuideStatus::Requester, ..Model::default() }, 1, LARGE, 0.0);
        let s = *a.sprites().next().unwrap();
        assert_eq!((s.asset, s.x, s.y), (Some("user_guide_requester_bubble_png"), -19.0, -120.0));
    }
}
