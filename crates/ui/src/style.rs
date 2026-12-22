use crate::skin::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DynamicStyle {
    LiftedHover,
    BrightnessAndShadowUnder,
    BrightnessAndShadowUnderGentle,
    Button,
    RewardTrackItem,
}

const NAMES: [(DynamicStyle, &str); 5] = [
    (DynamicStyle::LiftedHover, "lifted_hover"),
    (DynamicStyle::BrightnessAndShadowUnder, "brightness_and_shadow_under"),
    (DynamicStyle::BrightnessAndShadowUnderGentle, "brightness_and_shadow_under_gentle"),
    (DynamicStyle::Button, "button"),
    (DynamicStyle::RewardTrackItem, "reward_track_item"),
];

impl DynamicStyle {
    pub fn parse(name: &str) -> Option<Self> {
        NAMES.iter().find(|(_, n)| *n == name).map(|(style, _)| *style)
    }

    pub fn name(self) -> &'static str {
        NAMES.iter().find(|(style, _)| *style == self).map_or("", |(_, n)| n)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Owner,
    Icon,
    Background,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Etching {
    pub argb: u32,
    pub dx: i32,
    pub dy: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effect {
    pub dx: i32,
    pub dy: i32,
    pub mul: [f32; 4],
    pub add: [u8; 3],
    pub etching: Option<Etching>,
}

impl Default for Effect {
    fn default() -> Self {
        Self { dx: 0, dy: 0, mul: [1.0; 4], add: [0; 3], etching: None }
    }
}

const fn etch(argb: u32, dx: i32, dy: i32) -> Option<Etching> {
    Some(Etching { argb, dx, dy })
}

impl Effect {
    const NONE: Effect = Effect { dx: 0, dy: 0, mul: [1.0; 4], add: [0; 3], etching: None };

    pub fn of(style: DynamicStyle, role: Role, state: State) -> Effect {
        use DynamicStyle::*;
        use Role::*;
        use State::*;
        let n = Self::NONE;
        match (style, role, state) {
            (_, Owner, Disabled) => Effect { mul: [1.0, 1.0, 1.0, 0.5], ..n },
            (LiftedHover, Owner, Hovering) => Effect { dx: -1, dy: -1, ..n },
            (LiftedHover, Owner, Pressed) => Effect { dx: 1, mul: [1.0, 0.7, 0.7, 0.7], ..n },
            (LiftedHover, Icon, Hovering) => Effect { etching: etch(0x8000_0000, 2, 2), ..n },
            (LiftedHover, Icon, Pressed) => Effect { etching: etch(0x4800_0000, -1, -1), ..n },
            (LiftedHover, Icon, _) => Effect { etching: etch(0x4800_0000, 1, 1), ..n },
            (BrightnessAndShadowUnder, Icon | Background, Hovering) => Effect { add: [77; 3], ..n },
            (BrightnessAndShadowUnder, Icon, Pressed) => {
                Effect { dy: 1, mul: [0.7, 0.7, 0.7, 1.0], etching: etch(0x8000_0000, 0, -1), ..n }
            }
            (BrightnessAndShadowUnder, Icon, _) => Effect { etching: etch(0x4800_0000, 0, 1), ..n },
            (BrightnessAndShadowUnder, Background, Pressed) => Effect { mul: [0.9, 0.9, 0.9, 1.0], ..n },
            (BrightnessAndShadowUnder, Background, Disabled) => Effect { mul: [0.5, 0.5, 0.5, 0.7], ..n },
            (BrightnessAndShadowUnderGentle, Icon, Hovering) => {
                Effect { mul: [1.1, 1.1, 1.1, 1.0], add: [30; 3], etching: etch(0x4800_0000, 0, 1), ..n }
            }
            (BrightnessAndShadowUnderGentle, Icon, Pressed) => {
                Effect { dy: 1, mul: [0.8, 0.8, 0.8, 1.0], etching: etch(0x8000_0000, 0, -1), ..n }
            }
            (BrightnessAndShadowUnderGentle, Icon, _) => Effect { etching: etch(0x4800_0000, 0, 1), ..n },
            (Button, Icon, Hovering) => Effect { add: [15; 3], ..n },
            (Button, Icon, Pressed) => Effect { dy: 1, mul: [0.8, 0.8, 0.8, 1.0], ..n },
            (RewardTrackItem, Icon, Hovering) => Effect { mul: [1.1, 1.1, 1.1, 1.0], add: [15; 3], etching: etch(0x4800_0000, 0, 1), ..n },
            (RewardTrackItem, Icon, Pressed) => Effect { dy: 1, mul: [0.8, 0.8, 0.8, 1.0], etching: etch(0x8000_0000, 0, -1), ..n },
            (RewardTrackItem, Icon, Disabled) => Effect { mul: [0.75, 0.75, 0.75, 0.8], ..n },
            (RewardTrackItem, Icon, _) => Effect { etching: etch(0x4800_0000, 0, 1), ..n },
            _ => n,
        }
    }

    pub fn then(self, inner: Effect) -> Effect {
        Effect {
            dx: self.dx + inner.dx,
            dy: self.dy + inner.dy,
            mul: std::array::from_fn(|i| self.mul[i] * inner.mul[i]),
            add: std::array::from_fn(|i| self.add[i].saturating_add(inner.add[i])),
            etching: inner.etching.or(self.etching),
        }
    }

    pub fn fade(self, alpha: f32) -> Effect {
        let mut e = self;
        e.mul[3] *= alpha;
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifted_hover_raises_owner_and_deepens_icon_shadow() {
        let owner = Effect::of(DynamicStyle::LiftedHover, Role::Owner, State::Hovering);
        let icon = Effect::of(DynamicStyle::LiftedHover, Role::Icon, State::Hovering);
        let combined = owner.then(icon);
        assert_eq!((combined.dx, combined.dy), (-1, -1));
        assert_eq!(combined.etching, Some(Etching { argb: 0x8000_0000, dx: 2, dy: 2 }));
        assert_eq!(Effect::of(DynamicStyle::LiftedHover, Role::Icon, State::Default).etching.unwrap().dx, 1);
    }
}
