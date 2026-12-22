use super::parts::Tab;
use crate::imaging::figure_container::Gender;

pub const TITLE: &str = "widget.furni.clothingchange.editor.title";
pub(super) const TABS: [Tab; 2] = [Tab::Torso, Tab::Legs];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FurniClothes {
    pub id: i32,
    pub figure: String,
    pub gender: Gender,
}
