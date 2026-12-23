use super::world::World;
use crate::objects::Tile;
use crate::overlay::{Anchor, Drawing, Mark};
use crate::room::FurniId;

impl World {
    fn furni_called(&self, id: FurniId) -> String {
        self.room_furni
            .iter()
            .find(|furni| furni.id == id)
            .map_or_else(|| "a furni that is gone".to_owned(), |furni| furni.class.code.clone())
    }

    fn avatar_called(&self, index: i32) -> String {
        let user = self.users.iter().find(|user| user.index == index).map(|user| &user.name);
        let bot = self.room_bots.iter().find(|bot| bot.index == index).map(|bot| &bot.name);
        let pet = self.room_pets.iter().find(|pet| pet.index == index).map(|pet| &pet.name);
        user.or(bot).or(pet).map_or_else(|| "somebody who is gone".to_owned(), Clone::clone)
    }

    /// Where a mark is, as whoever writes the plugin says it.
    fn spot_of(&self, anchor: &Anchor) -> String {
        match anchor {
            Anchor::Tile(Tile { x, y }) => format!("on ({x}, {y})"),
            Anchor::User(index) => format!("over {}", self.avatar_called(*index)),
            Anchor::Furni(id) => format!("over {}", self.furni_called(*id)),
            Anchor::Corner(corner) => format!("in the corner {corner:?}"),
        }
    }

    fn drawing_of(&self, drawing: &Drawing) -> String {
        match drawing {
            Drawing::Text { text, .. } => format!("text \"{text}\""),
            Drawing::Image(image) => format!("picture \"{}\"", image.file()),
            Drawing::Avatar { figure, is_head, .. } => format!("{} {figure}", if *is_head { "head" } else { "avatar" }),
            Drawing::Line { to, .. } => format!("line to what is {}", self.spot_of(to)),
            Drawing::Tile { color } => format!("floor painted #{:06X}", color.number()),
        }
    }

    /// What is over the room, one mark in each line.
    pub fn marks_told(&self, marks: &[Mark]) -> String {
        if marks.is_empty() {
            return "There is nothing over the room".to_owned();
        }
        let lines = marks.iter().map(|mark| format!("\n  {}: {}", self.spot_of(&mark.at), self.drawing_of(&mark.drawing)));
        format!("There is:{}", lines.collect::<String>())
    }
}
