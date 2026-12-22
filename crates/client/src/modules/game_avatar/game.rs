use avatar::compose::GameAction;

const INVINCIBLE_ALPHA: f32 = 100.0 / 255.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GameLook {
    pub action: Option<GameAction>,
    pub is_invincible: bool,
}

impl GameLook {
    pub fn alpha(self) -> f32 {
        if self.is_invincible { INVINCIBLE_ALPHA } else { 1.0 }
    }
}
