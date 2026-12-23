use crate::objects::{GarmentChoice, GarmentColor, Gender, Look, LookPart};

/// The clothes and the wardrobe.
#[plugin_macros::calls(Looks)]
pub trait LooksHost {
    /// Everything that can be worn in a part of the look.
    fn garments(&mut self, part: LookPart, gender: Gender) -> Vec<GarmentChoice>;

    /// Every colour a part of the look can have.
    fn colors(&mut self, part: LookPart) -> Vec<GarmentColor>;

    /// Asks the hotel for the looks saved in your wardrobe. They arrive later at the event `wardrobe`.
    #[needs(Look)]
    #[while_drawing]
    fn ask_wardrobe(&mut self);

    /// Saves a look in a place of your wardrobe, from 1 to 10.
    #[needs(Look)]
    fn save(&mut self, place: u32, look: &Look);

    /// Opens the window to change your look.
    fn open(&mut self);
}
