use assets::gamedata::Furnidata;
use proto::messages::{
    FURNI_SOURCE_FURNI_PICKS_1, InputSources, LeaderboardChoice, LeaderboardContext, QuantifierType, Specifics, UpdateExtra, WiredContext,
    WiredDefinition, WiredKind, parse_wired_update,
};
use proto::wire::Reader;

use super::room::{Furni, Sink};
use super::wired_sources::{self, MOVE_AND_ROTATE, MOVE_FURNI_TO_FURNI, STUFF_TYPE_MATCHES};

const FIRST_ID: i32 = 1000;
const PICK_LIMIT: i32 = 5;

struct WiredBox {
    class: &'static str,
    at: (i32, i32),
    specifics: Specifics,
    code: i32,
    ints: &'static [i32],
    picks: bool,
    leaderboard: bool,
    variables: &'static [&'static str],
    text: &'static str,
}

const VARIABLE: &str = "var";

fn placed(class: &str) -> Option<(WiredBox, bool)> {
    let super::wired_classes::PlacedBox { kind, code, picks } = super::wired_classes::placed(class)?;
    let specifics = match kind {
        WiredKind::Trigger => Specifics::Trigger,
        WiredKind::Action => Specifics::Action { delay_in_pulses: 0 },
        WiredKind::Condition => CONDITION,
        WiredKind::Addon => Specifics::Addon,
        WiredKind::Selector => Specifics::Selector { filter: false, invert: false },
        WiredKind::Variable => Specifics::Variable,
    };
    let new = WiredBox { class: "", at: (0, 0), specifics, code, ints: &[], picks, leaderboard: false, variables: &[], text: "" };
    Some((new, class.contains(VARIABLE)))
}

const LEADERBOARD_CODE: i32 = 1005;
const LEADERBOARD_VARIABLES: [(&str, &str); 2] = [("21", "total_points"), ("22", "coins_won")];

fn leaderboard_context(tile: (i32, i32)) -> LeaderboardContext {
    let choices = LEADERBOARD_VARIABLES
        .iter()
        .map(|(id, name)| LeaderboardChoice {
            variable_id: id.to_string(),
            technical_name: name.to_string(),
            persistent: true,
            has_value: true,
            applicable_level_up_count: 0,
        })
        .collect();
    LeaderboardContext { overlay_instance_id: 0, tile, total_candidate_count: LEADERBOARD_VARIABLES.len() as i32, choices }
}

const CONTEXT_MENU_INTS: [i32; 50] = [
    1, 1, 2, 1, 5, 0, 10, -10, 0, 0, 1, 1, 0, 0, -10, 0, 0, 1, 1, 0, 0, -10, 0, 0, 1, 1, 0, 0, -10, 0, 0, 1, 1, 0, 0, -10, 0, 0, 1, 1, 0, 0,
    -10, 1, 1, 1, 0, 1, 0, 0,
];

const CONDITION: Specifics = Specifics::Condition { quantifier_code: 0, quantifier_type: QuantifierType::None, invert: false };

