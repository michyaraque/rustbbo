use assets::gamedata::Furnidata;
use proto::messages::{InputSources, Specifics, WiredContext, WiredDefinition};

use super::room::Furni;
use super::wired::DemoWired;

const FIRST_INDEX: usize = 210;
const FIRST_ID: i32 = 1210;
const GROUPS: [&str; 36] = [
    "Admin",
    "Bakery",
    "Builders",
    "Cafetería",
    "Cameras",
    "Castle",
    "Chess Club",
    "Cinema",
    "Dragons",
    "Electricity",
    "Engine Room",
    "Farm",
    "Film Crew",
    "Forest of Whispers",
    "Garden",
    "Harbour",
    "Knights",
    "Library",
    "Maestría",
    "Market",
    "Mine",
    "Navigation",
    "Observatory",
    "Other World",
    "Paladins",
    "Pixel Builders",
    "Record Room",
    "Sewers",
    "Sewers Boss",
    "Storage",
    "Test",
    "Tower",
    "Trade Center",
    "Weapons",
    "Wired Test Zone",
    "Witch House",
];

struct GroupBox {
    class: &'static str,
    at: (i32, i32),
    specifics: Specifics,
    code: i32,
    ints: &'static [i32],
}

const ACTION: Specifics = Specifics::Action { delay_in_pulses: 0 };

const BOXES: [GroupBox; 3] = [
    GroupBox { class: "wf_act_invite_group", at: (6, 6), specifics: ACTION, code: 65, ints: &[0] },
    GroupBox { class: "wf_act_remove_group", at: (6, 7), specifics: ACTION, code: 66, ints: &[0, 0] },
    GroupBox { class: "wf_trg_group_membership", at: (6, 8), specifics: Specifics::Trigger, code: 31, ints: &[0] },
];

fn definition(id: i32, type_id: i32, b: &GroupBox) -> WiredDefinition {
    let groups = GROUPS.iter().zip(1..).map(|(name, id)| (id, name.to_string())).collect();
    WiredDefinition {
        furni_limit: 0,
        stuff_ids: Vec::new(),
        stuff_ids2: Vec::new(),
        stuff_type_id: type_id,
        id,
        string_param: String::new(),
        int_params: b.ints.to_vec(),
        variable_ids: Vec::new(),
        furni_sources: Vec::new(),
        user_sources: Vec::new(),
        code: b.code,
        specifics: b.specifics,
        advanced_mode: false,
        input_sources: InputSources::default(),
        allow_wall_furni: false,
        context: WiredContext { groups: Some(groups), ..WiredContext::default() },
        default_int_params: vec![0; b.ints.len()],
    }
}

pub fn place(furnidata: &Furnidata, wired: &mut DemoWired) {
    for (i, b) in BOXES.iter().enumerate() {
        let Some(kind) = furnidata.find_floor(b.class) else { continue };
        let furni = Furni::of(kind, b.at.0, b.at.1, 0.0, 0, "0");
        wired.add(FIRST_INDEX + i, furni, definition(FIRST_ID + i as i32, kind.id, b));
    }
}
