use super::colors::LEVELS;
use super::plan::{FloorPlan, Growth};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawMode {
    #[default]
    AddTile,
    RemoveTile,
    IncreaseHeight,
    DecreaseHeight,
    SetEnterTile,
}

impl DrawMode {
    pub const ALL: [DrawMode; 5] = [Self::AddTile, Self::RemoveTile, Self::IncreaseHeight, Self::DecreaseHeight, Self::SetEnterTile];

    pub fn button(self) -> &'static str {
        match self {
            Self::AddTile => "add_tile",
            Self::RemoveTile => "remove_tile",
            Self::IncreaseHeight => "increase_height",
            Self::DecreaseHeight => "decrease_height",
            Self::SetEnterTile => "set_enter_tile",
        }
    }

    pub fn from_button(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.button() == name)
    }

    pub fn apply(self, plan: &mut FloorPlan, x: i32, y: i32, drawing_height: i32) -> Result<(), Growth> {
        match self {
            Self::AddTile => plan.set_height_at(x, y, drawing_height).map(drop),
            Self::RemoveTile => plan.set_height_at(x, y, -1).map(drop),
            Self::IncreaseHeight => match plan.height_at(x, y) {
                h if h >= 0 => plan.set_height_at(x, y, (LEVELS - 1).min(h + 1)).map(drop),
                _ => Ok(()),
            },
            Self::DecreaseHeight => match plan.height_at(x, y) {
                h if h >= 0 => plan.set_height_at(x, y, (h - 1).max(0)).map(drop),
                _ => Ok(()),
            },
            Self::SetEnterTile => {
                if plan.height_at(x, y) >= 0 {
                    plan.set_entry(x, y);
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(text: &str) -> FloorPlan {
        let mut p = FloorPlan::default();
        p.load(text);
        p.occupied(&[]);
        p
    }

    #[test]
    fn each_mode_edits_the_tile_like_the_reference() {
        let mut p = plan("xxxx\rx01t\r");
        DrawMode::AddTile.apply(&mut p, 1, 1, 7).unwrap();
        DrawMode::IncreaseHeight.apply(&mut p, 2, 1, 0).unwrap();
        DrawMode::IncreaseHeight.apply(&mut p, 3, 1, 0).unwrap();
        DrawMode::IncreaseHeight.apply(&mut p, 2, 0, 0).unwrap();
        assert_eq!(p.data(), "xxxx\rx72t\r");
        DrawMode::DecreaseHeight.apply(&mut p, 2, 1, 0).unwrap();
        DrawMode::RemoveTile.apply(&mut p, 1, 1, 0).unwrap();
        assert_eq!(p.data(), "xxxx\rxx1t\r");
        DrawMode::SetEnterTile.apply(&mut p, 1, 1, 0).unwrap();
        assert_eq!(p.entry(), None);
        DrawMode::SetEnterTile.apply(&mut p, 2, 1, 0).unwrap();
        assert_eq!(p.entry(), Some((2, 1)));
        assert_eq!(DrawMode::from_button("decrease_height"), Some(DrawMode::DecreaseHeight));
    }
}
