use avatar::compose::{Composer, Scale};
use avatar::figure::{FigureEntry, parse_figure};
use render::Quad;
use room::wired_effect::Look as WiredLook;

use super::chooser_highlight::ChooserHighlight;
use super::preview::PreviewStage;
use crate::engine::assets::AssetStore;
use crate::engine::compose::Compositions;
use crate::host::Boot;
use crate::imaging::effect_library::EffectLibrary;
use crate::imaging::still::Outcome;
use crate::modules::game_avatar::render::{AvatarPainter, PLACEHOLDER_FIGURE, Painting};
use crate::modules::game_avatar::{SpriteBounds, Unit};
use crate::wired::effects::GlowScratch;

pub const NOTHING_SEEN: [i32; 4] = [-1, -1, 1, 1];

#[derive(Default)]
pub struct AvatarStage {
    composer: Composer,
    effects: EffectLibrary,
    placeholder: Vec<FigureEntry>,
    glow: GlowScratch,
    image: Vec<Quad>,
}

fn extent(at: [f32; 2], body: Option<SpriteBounds>, unit: &Unit) -> [i32; 4] {
    let effects = unit.look.effects.iter().map(|image| SpriteBounds {
        left: image.x,
        top: image.y,
        right: image.x + i32::from(image.tex.w),
        bottom: image.y + i32::from(image.tex.h),
    });
    let (x, y) = (at[0] as i32, at[1] as i32);
    effects.chain(body).reduce(SpriteBounds::union).map_or(NOTHING_SEEN, |b| [x + b.left, y + b.top, x + b.right, y + b.bottom])
}

impl AvatarStage {
    pub fn load_effect(&mut self, boot: &Boot, assets: &mut AssetStore, effect: u32) -> bool {
        effect == 0 || self.effects.load(&boot.content.avatar, &boot.gamedata, assets, effect)
    }

    pub fn portray(&mut self, boot: &Boot, stage: PreviewStage, compositions: &mut Compositions, unit: &mut Unit, now_ms: f64) -> [i32; 4] {
        let Some((x, y, depth)) = stage.view.screen(unit.motion.position()) else { return NOTHING_SEEN };
        if self.placeholder.is_empty() {
            self.placeholder = parse_figure(PLACEHOLDER_FIGURE);
        }
        let at = [x.round() as f32, y.round() as f32];
        let content = &boot.content.avatar;
        let body = AvatarPainter {
            painting: Painting {
                content,
                effects: self.effects.effects(content),
                gamedata: &boot.gamedata,
                assets: stage.assets,
                placeholder: &self.placeholder,
            },
            painter: stage.painter,
            scale: Scale::Large,
            compositions,
            glow: &mut self.glow,
            image: &mut self.image,
            wired: WiredLook { click_through: true, ..WiredLook::default() },
            holder: false,
            lift: 0.0,
            chooser: ChooserHighlight::default(),
        }
        .paint(&mut self.composer, unit, at, depth, now_ms);
        extent(at, body, unit)
    }

    pub fn is_dressed(unit: &Unit) -> Outcome {
        if unit.look.composed.tint.is_some() { Outcome::Composing } else { Outcome::when_loaded(!unit.look.is_waiting()) }
    }
}
