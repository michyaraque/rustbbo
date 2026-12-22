use assets::gamedata::Furnidata;
use proto::messages::{InputSources, Specifics, WiredContext, WiredDefinition};

use super::room::{DemoRoom, Furni, Sink};

const FIRST_ID: i32 = 1100;
const ROOM_FIRST_ID: i32 = 1000;
const UNSET: &str = "n";

struct Addon {
    class: &'static str,
    at: (i32, i32),
    code: i32,
    ints: &'static [i32],
    variables: &'static [&'static str],
    text: &'static str,
}

const ADDONS: [Addon; 8] = [
    Addon {
        class: "wf_xtra_varfx_hp",
        at: (4, 1),
        code: 1200,
        ints: &[1, 2, 1, 5, 1, 3000, 1, 5, 2, 12, 0, 0, 0, 100, 0, 0, 1, 1, 0, 0, 0, 0, 0],
        variables: &[UNSET, UNSET, ""],
        text: "",
    },
    Addon {
        class: "wf_xtra_varfx_prog",
        at: (4, 2),
        code: 1201,
        ints: &[1, 4, 1, 5, 1, 2500, 1, 102, 3, 2, 0, 0, 0, 80, 1, 1, 1, -10, 0, 1, 0, 0, 9],
        variables: &["10", "13", "11"],
        text: "",
    },
    Addon {
        class: "wf_xtra_varfx_levelling",
        at: (4, 3),
        code: 1202,
        ints: &[1, 2, 0, 0, 0, 3000, 0, 1001, 2, 20, 0, 0, 0, 100, 0, 0, 1, 1, 0, 0, 7, 4, 0],
        variables: &["", "", ""],
        text: "",
    },
    Addon {
        class: "wf_xtra_varfx_status",
        at: (4, 5),
        code: 1203,
        ints: &[0, 2, 0, 0, 0, 3000, 22, -1, 2, 2, 0, 0, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        variables: &[UNSET, UNSET, ""],
        text: "",
    },
    Addon {
        class: "wf_xtra_varfx_boss",
        at: (4, 6),
        code: 1204,
        ints: &[1, 2, 0, 0, 0, 3000, 0, 5, 100, 100, 0, 0, 0, 500, 0, 0, 1, 1, 0, 0, 0, 0, 0],
        variables: &[UNSET, UNSET, ""],
        text: "",
    },
    Addon {
        class: "wf_xtra_varfx_number",
        at: (4, 7),
        code: 1205,
        ints: &[1, 2, 0, 0, 0, 3000, 1, 104, -1, 200, 0, 0, 0, 100, 0, 0, 1, 1, 0, 0, 0, 2, 0],
        variables: &["", "", ""],
        text: "ranch.egg",
    },
    Addon { class: "wf_xtra_var_lvlup_system", at: (4, 8), code: 1001, ints: &[0b0011, 1, 100, 10], variables: &[], text: "" },
    Addon {
        class: "wf_xtra_mov_physics",
        at: (5, 7),
        code: 21,
        ints: &[1, 1, 1, 0, 80, 1, 1, 1, 0, 10, 2, 0b0100_0001, 1, 0, 1, 0, 3, 1, 40],
        variables: &[UNSET, UNSET],
        text: "",
    },
];

pub fn definitions(furnidata: &Furnidata) -> impl Iterator<Item = WiredDefinition> + '_ {
    ADDONS.iter().zip(FIRST_ID..).filter_map(|(addon, id)| {
        Some(WiredDefinition {
            furni_limit: 0,
            stuff_ids: Vec::new(),
            stuff_ids2: Vec::new(),
            stuff_type_id: furnidata.find_floor(addon.class)?.id,
            id,
            string_param: addon.text.into(),
            int_params: addon.ints.to_vec(),
            variable_ids: addon.variables.iter().map(|v| v.to_string()).collect(),
            furni_sources: Vec::new(),
            user_sources: Vec::new(),
            code: addon.code,
            specifics: Specifics::Addon,
            advanced_mode: false,
            input_sources: InputSources::default(),
            allow_wall_furni: false,
            context: WiredContext { room_variables_hash: Some(super::wired_menu::HASH), ..WiredContext::default() },
            default_int_params: vec![0; addon.ints.len()],
        })
    })
}

pub fn enter(out: &mut impl Sink, definitions: &[WiredDefinition]) -> Result<(), String> {
    for (addon, id) in ADDONS.iter().zip(FIRST_ID..) {
        let Some(definition) = definitions.iter().find(|d| d.id == id) else { continue };
        let furni = Furni {
            type_id: definition.stuff_type_id,
            x: addon.at.0,
            y: addon.at.1,
            z: 0.0,
            dir: 0,
            state: "0".into(),
            width: 1,
            length: 1,
            sit: false,
            lay: false,
            stand: true,
            height: 0.0,
            extra: 0,
            stuff: super::special::Stuff::Legacy,
        };
        out.send("ObjectAdd", |w| {
            DemoRoom::object(w, (id - ROOM_FIRST_ID) as usize, &furni);
            w.str("Demo");
        })?;
    }
    Ok(())
}
