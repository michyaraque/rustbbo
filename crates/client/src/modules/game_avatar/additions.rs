use render::Quad;

use super::actions::GuideStatus;
use crate::content::Bundle;
use crate::engine::assets::AssetStore;
use crate::scene::painter::Painter;

const TICK_MS: f64 = 41.0;
const SMALL_LIMIT: i32 = 48;
const BUBBLE_DEPTH: f64 = -0.02;
const NUMBER_DEPTH: f64 = -0.01;
const BLOW: i32 = 2;

const TYPING: [&str; 2] = ["user_typing_png", "user_typing_small_png"];
const MUTED: [&str; 2] = ["user_muted_png", "user_muted_small_png"];
const BLOW_KISS: [&str; 2] = ["user_blowkiss_png", "user_blowkiss_small_png"];
const GUIDE: &str = "user_guide_bubble_png";
const GUIDE_REQUESTER: &str = "user_guide_requester_bubble_png";
const IDLE_LEFT: [[&str; 2]; 2] =
    [["user_idle_left_1_png", "user_idle_left_1_small_png"], ["user_idle_left_2_png", "user_idle_left_2_small_png"]];
const IDLE_RIGHT: [[&str; 2]; 2] =
    [["user_idle_right_1_png", "user_idle_right_1_small_png"], ["user_idle_right_2_png", "user_idle_right_2_small_png"]];
