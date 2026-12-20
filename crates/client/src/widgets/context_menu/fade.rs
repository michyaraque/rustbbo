use ui::animation::DelayedFade;

const FADE_DELAY_MS: f64 = 3000.0;
const FADE_MS: f64 = 500.0;

pub fn context_fade(now_ms: f64, fades: bool) -> DelayedFade {
    DelayedFade::new(now_ms, FADE_DELAY_MS, FADE_MS, fades)
}
