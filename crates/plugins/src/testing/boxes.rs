use super::Client;
use super::world::World;
use crate::api::{WiredAnswer, WiredBox, WiredChange, WiredFieldChange, WiredFieldValue};
use crate::program::Program;
use crate::room::FurniId;

const NOT_A_BOX: &str = "it is not a box of the wired";

impl World {
    pub fn box_answer(&self, furni: FurniId) -> WiredAnswer {
        let found = self.boxes.iter().find(|known| known.furni == furni).cloned();
        WiredAnswer { furni, warning: None, problem: found.is_none().then(|| NOT_A_BOX.to_owned()), found }
    }

    pub fn set_up(&mut self, furni: FurniId, change: &WiredChange) {
        let Some(known) = self.boxes.iter_mut().find(|known| known.furni == furni) else { return };
        if let Some(picked) = &change.picked {
            known.picked.clone_from(picked);
        }
        if let Some(picked) = &change.picked_second {
            known.picked_second.clone_from(picked);
        }
        for (number, change) in &change.fields {
            let Some(field) = known.fields.iter_mut().find(|field| field.number == *number) else { continue };
            match (&mut field.value, change) {
                (WiredFieldValue::Choice { chosen, .. }, WiredFieldChange::Choose(option)) => *chosen = Some(*option),
                (WiredFieldValue::Marks { options }, WiredFieldChange::Mark(option, is_on)) => {
                    options.iter_mut().skip(*option as usize).take(1).for_each(|(_, known)| *known = *is_on);
                }
                (
                    WiredFieldValue::Number { text, .. }
                    | WiredFieldValue::Text { text, .. }
                    | WiredFieldValue::NumberOrVariable { text, .. }
                    | WiredFieldValue::Variable { name: text, .. },
                    WiredFieldChange::Write(written),
                ) => text.clone_from(written),
                (WiredFieldValue::Area { corners }, WiredFieldChange::Area(wanted)) => *corners = *wanted,
                (WiredFieldValue::Tiles { tiles, .. }, WiredFieldChange::Tiles(wanted)) => tiles.clone_from(wanted),
                _ => {}
            }
        }
    }
}

impl<P: Program> Client<P> {
    /// A furni of the room is this box of the wired: `Wired.ask_box(…)` reads it and `Wired.set_up(…)` changes it.
    pub fn room_has_box(&mut self, wired: WiredBox) {
        let mut world = self.world();
        world.boxes.retain(|known| known.furni != wired.furni);
        world.boxes.push(wired);
    }

    /// How a box of the wired is now.
    pub fn box_of(&self, furni: impl Into<FurniId>) -> Option<WiredBox> {
        let furni = furni.into();
        self.world().boxes.iter().find(|known| known.furni == furni).cloned()
    }
}
