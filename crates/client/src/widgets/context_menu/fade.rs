use ui::animation::{DelayedFade, Fading};

const FADE_DELAY_MS: f64 = 3000.0;
const FADE_MS: f64 = 500.0;

pub fn context_fade(now_ms: f64, fading: Fading) -> DelayedFade {
    DelayedFade::new(now_ms, FADE_DELAY_MS, FADE_MS, fading)
}
