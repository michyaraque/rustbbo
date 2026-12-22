use assets::gamedata::Furnidata;
use proto::messages::{
    CONTRACT_PAYMENT_REQUIREMENTS, ChestItemType, ContractTerms, InputSources, Outgoing, Specifics, TRADE_REQUIREMENT_COIN,
    TRADE_REQUIREMENT_FURNI, TextPlaceholders, TradeRequirementNode, TradeRequirementRule, TradeRulesDefinition, WiredContext,
    WiredContract, WiredContractUpdateResult, WiredDefinition,
};
use proto::wire::Reader;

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

const CONTRACTS: [(&str, (i32, i32)); 3] = [("wf_contract_payment", (6, 8)), ("wf_contract_trade", (7, 8)), ("wf_contract_reward", (8, 8))];
const PRICES: [&str; 2] = ["chair_norja", "table_norja_med"];
const HANDLED: [&str; 2] = ["WiredOpenContract", "WiredUpdateContract"];

fn coins(amount: i32) -> TradeRequirementNode {
    TradeRequirementNode { kind: TRADE_REQUIREMENT_COIN, amount, item_type: None }
}

fn contract(furnidata: &Furnidata, id: i32, index: usize) -> WiredContract {
    let furni = PRICES.iter().filter_map(|class| furnidata.find_floor(class)).zip(1..).map(|(kind, amount)| TradeRequirementNode {
        kind: TRADE_REQUIREMENT_FURNI,
        amount,
        item_type: Some(ChestItemType { is_wall_item: false, type_id: kind.id, legacy_poster_id: String::new() }),
    });
    let price = TradeRequirementRule { nodes: furni.collect() };
    let paid = TradeRequirementRule { nodes: vec![coins(25)] };
    let (you_give, you_get, terms) = match index {
        0 => (
            Some(vec![paid, price]),
            None,
            ContractTerms::Payment {
                mode: CONTRACT_PAYMENT_REQUIREMENTS,
                receive_text: "Demo pass 7 days".into(),
                layout_type: "generic".into(),
            },
        ),
        1 => (Some(vec![price]), Some(paid), ContractTerms::Trade),
        _ => (None, Some(paid), ContractTerms::Reward { category: 11, show_dialog: true, text: String::new() }),
    };
    WiredContract { id, definition: TradeRulesDefinition { you_give, you_get }, terms }
}

#[derive(Clone, Default)]
pub struct DemoContracts {
    furni: Vec<(usize, Furni)>,
    contracts: Vec<WiredContract>,
}

impl DemoContracts {
    pub fn place(furnidata: &Furnidata, boxes: &mut Vec<WiredDefinition>) -> Self {
        let mut furni = Vec::new();
        let mut contracts = Vec::new();
        for (i, b) in BOXES.iter().enumerate() {
            let Some(kind) = furnidata.find_floor(b.class) else { continue };
            boxes.push(definition(FIRST_ID + i as i32, kind.id, b));
            furni.push((FIRST_OBJECT + i, Furni::of(kind, b.at.0, b.at.1, 0.0, 0, "0")));
        }
        for (i, (class, at)) in CONTRACTS.iter().enumerate() {
            let Some(kind) = furnidata.find_floor(class) else { continue };
            let slot = BOXES.len() + i;
            contracts.push(contract(furnidata, FIRST_ID + slot as i32, i));
            furni.push((FIRST_OBJECT + slot, Furni::of(kind, at.0, at.1, 0.0, 0, "0")));
        }
        Self { furni, contracts }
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

    pub fn use_furni(&self, out: &mut impl Sink, id: i32) -> Result<bool, String> {
        let known = self.contracts.iter().any(|c| c.id == id);
        if known {
            out.send("WiredOpenContract", |w| {
                w.int(id);
            })?;
        }
        Ok(known)
    }

    pub fn handles(name: &str) -> bool {
        HANDLED.contains(&name)
    }

    pub fn reply(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        if name == "WiredOpenContract" {
            let id = r.int().unwrap_or(0);
            return match self.contracts.iter().find(|c| c.id == id) {
                Some(contract) => out.send("WiredContractContents", |w| contract.write(w)),
                None => Ok(()),
            };
        }
        let Ok(updated) = WiredContract::parse(r) else { return Ok(()) };
        let stored = self.contracts.iter_mut().find(|c| c.id == updated.id);
        let result = WiredContractUpdateResult { id: updated.id, success: stored.is_some(), fail_code: String::new() };
        if let Some(stored) = stored {
            *stored = updated;
        }
        out.send("WiredContractUpdateResult", |w| result.write(w))
    }
}
