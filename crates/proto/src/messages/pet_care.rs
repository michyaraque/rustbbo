use super::PetFigure;
use super::users::{Outgoing, user_id_message};
use crate::wire::{Reader, WireResult, Writer};

user_id_message!(SendPetToHoliday, CancelPetBreeding, RemoveBotFromFlat);

const MONSTERPLANT: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomizePetWithFurni {
    pub item_id: i32,
    pub pet_id: i32,
}

impl Outgoing for CustomizePetWithFurni {
    const NAME: &'static str = "CustomizePetWithFurni";
    fn write(&self, w: &mut Writer) {
        w.int(self.item_id).int(self.pet_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MovePet {
    pub pet_id: i32,
    pub x: i32,
    pub y: i32,
    pub direction: i32,
}

impl Outgoing for MovePet {
    const NAME: &'static str = "MovePet";
    fn write(&self, w: &mut Writer) {
        w.int(self.pet_id).int(self.x).int(self.y).int(self.direction);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveEntityInFlat {
    pub room_index: i32,
    pub x: i32,
    pub y: i32,
    pub direction: i32,
}

impl Outgoing for MoveEntityInFlat {
    const NAME: &'static str = "MoveEntityInFlat";
    fn write(&self, w: &mut Writer) {
        w.int(self.room_index).int(self.x).int(self.y).int(self.direction);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamePet {
    pub pet_id: i32,
    pub name: String,
}

impl Outgoing for RenamePet {
    const NAME: &'static str = "RenamePet";
    fn write(&self, w: &mut Writer) {
        w.int(self.pet_id).str(&self.name);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetRequestResult {
    pub pet_id: i32,
    pub success: bool,
}

impl PetRequestResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { pet_id: r.int()?, success: r.bool()? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetRespectNotification {
    pub respect: i32,
    pub owner_id: i32,
    pub pet_id: i32,
    pub figure: PetFigure,
}

impl PetRespectNotification {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (respect, owner_id, pet_id) = (r.int()?, r.int()?, r.int()?);
        r.string()?;
        Ok(Self { respect, owner_id, pet_id, figure: PetFigure::parse(r)? })
    }

    pub fn is_treat(&self) -> bool {
        self.figure.type_id == MONSTERPLANT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupplementKind {
    Revive,
    RebreedFertilizer,
    SpeedFertilizer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetSupplementedNotification {
    pub pet_id: i32,
    pub user_id: i32,
    pub kind: SupplementKind,
}

impl PetSupplementedNotification {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (pet_id, user_id) = (r.int()?, r.int()?);
        let kind = match r.int()? {
            3 => SupplementKind::RebreedFertilizer,
            4 => SupplementKind::SpeedFertilizer,
            _ => SupplementKind::Revive,
        };
        Ok(Self { pet_id, user_id, kind })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandBot {
    pub bot_id: i32,
    pub skill: i32,
    pub data: String,
}

impl Outgoing for CommandBot {
    const NAME: &'static str = "CommandBot";
    fn write(&self, w: &mut Writer) {
        w.int(self.bot_id).int(self.skill).str(&self.data);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetBotCommandConfigurationData {
    pub bot_id: i32,
    pub skill: i32,
}

impl Outgoing for GetBotCommandConfigurationData {
    const NAME: &'static str = "GetBotCommandConfigurationData";
    fn write(&self, w: &mut Writer) {
        w.int(self.bot_id).int(self.skill);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotCommandConfiguration {
    pub bot_id: i32,
    pub skill: i32,
    pub data: String,
}

impl BotCommandConfiguration {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { bot_id: r.int()?, skill: r.int()?, data: r.string()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    #[test]
    fn respected_plants_are_treats() {
        let respected = |type_id| {
            let figure = PetFigure { type_id, palette_id: 1, color: "FFFFFF".into(), breed_id: 0, custom_parts: Vec::new() };
            let bytes = body(|w| {
                w.int(12).int(1).int(303).str("Thistle");
                figure.write(w);
                w.int(7).int(2);
            });
            PetRespectNotification::parse(&mut Reader::new(&bytes)).unwrap()
        };
        assert!(respected(MONSTERPLANT).is_treat());
        assert_eq!((respected(0).pet_id, respected(0).is_treat()), (303, false));
    }

    #[test]
    fn supplements_name_their_kind() {
        let kind = |kind: i32| {
            let bytes = body(|w| {
                w.int(303).int(2).int(kind);
            });
            PetSupplementedNotification::parse(&mut Reader::new(&bytes)).unwrap().kind
        };
        assert_eq!(
            [kind(2), kind(3), kind(4)],
            [SupplementKind::Revive, SupplementKind::RebreedFertilizer, SupplementKind::SpeedFertilizer]
        );
    }

    #[test]
    fn results_and_configurations_parse_in_order() {
        let result = body(|w| {
            w.int(303).bool(true);
        });
        assert_eq!(PetRequestResult::parse(&mut Reader::new(&result)).unwrap(), PetRequestResult { pet_id: 303, success: true });
        let configuration = body(|w| {
            w.int(401).int(2).str("Hello;#;true;#;10;#;false");
        });
        let parsed = BotCommandConfiguration::parse(&mut Reader::new(&configuration)).unwrap();
        assert_eq!((parsed.bot_id, parsed.skill, parsed.data.as_str()), (401, 2, "Hello;#;true;#;10;#;false"));
    }
}
