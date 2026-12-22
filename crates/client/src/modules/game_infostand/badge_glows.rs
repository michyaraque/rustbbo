use render::{DrawList, Quad};
use ui::window::Window;

use super::user_view::BADGE_SLOTS;
use crate::modules::game_infostand::badge_glow::{BadgeGlow, GlowImage, Phase};
use crate::host::State;

pub const NODES: [&str; BADGE_SLOTS] = ["badge_0", "badge_1", "badge_2", "badge_3", "badge_4"];
const ASSET: &str = "asset_uri";

struct Glowing {
    glow: BadgeGlow,
    url: String,
}

#[derive(Default)]
pub struct BadgeGlows {
    slots: [Option<Glowing>; BADGE_SLOTS],
    quads: [Vec<Quad>; BADGE_SLOTS],
}

impl BadgeGlows {
    pub fn play(&mut self, slot: usize, color: u32, url: String, now_ms: f64) {
        if let Some(s) = self.slots.get_mut(slot) {
            *s = Some(Glowing { glow: BadgeGlow::new(color, now_ms), url });
        }
    }

    pub fn clear(&mut self) {
        self.slots = Default::default();
        self.quads.iter_mut().for_each(Vec::clear);
    }

    pub fn active(&self) -> bool {
        self.slots.iter().any(Option::is_some)
    }

    pub fn quads(&self, slot: usize) -> &[Quad] {
        &self.quads[slot]
    }

    pub fn update(&mut self, window: &mut Window, state: &mut State, list: &mut DrawList, now_ms: f64) {
        for (slot, name) in NODES.iter().enumerate() {
            self.quads[slot].clear();
            let mut finished = None;
            if let Some(g) = self.slots[slot].as_mut() {
                let tex = state.assets.peek_image(&g.url);
                match g.glow.phase(now_ms, tex.is_some()) {
                    Phase::Pending => {}
                    Phase::Done => finished = self.slots[slot].take().map(|g| g.url),
                    Phase::Strength(count, strength) => {
                        if let (Some(tex), Some(node)) = (tex, window.root.find(name)) {
                            let image = GlowImage { badge: &g.url, tex, node };
                            g.glow.quads(image, (count, strength), &mut state.compositions, list, &mut self.quads[slot]);
                        }
                    }
                }
            }
            let glowing = !self.quads[slot].is_empty();
            let Some(node) = window.root.find(name) else { continue };
            if node.var(ASSET).is_some() != glowing {
                continue;
            }
            if glowing {
                window.amend(&[name], |node| node.vars.remove(ASSET));
            } else if let Some(url) = finished.or_else(|| self.slots[slot].as_ref().map(|g| g.url.clone())) {
                window.amend(&[name], |node| node.vars.insert(ASSET.into(), url.into()));
            }
        }
    }
}
