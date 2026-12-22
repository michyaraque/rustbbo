use assets::gamedata::Furnidata;
use proto::messages::{InputSources, Specifics, WiredClickSettings, WiredContext, WiredDefinition};

use super::room::{DemoRoom, Furni, Sink};
use super::wired::DemoWired;
use crate::modules::game_wired::variables::NO_VARIABLE_ID;

const FIRST_INDEX: usize = 200;
const FIRST_ID: i32 = 1200;
const PLACE_FURNI: i32 = 55;
const PICK_LIMIT: i32 = 5;
const DOOR_VARIABLE: &str = "12";
const SELECTOR: Specifics = Specifics::Selector { filter: false, invert: false };

struct RoomBox {
    class: &'static str,
    at: (i32, i32),
    specifics: Specifics,
    code: i32,
    ints: &'static [i32],
}

const BOXES: [RoomBox; 5] = [
    RoomBox { class: "wf_slc_furni_area", at: (4, 6), specifics: SELECTOR, code: 7, ints: &[8, 5, 3, 2] },
    RoomBox { class: "wf_slc_users_area", at: (5, 6), specifics: SELECTOR, code: 13, ints: &[0, 0, 0, 0] },
    RoomBox { class: "wf_slc_furni_neighborhood", at: (4, 7), specifics: SELECTOR, code: 6, ints: &[0, 1, -1, 0b1_1010_1011] },
    RoomBox { class: "wf_slc_users_neighborhood", at: (5, 7), specifics: SELECTOR, code: 12, ints: &[1, 0, 0, 7, 0, 0, i32::MIN] },
    RoomBox {
        class: "wf_act_place_furni",
        at: (4, 8),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: PLACE_FURNI,
        ints: &[0, 0, 2, 3, 0, 50, 1, 0, 25, 0],
    },
];

fn definition(id: i32, type_id: i32, b: &RoomBox) -> WiredDefinition {
    let places = b.code == PLACE_FURNI;
    WiredDefinition {
        furni_limit: if places { PICK_LIMIT } else { 0 },
        stuff_ids: Vec::new(),
        stuff_ids2: Vec::new(),
        stuff_type_id: type_id,
        id,
        string_param: String::new(),
        int_params: b.ints.to_vec(),
        variable_ids: if places { vec![DOOR_VARIABLE.into(), NO_VARIABLE_ID.into()] } else { Vec::new() },
        furni_sources: Vec::new(),
        user_sources: Vec::new(),
        code: b.code,
        specifics: b.specifics,
        advanced_mode: false,
        input_sources: InputSources::default(),
        allow_wall_furni: false,
        context: WiredContext { room_variables_hash: places.then_some(super::wired_menu::HASH), ..WiredContext::default() },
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

pub fn enter(out: &mut impl Sink, wired: &DemoWired) -> Result<(), String> {
    for (index, furni) in wired.added() {
        out.send("ObjectAdd", |w| {
            DemoRoom::object(w, *index, furni);
            w.str("Demo");
        })?;
    }
    Ok(())
}

pub fn command(out: &mut impl Sink, text: &str) -> Result<bool, String> {
    let Some(options) = text.trim().strip_prefix(":clicks") else { return Ok(false) };
    let mut options = options.split_whitespace().map(|o| o.parse().unwrap_or(0));
    let settings = WiredClickSettings { user_option: options.next().unwrap_or(0), furni_option: options.next().unwrap_or(0) };
    out.send("WiredClickSettings", |w| settings.write(w))?;
    Ok(true)
}
