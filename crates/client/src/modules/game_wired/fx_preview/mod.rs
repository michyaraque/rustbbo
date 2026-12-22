mod layout;
mod player;
mod status;

pub use self::layout::slot;
pub use self::player::{Player, Tick};

use proto::crypto::{OsRandom, Random};
use proto::messages::VariableFxConfig;

use self::status::PreviewStatus;
use super::variable_fx::model::StatusData;

pub const WIDTH: i32 = 280;
pub const HEIGHT: i32 = 96;
const ZOOM: i32 = 2;

fn random() -> f64 {
    let mut raw = [0; 8];
    OsRandom.fill(&mut raw);
    (u64::from_le_bytes(raw) >> 11) as f64 / (1_u64 << 53) as f64
}

#[derive(Debug, Clone, Default)]
pub struct Scene {
    config: VariableFxConfig,
    status: StatusData,
    refreshes: u32,
    updates: u32,
}

#[derive(Debug, Clone)]
pub struct FxPreview {
    status: PreviewStatus,
    scene: Option<Scene>,
    pub zoom: i32,
}

impl Default for FxPreview {
    fn default() -> Self {
        Self { status: PreviewStatus::default(), scene: None, zoom: 1 }
    }
}

impl FxPreview {
    pub fn refresh(&mut self, config: VariableFxConfig) {
        let refreshes = self.scene.as_ref().map_or(0, |s| s.refreshes) + 1;
        let status = self.status.data(&config);
        self.scene = Some(Scene { config, status, refreshes, updates: 0 });
    }

    pub fn randomize(&mut self, config: &VariableFxConfig) {
        self.status.randomize(config, &mut random);
        let status = self.status.data(config);
        if let Some(scene) = self.scene.as_mut() {
            scene.status = status;
            scene.updates += 1;
        }
    }

    #[cfg(test)]
    pub fn config(&self) -> Option<&VariableFxConfig> {
        self.scene.as_ref().map(|s| &s.config)
    }
}