const BOXES: &[WiredBox] = &[
    WiredBox {
        class: "wf_trg_says_something",
        at: (9, 6),
        specifics: Specifics::Trigger,
        code: 0,
        ints: &[0, 0, 0],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_trg_periodically",
        at: (10, 6),
        specifics: Specifics::Trigger,
        code: 6,
        ints: &[4],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_act_toggle_state",
        at: (11, 6),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: 0,
        ints: &[0],
        picks: true,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox { class: "wf_cnd_time_more_than", at: (12, 6), specifics: CONDITION, code: 3, ints: &[3], picks: false, leaderboard: false, variables: &[], text: "" },
    WiredBox {
        class: "wf_act_move_rotate",
        at: (9, 7),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: 4,
        ints: &[5, 1],
        picks: true,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox { class: "wf_cnd_actor_in_team", at: (10, 7), specifics: CONDITION, code: 6, ints: &[2], picks: false, leaderboard: false, variables: &[], text: "" },
    WiredBox {
        class: "wf_xtra_var_leaderboard",
        at: (11, 7),
        specifics: Specifics::Addon,
        code: LEADERBOARD_CODE,
        ints: &[],
        picks: false,
        leaderboard: true,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_act_give_score",
        at: (12, 7),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: 6,
        ints: &[10, 3],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox { class: "wf_cnd_actor_dir", at: (9, 8), specifics: CONDITION, code: 37, ints: &[0b101], picks: false, leaderboard: false, variables: &[], text: "" },
    WiredBox {
        class: "wf_trg_transaction_fail",
        at: (10, 8),
        specifics: Specifics::Trigger,
        code: 26,
        ints: &[],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_act_freeze",
        at: (11, 8),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: 31,
        ints: &[2, 1],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox { class: "wf_cnd_triggerer_match", at: (12, 8), specifics: CONDITION, code: 26, ints: &[1], picks: false, leaderboard: false, variables: &[], text: "" },
    WiredBox {
        class: "wf_act_send_signal",
        at: (9, 9),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: 30,
        ints: &[0, 0],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_act_remove_var",
        at: (10, 9),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: 40,
        ints: &[1],
        picks: false,
        leaderboard: false,
        variables: &["10"],
        text: "",
    },
    WiredBox {
        class: "wf_act_change_var_val",
        at: (11, 9),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: 41,
        ints: &[1, 0, 1, 0, 0, -10, 0],
        picks: false,
        leaderboard: false,
        variables: &["10", "13"],
        text: "",
    },
    WiredBox {
        class: "wf_slc_remote",
        at: (12, 9),
        specifics: Specifics::Selector { filter: false, invert: false },
        code: 19,
        ints: &[1, 25],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_slc_users_byname",
        at: (9, 10),
        specifics: Specifics::Selector { filter: false, invert: false },
        code: 11,
        ints: &[],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_cnd_match_time",
        at: (10, 10),
        specifics: CONDITION,
        code: 28,
        ints: &[0, 1, 1, 0, 0, 15, 15, 8, 17],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_var_furni",
        at: (11, 10),
        specifics: Specifics::Variable,
        code: 0,
        ints: &[1, 10],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "door_locked",
    },
    WiredBox {
        class: "wf_var_pointer",
        at: (12, 10),
        specifics: Specifics::Variable,
        code: 9,
        ints: &[1],
        picks: false,
        leaderboard: false,
        variables: &["n"],
        text: "target",
    },
    WiredBox {
        class: "wf_act_bot_clothes",
        at: (13, 6),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: 26,
        ints: &[],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "Bot\thd-180-1.ch-210-66.lg-270-82.sh-290-81",
    },
    WiredBox {
        class: "wf_act_set_visibility",
        at: (13, 7),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: 61,
        ints: &[0, 0, 0, 0, 0],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_xtra_context_menu_item",
        at: (13, 8),
        specifics: Specifics::Addon,
        code: 2004,
        ints: &CONTEXT_MENU_INTS,
        picks: false,
        leaderboard: false,
        variables: &["10", "n", "n", "n", "n", "n", "n", "n", "n", "n", "n", "n"],
        text: "wave_hello\tWave hello",
    },
    WiredBox {
        class: "wf_trg_ui_input",
        at: (13, 9),
        specifics: Specifics::Trigger,
        code: RECEIVE_UI_INPUT,
        ints: &[],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "keyboard.key_space\twarning.primary",
    },
    WiredBox {
        class: "wf_act_play_trax_sound",
        at: (13, 10),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: PLAY_TRAX_SOUND,
        ints: &[1, 0, 4, 0, 0, 0],
        picks: false,
        leaderboard: false,
        variables: &["n"],
        text: "",
    },
    WiredBox {
        class: "wf_act_furni_to_furni",
        at: (14, 6),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: MOVE_FURNI_TO_FURNI,
        ints: &[],
        picks: true,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_cnd_stuff_is",
        at: (14, 7),
        specifics: Specifics::Condition { quantifier_code: 1, quantifier_type: QuantifierType::Furni, invert: false },
        code: STUFF_TYPE_MATCHES,
        ints: &[],
        picks: true,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_act_move_rotate",
        at: (14, 8),
        specifics: Specifics::Action { delay_in_pulses: 0 },
        code: MOVE_AND_ROTATE,
        ints: &[0, 0],
        picks: true,
        leaderboard: false,
        variables: &[],
        text: "",
    },
    WiredBox {
        class: "wf_xtra_text_output_username",
        at: (14, 9),
        specifics: Specifics::Addon,
        code: 14,
        ints: &[0],
        picks: false,
        leaderboard: false,
        variables: &[],
        text: "name",
    },
];

const PLAY_TRAX_SOUND: i32 = 85;
const RECEIVE_UI_INPUT: i32 = 33;
const UI_INPUT_PATHS: [&str; 7] =
    ["keyboard.key_q", "keyboard.key_space", "keyboard.key_left", "warning.primary", "warning.secondary", "warning.close", "cutscene.demo.1"];

#[derive(Clone, Default)]
pub struct DemoWired {
    pub(super) boxes: Vec<WiredDefinition>,
    added: Vec<(usize, Furni)>,
    pub(super) contracts: super::wired_contracts::DemoContracts,
}

fn definition(id: i32, type_id: i32, b: &WiredBox) -> WiredDefinition {
    let advanced = wired_sources::advanced(b.specifics.kind(), b.code);
    let advanced_mode = advanced.is_some();
    let input_sources = if let Some(sources) = advanced {
        sources
    } else if b.picks {
        InputSources {
            allowed_furni: vec![vec![FURNI_SOURCE_FURNI_PICKS_1]],
            default_furni: vec![FURNI_SOURCE_FURNI_PICKS_1],
            ..InputSources::default()
        }
    } else {
        InputSources::default()
    };
    WiredDefinition {
        furni_limit: if b.picks { PICK_LIMIT } else { 0 },
        stuff_ids: Vec::new(),
        stuff_ids2: Vec::new(),
        stuff_type_id: type_id,
        id,
        string_param: b.text.to_string(),
        int_params: b.ints.to_vec(),
        variable_ids: b.variables.iter().map(|v| v.to_string()).collect(),
        furni_sources: input_sources.default_furni.clone(),
        user_sources: input_sources.default_users.clone(),
        code: b.code,
        specifics: b.specifics,
        advanced_mode,
        input_sources,
        allow_wall_furni: false,
        context: WiredContext {
            room_variables_hash: (b.leaderboard || !b.variables.is_empty()).then_some(super::wired_menu::HASH),
            leaderboard: b.leaderboard.then(|| leaderboard_context(b.at)),
            ui_input_paths: (b.code == RECEIVE_UI_INPUT && b.specifics == Specifics::Trigger).then(|| UI_INPUT_PATHS.iter().map(|p| p.to_string()).collect()),
            ..WiredContext::default()
        },
        default_int_params: b.ints.iter().map(|_| 0).collect(),
    }
}

impl DemoWired {
    pub fn place(furnidata: &Furnidata, furni: &mut Vec<Furni>) -> Self {
        let mut boxes = Vec::new();
        for b in BOXES {
            let Some(kind) = furnidata.find_floor(b.class) else { continue };
            let id = FIRST_ID + furni.len() as i32;
            furni.push(Furni::of(kind, b.at.0, b.at.1, 0.0, 0, "0"));
            boxes.push(definition(id, kind.id, b));
        }
        boxes.extend(super::wired_variable_fx::definitions(furnidata));
        let contracts = super::wired_contracts::DemoContracts::place(furnidata, &mut boxes);
        Self { boxes, added: Vec::new(), contracts }
    }

    pub fn add(&mut self, index: usize, furni: Furni, definition: WiredDefinition) {
        self.added.push((index, furni));
        self.boxes.push(definition);
    }

    pub fn arrived(&mut self, id: i32, type_id: i32, class: &str) {
        let known = BOXES.iter().find(|known| known.class == class).map(|known| definition(id, type_id, known));
        let new = || {
            let (new, has_variables) = placed(class)?;
            let usual = wired_sources::usual(new.specifics.kind(), class, new.picks);
            let mut new = definition(id, type_id, &new);
            if let Some(sources) = usual.filter(|_| !new.advanced_mode) {
                (new.furni_sources, new.user_sources) = (sources.default_furni.clone(), sources.default_users.clone());
                (new.input_sources, new.advanced_mode) = (sources, true);
            }
            new.context.room_variables_hash = new.context.room_variables_hash.or(has_variables.then_some(super::wired_menu::HASH));
            Some(new)
        };
        self.boxes.extend(known.or_else(new));
    }

    pub fn added(&self) -> &[(usize, Furni)] {
        &self.added
    }

    pub fn use_furni(&self, out: &mut impl Sink, id: i32) -> Result<bool, String> {
        let Some(def) = self.boxes.iter().find(|d| d.id == id) else { return self.contracts.use_furni(out, id) };
        out.send(def.kind().event(), |w| def.write(w))?;
        Ok(true)
    }

    pub fn update(&mut self, out: &mut impl Sink, composer: &str, r: &mut Reader) -> Result<(), String> {
        let Some(kind) =
            [WiredKind::Trigger, WiredKind::Action, WiredKind::Condition, WiredKind::Addon, WiredKind::Selector, WiredKind::Variable]
                .into_iter()
                .find(|k| k.update_composer() == composer)
        else {
            return Ok(());
        };
        let Ok(update) = parse_wired_update(r, kind) else { return Ok(()) };
        let Some(def) = self.boxes.iter_mut().find(|d| d.id == update.id && d.kind() == kind) else { return Ok(()) };
        def.int_params = update.int_params;
        def.variable_ids = update.variable_ids;
        def.string_param = update.string_param;
        def.stuff_ids = update.stuff_ids;
        def.stuff_ids2 = update.stuff_ids2;
        if let (Specifics::Action { delay_in_pulses }, UpdateExtra::Delay(delay)) = (&mut def.specifics, update.extra) {
            *delay_in_pulses = delay;
        }
        out.send("WiredSaveSuccess", |_| {})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::WiredUpdate;
    use proto::wire::Writer;

    #[derive(Default)]
    struct Recorder(Vec<(String, Vec<u8>)>);

    impl Sink for Recorder {
        fn send(&mut self, name: &str, body: impl FnOnce(&mut Writer)) -> Result<(), String> {
            let mut bytes = Vec::new();
            let mut w = Writer::begin(&mut bytes, 0);
            body(&mut w);
            w.finish();
            self.0.push((name.into(), bytes[6..].to_vec()));
            Ok(())
        }
    }

    #[test]
    fn wired_boxes_answer_use_with_their_definition_and_store_updates() {
        let furnidata = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":40,"classname":"wf_act_toggle_state"}]},"wallitemtypes":{"furnitype":[]}}"#,
        )
        .unwrap();
        let mut furni = Vec::new();
        let mut wired = DemoWired::place(&furnidata, &mut furni);
        assert_eq!(furni.len(), 1);
        let mut out = Recorder::default();
        assert!(!wired.use_furni(&mut out, 7).unwrap());
        assert!(wired.use_furni(&mut out, FIRST_ID).unwrap());
        assert_eq!(out.0[0].0, "WiredFurniAction");
        let def = proto::messages::parse_wired_definition(&mut Reader::new(&out.0[0].1), WiredKind::Action).unwrap();
        assert_eq!((def.stuff_type_id, def.furni_limit), (40, PICK_LIMIT));
        let update = WiredUpdate {
            id: FIRST_ID,
            int_params: vec![1],
            variable_ids: vec![],
            string_param: String::new(),
            stuff_ids: vec![1001],
            stuff_ids2: vec![],
            extra: UpdateExtra::Delay(4),
            furni_sources: vec![FURNI_SOURCE_FURNI_PICKS_1],
            user_sources: vec![],
        };
        let mut bytes = Vec::new();
        let mut w = Writer::begin(&mut bytes, 0);
        update.write(&mut w);
        w.finish();
        wired.update(&mut out, "UpdateAction", &mut Reader::new(&bytes[6..])).unwrap();
        assert_eq!(out.0.last().unwrap().0, "WiredSaveSuccess");
        assert_eq!(wired.boxes[0].int_params, vec![1]);
        assert_eq!(wired.boxes[0].specifics, Specifics::Action { delay_in_pulses: 4 });
    }
}