const NUMBERS: [[&str; 2]; 5] = [
    ["number_1_png", "number_1_small_png"],
    ["number_2_png", "number_2_small_png"],
    ["number_3_png", "number_3_small_png"],
    ["number_4_png", "number_4_small_png"],
    ["number_5_png", "number_5_small_png"],
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprite {
    pub asset: Option<&'static str>,
    pub x: f64,
    pub y: f64,
    pub alpha: f64,
    pub visible: bool,
    pub depth: f64,
}

impl Default for Sprite {
    fn default() -> Self {
        Self { asset: None, x: 0.0, y: 0.0, alpha: 255.0, visible: true, depth: 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Posture {
    #[default]
    Other,
    Sit,
    Lay,
}

impl Posture {
    pub fn of(posture: Option<&str>) -> Self {
        match posture {
            Some("sit") => Posture::Sit,
            Some("lay") => Posture::Lay,
            _ => Posture::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Avatar {
    pub posture: Posture,
    pub angle: i32,
    pub scale: i32,
}

impl Avatar {
    fn small(self) -> bool {
        self.scale < SMALL_LIMIT
    }

    fn pick(self, assets: [&'static str; 2]) -> &'static str {
        assets[usize::from(self.small())]
    }

    fn unit(self) -> f64 {
        if self.small() { 32.0 } else { 64.0 }
    }

    fn lift(self, lay: f64) -> f64 {
        match self.posture {
            Posture::Sit => self.unit() / 2.0,
            Posture::Lay => lay,
            Posture::Other => 0.0,
        }
    }
}

pub fn body_angle(body_degrees: i32) -> i32 {
    (body_degrees + 135).rem_euclid(360)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Model {
    pub sleeping: bool,
    pub muted: bool,
    pub typing: bool,
    pub guide: GuideStatus,
    pub number: i32,
    pub expression: i32,
}

fn fixed_bubble(s: &mut Sprite, asset: &'static str, x: f64, y: f64) {
    s.visible = true;
    s.alpha = 255.0;
    s.asset = Some(asset);
    s.x = x;
    s.y = y;
    s.depth = BUBBLE_DEPTH;
}

fn typing_update(s: &mut Sprite, avatar: Avatar) {
    let (x, y) = if avatar.small() { (3.0, -42.0) } else { (14.0, -83.0) };
    fixed_bubble(s, avatar.pick(TYPING), x, y + avatar.lift(avatar.unit()));
}

fn muted_update(s: &mut Sprite, avatar: Avatar) {
    let (x, y) = if avatar.small() { (-12.0, -66.0) } else { (-15.0, -110.0) };
    fixed_bubble(s, avatar.pick(MUTED), x, y + avatar.lift(avatar.unit()));
}

fn guide_update(s: &mut Sprite, avatar: Avatar, status: GuideStatus) {
    let asset = if status == GuideStatus::Guide { GUIDE } else { GUIDE_REQUESTER };
    let y = if avatar.small() { -80.0 } else { -120.0 };
    fixed_bubble(s, asset, -19.0, y + avatar.lift(avatar.unit()));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdleState {
    Delay,
    FrameA,
    FrameB,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct IdleZ {
    start: f64,
    state: IdleState,
    asset: Option<&'static str>,
}

impl IdleZ {
    const DELAY_MS: f64 = 2000.0;
    const FRAME_MS: f64 = 2000.0;

    fn new(now: f64) -> Self {
        Self { start: now, state: IdleState::Delay, asset: None }
    }

    fn facing_right(avatar: Avatar) -> bool {
        matches!(avatar.angle, 135 | 180 | 225 | 270)
    }

    fn frame(avatar: Avatar, frame: usize) -> &'static str {
        let side = if Self::facing_right(avatar) { IDLE_RIGHT } else { IDLE_LEFT };
        avatar.pick(side[frame - 1])
    }

    fn animate(&mut self, s: &mut Sprite, avatar: Avatar, now: f64) -> bool {
        let next = match self.state {
            IdleState::Delay if now - self.start >= Self::DELAY_MS => Some((IdleState::FrameA, 1)),
            _ => None,
        };
        self.advance(next, avatar, now);
        let next = match self.state {
            IdleState::FrameA if now - self.start >= Self::FRAME_MS => Some((IdleState::FrameB, 2)),
            _ => None,
        };
        self.advance(next, avatar, now);
        let next = match self.state {
            IdleState::FrameB if now - self.start >= Self::FRAME_MS => Some((IdleState::FrameA, 1)),
            _ => None,
        };
        self.advance(next, avatar, now);
        match self.asset {
            Some(asset) => {
                s.asset = Some(asset);
                s.alpha = 255.0;
                s.visible = true;
            }
            None => s.visible = false,
        }
        false
    }

    fn advance(&mut self, next: Option<(IdleState, usize)>, avatar: Avatar, now: f64) {
        if let Some((state, frame)) = next {
            self.state = state;
            self.start = now;
            self.asset = Some(Self::frame(avatar, frame));
        }
    }

    fn update(&mut self, s: &mut Sprite, avatar: Avatar) {
        let asset = Self::frame(avatar, if self.state == IdleState::FrameA { 1 } else { 2 });
        self.asset = Some(asset);
        let right = Self::facing_right(avatar);
        let (x, y) = match (avatar.small(), right) {
            (true, true) => (10.0, -38.0),
            (true, false) => (-16.0, -38.0),
            (false, true) => (22.0, -70.0),
            (false, false) => (-30.0, -70.0),
        };
        let unit = avatar.unit();
        s.asset = Some(asset);
        s.x = x;
        s.y = y + avatar.lift(unit - 0.3 * unit);
        s.depth = BUBBLE_DEPTH;
        s.alpha = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeartState {
    Delay,
    FadeIn,
    Float,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Heart {
    start: f64,
    state: HeartState,
    delta: f64,
    offset_y: f64,
    scale: i32,
    asset: Option<&'static str>,
}

impl Heart {
    const DELAY_MS: f64 = 300.0;

    fn new(now: f64) -> Self {
        Self { start: now, state: HeartState::Delay, delta: 0.0, offset_y: 0.0, scale: 64, asset: None }
    }

    fn animate(&mut self, s: &mut Sprite, now: f64) -> bool {
        if let Some(asset) = self.asset {
            s.asset = Some(asset);
        }
        match self.state {
            HeartState::Delay => {
                if now - self.start < Self::DELAY_MS {
                    return false;
                }
                self.state = HeartState::FadeIn;
                s.alpha = 0.0;
                s.visible = true;
                self.delta = 0.0;
                true
            }
            HeartState::FadeIn => {
                self.delta += 0.1;
                s.y = self.offset_y;
                s.alpha = self.delta.powf(0.9) * 255.0;
                if self.delta >= 1.0 {
                    self.delta = 0.0;
                    s.alpha = 255.0;
                    self.state = HeartState::Float;
                }
                true
            }
            HeartState::Float => {
                let eased = self.delta.powf(0.9);
                self.delta += 0.05;
                let rise = if self.scale < SMALL_LIMIT { -30.0 } else { -40.0 };
                s.y = self.offset_y + if self.delta < 1.0 { eased } else { 1.0 } * rise;
                s.alpha = (1.0 - eased) * 255.0;
                if s.alpha <= 0.0 {
                    s.visible = false;
                    self.state = HeartState::Complete;
                }
                true
            }
            HeartState::Complete => false,
        }
    }

    fn update(&mut self, s: &mut Sprite, avatar: Avatar, now: f64) {
        self.scale = avatar.scale;
        self.asset = Some(avatar.pick(BLOW_KISS));
        let side = match avatar.angle {
            90 | 270 => 0,
            135 | 180 | 225 => 1,
            _ => -1,
        };
        let x = match (avatar.small(), side) {
            (true, 0) => 0.0,
            (true, 1) => 6.0,
            (true, _) => -6.0,
            (false, 0) => -3.0,
            (false, 1) => 22.0,
            (false, _) => -30.0,
        };
        self.offset_y = if avatar.small() { -38.0 } else { -70.0 } + avatar.lift(avatar.unit());
        s.asset = self.asset;
        s.x = x;
        s.y = self.offset_y;
        s.depth = BUBBLE_DEPTH;
        s.alpha = 0.0;
        let delta = self.delta;
        self.animate(s, now);
        self.delta = delta;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct NumberBubble {
    number: i32,
    scale: i32,
    asset: Option<&'static str>,
    fade: i8,
    moving: bool,
    counter: u32,
}

impl NumberBubble {
    fn new(number: i32) -> Self {
        Self { number, scale: 64, asset: None, fade: 0, moving: false, counter: 0 }
    }

    fn asset(number: i32, avatar: Avatar) -> Option<&'static str> {
        let index = usize::try_from(number).ok()?.checked_sub(1)?;
        NUMBERS.get(index).map(|n| avatar.pick(*n))
    }

    fn update(&mut self, s: &mut Sprite, avatar: Avatar) {
        self.scale = avatar.scale;
        if self.number > 0 {
            let (x, y) = if avatar.small() { (-6.0, -52.0) } else { (-8.0, -105.0) };
            self.asset = Self::asset(self.number, avatar);
            match self.asset {
                Some(asset) => {
                    s.visible = true;
                    s.asset = Some(asset);
                    s.x = x;
                    s.y = y + avatar.lift(avatar.unit());
                    s.depth = NUMBER_DEPTH;
                    self.fade = 1;
                    self.moving = true;
                    self.counter = 0;
                    s.alpha = 0.0;
                }
                None => s.visible = false,
            }
            return;
        }
        if s.visible {
            self.fade = -1;
        }
    }

    fn animate(&mut self, s: &mut Sprite) -> bool {
        if let Some(asset) = self.asset {
            s.asset = Some(asset);
        }
        let small = self.scale < SMALL_LIMIT;
        let mut alpha = s.alpha;
        let mut moved = false;
        if self.moving {
            self.counter += 1;
            if self.counter < 10 {
                return false;
            }
            if self.fade < 0 {
                s.y -= if small { 2.0 } else { 4.0 };
            } else if self.counter.is_multiple_of(if small { 8 } else { 4 }) {
                s.y -= 1.0;
                moved = true;
            }
        }
        match self.fade {
            1.. => {
                if alpha < 255.0 {
                    alpha += 32.0;
                }
                if alpha >= 255.0 {
                    alpha = 255.0;
                    self.fade = 0;
                }
                s.alpha = alpha;
                true
            }
            ..0 => {
                if alpha >= 0.0 {
                    alpha -= 32.0;
                }
                if alpha <= 0.0 {
                    self.fade = 0;
                    self.moving = false;
                    alpha = 0.0;
                    s.visible = false;
                }
                s.alpha = alpha;
                true
            }
            0 => moved,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ExpressionAddition {
    Plain,
    Heart(Heart, Sprite),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Additions {
    idle: Option<(IdleZ, Sprite)>,
    typing: Option<Sprite>,
    muted: Option<Sprite>,
    guide: Option<(GuideStatus, Sprite)>,
    number: Option<(NumberBubble, Sprite)>,
    expression: Option<ExpressionAddition>,
    key: Option<u64>,
    last_tick: f64,
}

impl Default for Additions {
    fn default() -> Self {
        Self { idle: None, typing: None, muted: None, guide: None, number: None, expression: None, key: None, last_tick: -1000.0 }
    }
}

impl Additions {
    pub fn frame(&mut self, model: Model, key: u64, avatar: Avatar, now: f64) {
        if self.key != Some(key) {
            self.key = Some(key);
            self.sync(model, now);
            self.update(avatar, now);
        }
        if self.tick(now) {
            self.animate(avatar, now);
        }
    }

    fn tick(&mut self, now: f64) -> bool {
        if now < self.last_tick + TICK_MS {
            return false;
        }
        self.last_tick += TICK_MS;
        if self.last_tick + TICK_MS < now {
            self.last_tick = now - TICK_MS;
        }
        true
    }

    fn sync(&mut self, model: Model, now: f64) {
        if !model.sleeping {
            self.idle = None;
        } else if self.idle.is_none() {
            self.idle = Some((IdleZ::new(now), Sprite::default()));
        }
        if model.muted {
            self.muted.get_or_insert_with(Sprite::default);
            self.typing = None;
        } else {
            self.muted = None;
            if !model.typing {
                self.typing = None;
            } else if self.typing.is_none() {
                self.typing = Some(Sprite::default());
            }
        }
        self.guide = (model.guide != GuideStatus::None).then(|| (model.guide, Sprite::default()));
        if model.number <= 0 {
            self.number = None;
        } else if self.number.is_none() {
            self.number = Some((NumberBubble::new(model.number), Sprite::default()));
        }
        if model.expression <= 0 {
            self.expression = None;
        } else if self.expression.is_none() {
            self.expression = Some(if model.expression == BLOW {
                ExpressionAddition::Heart(Heart::new(now), Sprite::default())
            } else {
                ExpressionAddition::Plain
            });
        }
    }

    fn update(&mut self, avatar: Avatar, now: f64) {
        if let Some((idle, s)) = &mut self.idle {
            idle.update(s, avatar);
        }
        if let Some(s) = &mut self.typing {
            typing_update(s, avatar);
        }
        if let Some(s) = &mut self.muted {
            muted_update(s, avatar);
        }
        if let Some((status, s)) = &mut self.guide {
            guide_update(s, avatar, *status);
        }
        if let Some((number, s)) = &mut self.number {
            number.update(s, avatar);
        }
        if let Some(ExpressionAddition::Heart(heart, s)) = &mut self.expression {
            heart.update(s, avatar, now);
        }
    }

    fn animate(&mut self, avatar: Avatar, now: f64) {
        if let Some((idle, s)) = &mut self.idle {
            idle.animate(s, avatar, now);
        }
        if let Some((number, s)) = &mut self.number {
            number.animate(s);
        }
        if let Some(ExpressionAddition::Heart(heart, s)) = &mut self.expression {
            heart.animate(s, now);
        }
    }

    pub fn sprites(&self) -> impl Iterator<Item = &Sprite> {
        let idle = self.idle.as_ref().map(|(_, s)| s);
        let guide = self.guide.as_ref().map(|(_, s)| s);
        let number = self.number.as_ref().map(|(_, s)| s);
        let heart = match &self.expression {
            Some(ExpressionAddition::Heart(_, s)) => Some(s),
            _ => None,
        };
        idle.into_iter().chain(self.typing.as_ref()).chain(heart).chain(number).chain(self.muted.as_ref()).chain(guide)
    }
}

pub struct AdditionPainter<'a> {
    pub assets: &'a mut AssetStore,
    pub library: &'a Bundle,
    pub painter: &'a mut Painter,
}

fn snap(value: f64) -> f32 {
    (value + 0.5).floor() as f32
}

impl AdditionPainter<'_> {
    pub fn paint(&mut self, additions: &Additions, at: [f32; 2], depth: f64) {
        for s in additions.sprites() {
            let Some(asset) = s.asset.filter(|_| s.visible && s.alpha > 0.0) else { continue };
            let library = self.library;
            let Some(tex) = self.assets.image(asset, || library.url(asset)) else { continue };
            let alpha = s.alpha.clamp(0.0, 255.0) as u8;
            let quad = Quad::sprite(tex, snap(at[0] as f64 + s.x), snap(at[1] as f64 + s.y), false).tint(0xFFFFFF, alpha);
            self.painter.push(depth + s.depth, quad);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LARGE: Avatar = Avatar { posture: Posture::Other, angle: 135, scale: 64 };

    fn run(additions: &mut Additions, model: Model, key: u64, from: f64, to: f64) {
        let mut now = from;
        while now <= to {
            additions.frame(model, key, LARGE, now);
            now += 16.0;
        }
    }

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
    fn idle_z_waits_then_alternates_its_frames_by_facing() {
        let mut a = Additions::default();
        let model = Model { sleeping: true, ..Model::default() };
        run(&mut a, model, 1, 0.0, 100.0);
        let s = *a.sprites().next().unwrap();
        assert_eq!((s.asset, s.x, s.y, s.alpha), (Some("user_idle_right_2_png"), 22.0, -70.0, 255.0));
        run(&mut a, model, 1, 112.0, 2100.0);
        assert_eq!(a.sprites().next().unwrap().asset, Some("user_idle_right_1_png"));
        run(&mut a, model, 1, 2116.0, 4120.0);
        assert_eq!(a.sprites().next().unwrap().asset, Some("user_idle_right_2_png"));
        let left = Avatar { angle: 45, ..LARGE };
        a.frame(model, 2, left, 4200.0);
        assert_eq!(a.sprites().next().unwrap().x, -30.0);
    }

    #[test]
    fn heart_fades_in_and_floats_away() {
        let mut a = Additions::default();
        let model = Model { expression: BLOW, ..Model::default() };
        run(&mut a, model, 1, 0.0, 290.0);
        assert_eq!(a.sprites().next().unwrap().alpha, 0.0);
        let mut peak = 0.0f64;
        let mut highest = 0.0f64;
        let mut now = 300.0;
        while now < 2200.0 {
            a.frame(model, 1, LARGE, now);
            let s = *a.sprites().next().unwrap();
            peak = peak.max(s.alpha);
            highest = highest.min(s.y);
            now += 16.0;
        }
        let s = *a.sprites().next().unwrap();
        assert_eq!((peak, s.x, s.visible), (255.0, 22.0, false));
        assert!(highest < -100.0);
    }

    #[test]
    fn number_appears_after_ten_ticks_and_rises() {
        let mut a = Additions::default();
        let model = Model { number: 3, ..Model::default() };
        a.frame(model, 1, LARGE, 0.0);
        let s = *a.sprites().next().unwrap();
        assert_eq!((s.asset, s.x, s.y, s.alpha), (Some("number_3_png"), -8.0, -105.0, 0.0));
        let mut b = a;
        for tick in 1..=8 {
            b.frame(model, 1, LARGE, tick as f64 * TICK_MS);
        }
        assert_eq!(b.sprites().next().unwrap().alpha, 0.0);
        b.frame(model, 1, LARGE, 9.0 * TICK_MS);
        assert_eq!(b.sprites().next().unwrap().alpha, 32.0);
        for tick in 10..=20 {
            b.frame(model, 1, LARGE, tick as f64 * TICK_MS);
        }
        let s = *b.sprites().next().unwrap();
        assert_eq!((s.alpha, s.y), (255.0, -108.0));
        a.frame(Model::default(), 2, LARGE, 30.0 * TICK_MS);
        assert_eq!(a.sprites().count(), 0);
        assert_eq!(NumberBubble::asset(6, LARGE), None);
    }

    #[test]
    fn guide_bubbles_follow_the_status() {
        let mut a = Additions::default();
        a.frame(Model { guide: GuideStatus::Requester, ..Model::default() }, 1, LARGE, 0.0);
        let s = *a.sprites().next().unwrap();
        assert_eq!((s.asset, s.x, s.y), (Some("user_guide_requester_bubble_png"), -19.0, -120.0));
    }
}
