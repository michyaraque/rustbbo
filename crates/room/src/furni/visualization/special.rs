use assets::furni::Visualization;

use crate::furni::badge::BadgeDisplay;
use crate::furni::beams::Beams;
use crate::furni::planets::Planets;
use crate::furni::shore::Shore;

#[derive(Debug, Clone, Default)]
pub(super) enum Special {
    #[default]
    None,
    Badge(BadgeDisplay),
    Planets(Planets),
    Beams(Beams),
    Shore(Box<Shore>),
}

impl Special {
    pub(super) fn of(visualization: Visualization) -> Self {
        match visualization {
            Visualization::BadgeDisplay => Self::Badge(BadgeDisplay::default()),
            Visualization::PlanetSystem => Self::Planets(Planets::default()),
            Visualization::PartyBeamer => Self::Beams(Beams::default()),
            Visualization::WaterArea => Self::Shore(Box::default()),
            _ => Self::None,
        }
    }
}
