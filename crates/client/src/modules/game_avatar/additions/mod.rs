mod bubbles;
mod heart;
mod idle;
mod number;
mod painting;

use self::bubbles::{guide_update, muted_update, typing_update};
use self::heart::Heart;
use self::idle::IdleZ;
use self::number::NumberBubble;
use super::actions::GuideStatus;

pub use self::painting::AdditionPainter;

const TICK_MS: f64 = 41.0;
const SMALL_LIMIT: i32 = 48;
const BLOW: i32 = 2;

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

    pub(super) fn update(&mut self, avatar: Avatar, now: f64) {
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

    pub(super) fn animate(&mut self, avatar: Avatar, now: f64) {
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

#[cfg(test)]
mod fixture {
    use super::{Additions, Avatar, Model, Posture};

    pub const LARGE: Avatar = Avatar { posture: Posture::Other, angle: 135, scale: 64 };

    pub fn run(additions: &mut Additions, model: Model, key: u64, from: f64, to: f64) {
        let mut now = from;
        while now <= to {
            additions.frame(model, key, LARGE, now);
            now += 16.0;
        }
    }
}
