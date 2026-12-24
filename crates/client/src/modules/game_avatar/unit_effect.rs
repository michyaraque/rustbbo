const EFFECT_SPLASH: u32 = 28;
const EFFECT_SWIM: u32 = 29;
const EFFECT_SPLASH_DARK: u32 = 184;
const EFFECT_SWIM_DARK: u32 = 185;
const EFFECT_SPLASH_MS: f64 = 500.0;
pub(super) const EFFECT_RIDE: u32 = 77;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UnitEffect {
    pub id: u32,
    pub since_ms: f64,
    pending: Option<(u32, f64)>,
}

impl UnitEffect {
    pub fn worn(id: u32, since_ms: f64) -> Self {
        Self { id, since_ms, pending: None }
    }

    fn set(&mut self, id: u32, now_ms: f64) {
        if self.id != id {
            self.id = id;
            self.since_ms = now_ms;
        }
    }

    pub fn update(&mut self, effect: u32, delay_ms: u32, now_ms: f64) {
        let splash = now_ms + EFFECT_SPLASH_MS;
        let shown = match effect {
            EFFECT_SPLASH => {
                self.pending = Some((EFFECT_SWIM, splash));
                effect
            }
            EFFECT_SPLASH_DARK => {
                self.pending = Some((EFFECT_SWIM_DARK, splash));
                effect
            }
            _ if self.id == EFFECT_SWIM => {
                self.pending = Some((effect, splash));
                EFFECT_SPLASH
            }
            _ if self.id == EFFECT_SWIM_DARK => {
                self.pending = Some((effect, splash));
                EFFECT_SPLASH_DARK
            }
            _ if delay_ms == 0 => {
                self.pending = None;
                effect
            }
            _ => {
                self.pending = Some((effect, now_ms + delay_ms as f64));
                return;
            }
        };
        self.set(shown, now_ms);
    }

    pub fn tick(&mut self, now_ms: f64) {
        if let Some((effect, at)) = self.pending
            && now_ms > at
        {
            self.pending = None;
            self.set(effect, now_ms);
        }
    }
}
