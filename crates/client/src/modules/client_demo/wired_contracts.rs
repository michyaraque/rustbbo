use assets::gamedata::Furnidata;
use proto::messages::{InputSources, Specifics, TextPlaceholders, WiredContext, WiredDefinition};

use super::room::{DemoRoom, Furni, Sink};

const FIRST_ID: i32 = 1300;
const FIRST_OBJECT: usize = 300;
const NO_VARIABLE: &str = "n";
const DATAFRAME_ROWS: usize = 12;
const DATAFRAMES: [i32; 2] = [64, 30];
const PLACEHOLDERS: [&str; 3] = ["username", "score", "a_much_longer_placeholder"];
const ACTION: Specifics = Specifics::Action { delay_in_pulses: 0 };

struct ContractBox {
    class: &'static str,
    at: (i32, i32),
    specifics: Specifics,
    code: i32,
    ints: &'static [i32],
    variables: &'static [&'static str],
    text: &'static str,
}

const SEND_DATAFRAME: [i32; 37] =
    [3, 0, 25, 0, 1, 0, -10, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

const BOXES: &[ContractBox] = &[
    ContractBox {
        class: "wf_act_send_dataframe",
        at: (4, 7),
        specifics: ACTION,
        code: 64,
        ints: &SEND_DATAFRAME,
        variables: &["n", "13"],
        text: r#"[["score",""],["round",""],["note","Hello"]]"#,
    },
    ContractBox {
        class: "wf_trg_receive_dataframe",
        at: (5, 7),
        specifics: Specifics::Trigger,
        code: 30,
        ints: &[2, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        variables: &[],
        text: r#"[["score","answer"],["round",""]]"#,
    },
    ContractBox {
        class: "wf_act_give_reward",
        at: (6, 7),
        specifics: ACTION,
        code: 17,
        ints: &[2, 0, 0, 12],
        variables: &[],
        text: "0,DEMO1,60;1,chair_norja,40",
    },
    ContractBox {
        class: "wf_act_init_transaction",
        at: (7, 7),
        specifics: ACTION,
        code: 47,
        ints: &[1, 5, 0, 0, 1, 300],
        variables: &["n"],
        text: "",
    },
    ContractBox {
        class: "wf_xtra_custom_contract",
        at: (8, 7),
        specifics: Specifics::Addon,
        code: 20,
        ints: &[1, 0, 0, 50, 0, 1, 1, 0, 2, 0],
        variables: &["n", "n"],
        text: "",
    },
    ContractBox {
        class: "wf_act_show_message",
        at: (4, 8),
        specifics: ACTION,
        code: 7,
        ints: &[0, 211, 0],
        variables: &[],
        text: "Welcome $(username)\nThe [b]demo[/b] game starts in [red]10[/red] seconds",
    },
    ContractBox {
        class: "wf_act_bot_talk",
        at: (5, 8),
        specifics: ACTION,
        code: 23,
        ints: &[0, 0, 0],
        variables: &[],
        text: "Robot\tHello from the demo room",
    },
];

fn definition(id: i32, type_id: i32, b: &ContractBox) -> WiredDefinition {
    let slots = if DATAFRAMES.contains(&b.code) { DATAFRAME_ROWS } else { b.variables.len() };
    WiredDefinition {
        furni_limit: 0,
        stuff_ids: Vec::new(),
        stuff_ids2: Vec::new(),
        stuff_type_id: type_id,
        id,
        string_param: b.text.to_string(),
        int_params: b.ints.to_vec(),
        variable_ids: (0..slots).map(|i| b.variables.get(i).copied().unwrap_or(NO_VARIABLE).to_string()).collect(),
        furni_sources: Vec::new(),
        user_sources: Vec::new(),
        code: b.code,
        specifics: b.specifics,
        advanced_mode: false,
        input_sources: InputSources::default(),
        allow_wall_furni: false,
        context: WiredContext {
            room_variables_hash: (slots > 0).then_some(super::wired_menu::HASH),
            text_placeholders: (slots == 0)
                .then(|| TextPlaceholders { placeholder_names: PLACEHOLDERS.map(str::to_string).to_vec(), ..TextPlaceholders::default() }),
            ..WiredContext::default()
        },
        default_int_params: vec![0; b.ints.len()],
    }
}

#[derive(Clone, Default)]
pub struct DemoContracts {
    furni: Vec<(usize, Furni)>,
}

impl DemoContracts {
    pub fn place(furnidata: &Furnidata, boxes: &mut Vec<WiredDefinition>) -> Self {
        let mut furni = Vec::new();
        for (i, b) in BOXES.iter().enumerate() {
            let Some(kind) = furnidata.find_floor(b.class) else { continue };
            boxes.push(definition(FIRST_ID + i as i32, kind.id, b));
            furni.push((FIRST_OBJECT + i, Furni::of(kind, b.at.0, b.at.1, 0.0, 0, "0")));
        }
        Self { furni }
    }

    pub fn enter(&self, out: &mut impl Sink) -> Result<(), String> {
        for (index, furni) in &self.furni {
            out.send("ObjectAdd", |w| {
                DemoRoom::object(w, *index, furni);
                w.str("Demo");
            })?;
        }
        Ok(())
    }
}
