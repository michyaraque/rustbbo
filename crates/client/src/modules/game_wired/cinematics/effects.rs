use std::f64::consts::PI;

use proto::messages::CinematicFx;
use ui::animation::Tween;
use ui::animation::easing::Easing;

const FADE_MS: f64 = 200.0;
const MIN_DURATION_MS: i32 = 1000;
const CLEAR: i32 = 8;
const CLEAR_MS: f64 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    Damage,
    Poison,
    Dizzy,
    Flash,
    Heal,
    Shock,
    LowHealth,
    Blur,
}

impl EffectKind {
    fn from_code(code: i32) -> Option<Self> {
        Some(match code {
            0 => Self::Damage,
            1 => Self::Poison,
            2 => Self::Dizzy,
            3 => Self::Flash,
            4 => Self::Heal,
            5 => Self::Shock,
            6 => Self::LowHealth,
            9 => Self::Blur,
            _ => return None,
        })
    }

    fn needs_camera(self) -> bool {
        matches!(self, Self::Dizzy | Self::Flash | Self::Blur)
    }

    fn may_stay(self) -> bool {
        matches!(self, Self::Poison | Self::Dizzy | Self::LowHealth | Self::Blur)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effect {
    pub kind: EffectKind,
    pub elapsed_ms: f64,
    shake: bool,
    duration_ms: f64,
    phase_ms: f64,
    fade_ms: f64,
    strength: f64,
    opacity: f64,
    fade: Tween,
}

impl Effect {
    fn new(kind: EffectKind) -> Self {
        Self {
            kind,
            elapsed_ms: 0.0,
            shake: false,
            duration_ms: 0.0,
            phase_ms: 0.0,
            fade_ms: 0.0,
            strength: 0.0,
            opacity: 0.0,
            fade: Tween::new(0.0, 0.0, 0.0),
        }
    }

    pub fn intensity(&self) -> f64 {
        self.opacity * self.strength
    }

    fn fade_to(&mut self, strength: f64, duration_ms: f64) {
        self.strength *= self.opacity;
        self.opacity = 1.0;
        self.duration_ms = duration_ms;
        self.phase_ms = 0.0;
        self.fade_ms = match (strength > 0.0, self.kind) {
            (false, _) => duration_ms.max(FADE_MS),
            (true, EffectKind::Heal) => duration_ms / 2.0,
            (true, _) if duration_ms == 0.0 => FADE_MS,
            (true, _) => FADE_MS.min(duration_ms / 2.0),
        };
        self.fade = Tween::new(self.strength, strength, self.fade_ms).with_easing(Easing::Linear);
    }

    fn advance(&mut self, dt_ms: f64) -> bool {
        self.elapsed_ms += dt_ms;
        self.phase_ms += dt_ms;
        let ending = self.fade.target() == 0.0;
        let (strength, faded) = self.fade.advance(dt_ms);
        self.strength = strength;
        if ending {
            return !faded;
        }
        let timed = self.duration_ms > 0.0;
        if timed && self.phase_ms >= self.duration_ms {
            return false;
        }
        let progress = if timed { self.phase_ms / self.duration_ms } else { 0.0 };
        self.opacity = match self.kind {
            EffectKind::Damage | EffectKind::Flash | EffectKind::Shock => {
                let held = ((self.phase_ms - self.fade_ms) / (self.duration_ms - self.fade_ms)).max(0.0);
                (1.0 - held).powi(2)
            }
            EffectKind::Heal if progress < 0.5 => 1.0,
            EffectKind::Heal => (progress * PI).sin(),
            _ if timed => ((self.duration_ms - self.phase_ms) / FADE_MS).min(1.0),
            _ => 1.0,
        };
        true
    }

    fn shake(&self, room_scale: f64) -> [f64; 2] {
        let t = self.elapsed_ms;
        match self.kind {
            EffectKind::Dizzy => {
                let reach = self.intensity() * room_scale;
                [(t * 0.0018).sin() * 36.0 * reach, (t * 0.0024).sin() * 18.0 * reach]
            }
            EffectKind::Shock if self.shake => {
                let reach = 12.0 * self.intensity();
                [(t * 0.13).sin() * reach, (t * 0.17).sin() * reach]
            }
            _ => [0.0, 0.0],
        }
    }
}

#[derive(Debug, Default)]
pub struct Effects(Vec<Effect>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Camera {
    Directed,
    Free,
}

impl Effects {
    pub fn iter(&self) -> impl Iterator<Item = &Effect> {
        self.0.iter()
    }

    #[cfg(test)]
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.fade_out(CLEAR_MS);
    }

    fn fade_out(&mut self, duration_ms: f64) {
        for effect in &mut self.0 {
            effect.fade_to(0.0, duration_ms);
        }
    }

    pub fn apply(&mut self, fx: &CinematicFx, camera: Camera) {
        if fx.kind == CLEAR {
            return self.fade_out(f64::from(fx.duration_ms.max(MIN_DURATION_MS)));
        }
        let Some(kind) = EffectKind::from_code(fx.kind).filter(|k| camera == Camera::Directed || !k.needs_camera()) else { return };
        let stays = fx.duration_ms == 0 && kind.may_stay();
        let duration_ms = if stays { 0.0 } else { f64::from(fx.duration_ms.max(MIN_DURATION_MS)) };
        let strength = f64::from(fx.strength_percent) / 100.0;
        if let Some(effect) = self.0.iter_mut().find(|e| e.kind == kind) {
            if strength > 0.0 {
                effect.shake = fx.shake;
            }
            effect.fade_to(strength, duration_ms);
        } else if strength != 0.0 {
            let mut effect = Effect { shake: fx.shake, ..Effect::new(kind) };
            effect.fade_to(strength, duration_ms);
            self.0.push(effect);
        }
    }

    pub fn advance(&mut self, dt_ms: f64, camera: Camera, room_scale: f64) -> [f64; 2] {
        self.0.retain_mut(|e| (camera == Camera::Directed || !e.kind.needs_camera()) && e.advance(dt_ms));
        self.0.iter().map(|e| e.shake(room_scale)).fold([0.0, 0.0], |[x, y], [dx, dy]| [x + dx, y + dy])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(kind: i32, duration_ms: i32, strength_percent: i32) -> CinematicFx {
        CinematicFx { kind, duration_ms, strength_percent, shake: true }
    }

    fn intensities(effects: &Effects) -> Vec<f64> {
        effects.iter().map(|e| (e.intensity() * 1000.0).round() / 1000.0).collect()
    }

    #[test]
    fn damage_fades_in_and_dies_out_by_its_square() {
        let mut effects = Effects::default();
        effects.apply(&fx(0, 10, 100), Camera::Free);
        effects.advance(100.0, Camera::Free, 1.0);
        assert_eq!(intensities(&effects), [0.5]);
        effects.advance(500.0, Camera::Free, 1.0);
        assert_eq!(intensities(&effects), [0.25]);
        effects.advance(400.0, Camera::Free, 1.0);
        assert!(effects.is_empty());
    }

    #[test]
    fn staying_effects_last_until_they_are_cleared() {
        let mut effects = Effects::default();
        effects.apply(&fx(1, 0, 50), Camera::Free);
        effects.advance(90_000.0, Camera::Free, 1.0);
        assert_eq!(intensities(&effects), [0.5]);
        effects.apply(&fx(CLEAR, 0, 0), Camera::Free);
        effects.advance(500.0, Camera::Free, 1.0);
        assert_eq!(intensities(&effects), [0.25]);
        effects.advance(500.0, Camera::Free, 1.0);
        assert!(effects.is_empty());
    }

    #[test]
    fn camera_effects_need_the_directed_camera() {
        let mut effects = Effects::default();
        effects.apply(&fx(9, 0, 50), Camera::Free);
        assert!(effects.is_empty());
        effects.apply(&fx(2, 0, 100), Camera::Directed);
        let shake = effects.advance(400.0, Camera::Directed, 2.0);
        assert!(shake[0] > 0.0 && shake[1] > 0.0);
        effects.advance(1.0, Camera::Free, 2.0);
        assert!(effects.is_empty());
    }
}
