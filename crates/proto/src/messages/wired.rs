use crate::wire::{Reader, WireResult, Writer};

pub const FURNI_SOURCE_FURNI_PICKS_1: i32 = 100;
pub const FURNI_SOURCE_FURNI_PICKS_2: i32 = 101;
pub const FURNI_SOURCE_SNAPSHOT: i32 = 110;

const ROOM_VARIABLES_LIST: i32 = 0;
const FURNI_VARIABLE_INFO: i32 = 1;
const USER_VARIABLE_INFO: i32 = 2;
const GLOBAL_VARIABLE_INFO: i32 = 3;
const REFERENCE_VARIABLES_LIST: i32 = 4;
const RULESET_VARIABLES: i32 = 5;
const REFERENCE_PLACEHOLDER_LIST: i32 = 6;
const TEXT_PLACEHOLDERS: i32 = 7;
const VARIABLE_LEADERBOARD: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WiredKind {
    Trigger,
    Action,
    Condition,
    Addon,
    Selector,
    Variable,
}

impl WiredKind {
    pub fn from_event(name: &str) -> Option<Self> {
        Some(match name {
            "WiredFurniTrigger" => Self::Trigger,
            "WiredFurniAction" => Self::Action,
            "WiredFurniCondition" => Self::Condition,
            "WiredFurniAddon" => Self::Addon,
            "WiredFurniSelector" => Self::Selector,
            "WiredFurniVariable" => Self::Variable,
            _ => return None,
        })
    }

    pub fn event(self) -> &'static str {
        match self {
            Self::Trigger => "WiredFurniTrigger",
            Self::Action => "WiredFurniAction",
            Self::Condition => "WiredFurniCondition",
            Self::Addon => "WiredFurniAddon",
            Self::Selector => "WiredFurniSelector",
            Self::Variable => "WiredFurniVariable",
        }
    }

    pub fn update_composer(self) -> &'static str {
        match self {
            Self::Trigger => "UpdateTrigger",
            Self::Action => "UpdateAction",
            Self::Condition => "UpdateCondition",
            Self::Addon => "UpdateAddon",
            Self::Selector => "UpdateSelector",
            Self::Variable => "UpdateVariable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantifierType {
    None,
    Furni,
    Users,
    Variables,
    Other(i8),
}

impl QuantifierType {
    fn from_byte(v: i8) -> Self {
        match v {
            0 => Self::None,
            1 => Self::Furni,
            2 => Self::Users,
            3 => Self::Variables,
            other => Self::Other(other),
        }
    }

    fn byte(self) -> i8 {
        match self {
            Self::None => 0,
            Self::Furni => 1,
            Self::Users => 2,
            Self::Variables => 3,
            Self::Other(v) => v,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Specifics {
    Trigger,
    Action { delay_in_pulses: i32 },
    Condition { quantifier_code: i32, quantifier_type: QuantifierType, invert: bool },
    Addon,
    Selector { filter: bool, invert: bool },
    Variable,
}

impl Specifics {
    pub fn kind(self) -> WiredKind {
        match self {
            Self::Trigger => WiredKind::Trigger,
            Self::Action { .. } => WiredKind::Action,
            Self::Condition { .. } => WiredKind::Condition,
            Self::Addon => WiredKind::Addon,
            Self::Selector { .. } => WiredKind::Selector,
            Self::Variable => WiredKind::Variable,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputSources {
    pub allowed_furni: Vec<Vec<i32>>,
    pub allowed_users: Vec<Vec<i32>>,
    pub default_furni: Vec<i32>,
    pub default_users: Vec<i32>,
}

fn ints(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

fn strings(r: &mut Reader) -> WireResult<Vec<String>> {
    (0..r.int()?.max(0)).map(|_| r.string()).collect()
}

fn list<T>(r: &mut Reader, mut item: impl FnMut(&mut Reader) -> WireResult<T>) -> WireResult<Vec<T>> {
    (0..r.int()?.max(0)).map(|_| item(r)).collect()
}

fn write_ints(w: &mut Writer, values: &[i32]) {
    w.int(values.len() as i32);
    for &v in values {
        w.int(v);
    }
}

fn write_strings(w: &mut Writer, values: &[String]) {
    w.int(values.len() as i32);
    for v in values {
        w.str(v);
    }
}

impl InputSources {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { allowed_furni: list(r, ints)?, allowed_users: list(r, ints)?, default_furni: ints(r)?, default_users: ints(r)? })
    }

    fn write(&self, w: &mut Writer) {
        for allowed in [&self.allowed_furni, &self.allowed_users] {
            w.int(allowed.len() as i32);
            for sources in allowed {
                write_ints(w, sources);
            }
        }
        write_ints(w, &self.default_furni);
        write_ints(w, &self.default_users);
    }

    fn allows_any(&self, sources: &[i32]) -> bool {
        self.allowed_furni.iter().any(|allowed| allowed.iter().any(|s| sources.contains(s)))
    }

    pub fn allow_furni_selection(&self) -> bool {
        self.allows_any(&[FURNI_SOURCE_FURNI_PICKS_1, FURNI_SOURCE_FURNI_PICKS_2, FURNI_SOURCE_SNAPSHOT])
    }

    pub fn dual_furni_picking(&self) -> bool {
        self.allows_any(&[FURNI_SOURCE_FURNI_PICKS_1, FURNI_SOURCE_SNAPSHOT]) && self.allows_any(&[FURNI_SOURCE_FURNI_PICKS_2])
    }

    pub fn furni_selection_default(&self) -> bool {
        self.default_furni.contains(&FURNI_SOURCE_FURNI_PICKS_1) || self.default_furni.contains(&FURNI_SOURCE_FURNI_PICKS_2)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextConnector {
    pub values: Vec<(i32, String)>,
    pub fallback: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredVariable {
    pub id: String,
    pub variable_type: i32,
    pub name: String,
    pub availability: i32,
    pub target: i32,
    pub always_available: bool,
    pub can_create_and_delete: bool,
    pub has_value: bool,
    pub can_write_value: bool,
    pub can_intercept_changes: bool,
    pub invisible: bool,
    pub requires_execution_context: bool,
    pub can_read_creation_time: bool,
    pub can_read_last_update_time: bool,
    pub text_connector: Option<TextConnector>,
}

impl WiredVariable {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, variable_type, name, availability, target) = (r.string()?, r.int()?, r.string()?, r.int()?, r.int()?);
        let flags = [r.bool()?, r.bool()?, r.bool()?, r.bool()?, r.bool()?, r.bool()?, r.bool()?, r.bool()?, r.bool()?];
        let text_connector = if r.bool()? {
            let values = list(r, |r| Ok((r.int()?, r.string()?)))?;
            let fallback = if r.bool()? { Some(r.string()?) } else { None };
            Some(TextConnector { values, fallback })
        } else {
            None
        };
        Ok(Self {
            id,
            variable_type,
            name,
            availability,
            target,
            always_available: flags[0],
            can_create_and_delete: flags[1],
            has_value: flags[2],
            can_write_value: flags[3],
            can_intercept_changes: flags[4],
            invisible: flags[5],
            requires_execution_context: flags[6],
            can_read_creation_time: flags[7],
            can_read_last_update_time: flags[8],
            text_connector,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.id).int(self.variable_type).str(&self.name).int(self.availability).int(self.target);
        for flag in [
            self.always_available,
            self.can_create_and_delete,
            self.has_value,
            self.can_write_value,
            self.can_intercept_changes,
            self.invisible,
            self.requires_execution_context,
            self.can_read_creation_time,
            self.can_read_last_update_time,
        ] {
            w.bool(flag);
        }
        match &self.text_connector {
            None => {
                w.bool(false);
            }
            Some(c) => {
                w.bool(true).int(c.values.len() as i32);
                for (k, v) in &c.values {
                    w.int(*k).str(v);
                }
                match &c.fallback {
                    Some(f) => w.bool(true).str(f),
                    None => w.bool(false),
                };
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VariableHolders {
    pub variable: WiredVariable,
    pub holders: Vec<(i32, i32)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VariableValue {
    pub variable: WiredVariable,
    pub value: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedVariable {
    pub room_id: i32,
    pub room_name: String,
    pub variable: WiredVariable,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedPlaceholder {
    pub room_id: i32,
    pub room_name: String,
    pub placeholder_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextPlaceholders {
    pub placeholder_names: Vec<String>,
    pub capturer_names: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeaderboardChoice {
    pub variable_id: String,
    pub technical_name: String,
    pub persistent: bool,
    pub has_value: bool,
    pub applicable_level_up_count: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeaderboardContext {
    pub overlay_instance_id: i32,
    pub tile: (i32, i32),
    pub total_candidate_count: i32,
    pub choices: Vec<LeaderboardChoice>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredContext {
    pub room_variables_hash: Option<i32>,
    pub furni_variable: Option<VariableHolders>,
    pub user_variable: Option<VariableHolders>,
    pub global_variable: Option<VariableValue>,
    pub reference_variables: Option<Vec<SharedVariable>>,
    pub ruleset_variables: Option<Vec<WiredVariable>>,
    pub reference_placeholders: Option<Vec<SharedPlaceholder>>,
    pub text_placeholders: Option<TextPlaceholders>,
    pub leaderboard: Option<LeaderboardContext>,
}

fn holders(r: &mut Reader) -> WireResult<VariableHolders> {
    Ok(VariableHolders { variable: WiredVariable::parse(r)?, holders: list(r, |r| Ok((r.int()?, r.int()?)))? })
}

impl WiredContext {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut c = Self::default();
        for _ in 0..r.int()?.max(0) {
            match r.int()? {
                ROOM_VARIABLES_LIST => c.room_variables_hash = Some(r.int()?),
                FURNI_VARIABLE_INFO => c.furni_variable = Some(holders(r)?),
                USER_VARIABLE_INFO => c.user_variable = Some(holders(r)?),
                GLOBAL_VARIABLE_INFO => c.global_variable = Some(VariableValue { variable: WiredVariable::parse(r)?, value: r.int()? }),
                REFERENCE_VARIABLES_LIST => {
                    c.reference_variables = Some(list(r, |r| {
                        Ok(SharedVariable { room_id: r.int()?, room_name: r.string()?, variable: WiredVariable::parse(r)? })
                    })?)
                }
                RULESET_VARIABLES => c.ruleset_variables = Some(list(r, WiredVariable::parse)?),
                REFERENCE_PLACEHOLDER_LIST => {
                    c.reference_placeholders = Some(list(r, |r| {
                        Ok(SharedPlaceholder { room_id: r.int()?, room_name: r.string()?, placeholder_name: r.string()? })
                    })?)
                }
                TEXT_PLACEHOLDERS => {
                    c.text_placeholders = Some(TextPlaceholders { placeholder_names: strings(r)?, capturer_names: strings(r)? })
                }
                VARIABLE_LEADERBOARD => {
                    let (overlay_instance_id, x, y, total_candidate_count) = (r.int()?, r.int()?, r.int()?, r.int()?);
                    let choices = list(r, |r| {
                        Ok(LeaderboardChoice {
                            variable_id: r.string()?,
                            technical_name: r.string()?,
                            persistent: r.bool()?,
                            has_value: r.bool()?,
                            applicable_level_up_count: r.int()?,
                        })
                    })?;
                    c.leaderboard = Some(LeaderboardContext { overlay_instance_id, tile: (x, y), total_candidate_count, choices });
                }
                _ => {}
            }
        }
        Ok(c)
    }

    pub fn write(&self, w: &mut Writer) {
        let count = [
            self.room_variables_hash.is_some(),
            self.furni_variable.is_some(),
            self.user_variable.is_some(),
            self.global_variable.is_some(),
            self.reference_variables.is_some(),
            self.ruleset_variables.is_some(),
            self.reference_placeholders.is_some(),
            self.text_placeholders.is_some(),
            self.leaderboard.is_some(),
        ]
        .iter()
        .filter(|p| **p)
        .count();
        w.int(count as i32);
        if let Some(hash) = self.room_variables_hash {
            w.int(ROOM_VARIABLES_LIST).int(hash);
        }
        for (kind, info) in [(FURNI_VARIABLE_INFO, &self.furni_variable), (USER_VARIABLE_INFO, &self.user_variable)] {
            if let Some(info) = info {
                w.int(kind);
                info.variable.write(w);
                w.int(info.holders.len() as i32);
                for (id, value) in &info.holders {
                    w.int(*id).int(*value);
                }
            }
        }
        if let Some(g) = &self.global_variable {
            w.int(GLOBAL_VARIABLE_INFO);
            g.variable.write(w);
            w.int(g.value);
        }
        if let Some(list) = &self.reference_variables {
            w.int(REFERENCE_VARIABLES_LIST).int(list.len() as i32);
            for v in list {
                w.int(v.room_id).str(&v.room_name);
                v.variable.write(w);
            }
        }
        if let Some(list) = &self.ruleset_variables {
            w.int(RULESET_VARIABLES).int(list.len() as i32);
            for v in list {
                v.write(w);
            }
        }
        if let Some(list) = &self.reference_placeholders {
            w.int(REFERENCE_PLACEHOLDER_LIST).int(list.len() as i32);
            for p in list {
                w.int(p.room_id).str(&p.room_name).str(&p.placeholder_name);
            }
        }
        if let Some(t) = &self.text_placeholders {
            w.int(TEXT_PLACEHOLDERS);
            write_strings(w, &t.placeholder_names);
            write_strings(w, &t.capturer_names);
        }
        if let Some(l) = &self.leaderboard {
            w.int(VARIABLE_LEADERBOARD).int(l.overlay_instance_id).int(l.tile.0).int(l.tile.1).int(l.total_candidate_count);
            w.int(l.choices.len() as i32);
            for c in &l.choices {
                w.str(&c.variable_id).str(&c.technical_name).bool(c.persistent).bool(c.has_value).int(c.applicable_level_up_count);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredDefinition {
    pub furni_limit: i32,
    pub stuff_ids: Vec<i32>,
    pub stuff_ids2: Vec<i32>,
    pub stuff_type_id: i32,
    pub id: i32,
    pub string_param: String,
    pub int_params: Vec<i32>,
    pub variable_ids: Vec<String>,
    pub furni_sources: Vec<i32>,
    pub user_sources: Vec<i32>,
    pub code: i32,
    pub specifics: Specifics,
    pub advanced_mode: bool,
    pub input_sources: InputSources,
    pub allow_wall_furni: bool,
    pub context: WiredContext,
    pub default_int_params: Vec<i32>,
}

pub fn parse_wired_definition(r: &mut Reader, kind: WiredKind) -> WireResult<WiredDefinition> {
    let furni_limit = r.int()?;
    let (stuff_ids, stuff_ids2) = (ints(r)?, ints(r)?);
    let (stuff_type_id, id, string_param) = (r.int()?, r.int()?, r.string()?);
    let (int_params, variable_ids, furni_sources, user_sources) = (ints(r)?, strings(r)?, ints(r)?, ints(r)?);
    let code = r.int()?;
    let mut specifics = match kind {
        WiredKind::Trigger => Specifics::Trigger,
        WiredKind::Action => Specifics::Action { delay_in_pulses: r.int()? },
        WiredKind::Condition => Specifics::Condition { quantifier_code: r.int()?, quantifier_type: QuantifierType::None, invert: false },
        WiredKind::Addon => Specifics::Addon,
        WiredKind::Selector => Specifics::Selector { filter: r.bool()?, invert: r.bool()? },
        WiredKind::Variable => Specifics::Variable,
    };
    let (advanced_mode, input_sources, allow_wall_furni) = (r.bool()?, InputSources::parse(r)?, r.bool()?);
    if let Specifics::Condition { quantifier_type, invert, .. } = &mut specifics {
        *quantifier_type = QuantifierType::from_byte(r.byte()?);
        *invert = r.bool()?;
    }
    let context = WiredContext::parse(r)?;
    let default_int_params = ints(r)?;
    Ok(WiredDefinition {
        furni_limit,
        stuff_ids,
        stuff_ids2,
        stuff_type_id,
        id,
        string_param,
        int_params,
        variable_ids,
        furni_sources,
        user_sources,
        code,
        specifics,
        advanced_mode,
        input_sources,
        allow_wall_furni,
        context,
        default_int_params,
    })
}

impl WiredDefinition {
    pub fn kind(&self) -> WiredKind {
        self.specifics.kind()
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.furni_limit);
        write_ints(w, &self.stuff_ids);
        write_ints(w, &self.stuff_ids2);
        w.int(self.stuff_type_id).int(self.id).str(&self.string_param);
        write_ints(w, &self.int_params);
        write_strings(w, &self.variable_ids);
        write_ints(w, &self.furni_sources);
        write_ints(w, &self.user_sources);
        w.int(self.code);
        match self.specifics {
            Specifics::Action { delay_in_pulses } => {
                w.int(delay_in_pulses);
            }
            Specifics::Condition { quantifier_code, .. } => {
                w.int(quantifier_code);
            }
            Specifics::Selector { filter, invert } => {
                w.bool(filter).bool(invert);
            }
            Specifics::Trigger | Specifics::Addon | Specifics::Variable => {}
        }
        w.bool(self.advanced_mode);
        self.input_sources.write(w);
        w.bool(self.allow_wall_furni);
        if let Specifics::Condition { quantifier_type, invert, .. } = self.specifics {
            w.byte(quantifier_type.byte()).bool(invert);
        }
        self.context.write(w);
        write_ints(w, &self.default_int_params);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateExtra {
    None,
    Delay(i32),
    Quantifier(i32),
    Selector { filter: bool, invert: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredUpdate {
    pub id: i32,
    pub int_params: Vec<i32>,
    pub variable_ids: Vec<String>,
    pub string_param: String,
    pub stuff_ids: Vec<i32>,
    pub stuff_ids2: Vec<i32>,
    pub extra: UpdateExtra,
    pub furni_sources: Vec<i32>,
    pub user_sources: Vec<i32>,
}

impl WiredUpdate {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.id);
        write_ints(w, &self.int_params);
        w.str(&self.string_param);
        write_ints(w, &self.stuff_ids);
        match self.extra {
            UpdateExtra::None => {}
            UpdateExtra::Delay(v) | UpdateExtra::Quantifier(v) => {
                w.int(v);
            }
            UpdateExtra::Selector { filter, invert } => {
                w.bool(filter).bool(invert);
            }
        }
        write_ints(w, &self.furni_sources);
        write_ints(w, &self.user_sources);
        write_strings(w, &self.variable_ids);
        write_ints(w, &self.stuff_ids2);
    }
}

pub fn parse_wired_update(r: &mut Reader, kind: WiredKind) -> WireResult<WiredUpdate> {
    let id = r.int()?;
    let (int_params, string_param, stuff_ids) = (ints(r)?, r.string()?, ints(r)?);
    let extra = match kind {
        WiredKind::Action => UpdateExtra::Delay(r.int()?),
        WiredKind::Condition => UpdateExtra::Quantifier(r.int()?),
        WiredKind::Selector => UpdateExtra::Selector { filter: r.bool()?, invert: r.bool()? },
        WiredKind::Trigger | WiredKind::Addon | WiredKind::Variable => UpdateExtra::None,
    };
    let (furni_sources, user_sources, variable_ids, stuff_ids2) = (ints(r)?, ints(r)?, strings(r)?, ints(r)?);
    Ok(WiredUpdate { id, int_params, variable_ids, string_param, stuff_ids, stuff_ids2, extra, furni_sources, user_sources })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredValidationError {
    pub localization_key: String,
    pub parameters: Vec<(String, String)>,
}

pub fn parse_wired_validation_error(r: &mut Reader) -> WireResult<WiredValidationError> {
    let localization_key = r.string()?;
    let parameters = list(r, |r| Ok((r.string()?, r.string()?)))?;
    Ok(WiredValidationError { localization_key, parameters })
}

impl WiredValidationError {
    pub fn write(&self, w: &mut Writer) {
        w.str(&self.localization_key).int(self.parameters.len() as i32);
        for (k, v) in &self.parameters {
            w.str(k).str(v);
        }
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

    fn variable(id: &str) -> WiredVariable {
        WiredVariable {
            id: id.into(),
            variable_type: 0,
            name: "@points".into(),
            availability: 10,
            target: 1,
            has_value: true,
            can_write_value: true,
            text_connector: Some(TextConnector { values: vec![(1, "one".into())], fallback: Some("many".into()) }),
            ..WiredVariable::default()
        }
    }

    fn definition(specifics: Specifics) -> WiredDefinition {
        WiredDefinition {
            furni_limit: 5,
            stuff_ids: vec![11, 12],
            stuff_ids2: vec![13],
            stuff_type_id: 300,
            id: 77,
            string_param: "hello".into(),
            int_params: vec![1, 2, 0],
            variable_ids: vec!["v1".into()],
            furni_sources: vec![FURNI_SOURCE_FURNI_PICKS_1],
            user_sources: vec![200],
            code: 3,
            specifics,
            advanced_mode: true,
            input_sources: InputSources {
                allowed_furni: vec![vec![FURNI_SOURCE_FURNI_PICKS_1, 0], vec![FURNI_SOURCE_FURNI_PICKS_2]],
                allowed_users: vec![vec![200, 201]],
                default_furni: vec![FURNI_SOURCE_FURNI_PICKS_1],
                default_users: vec![200],
            },
            allow_wall_furni: false,
            context: WiredContext {
                room_variables_hash: Some(9),
                furni_variable: Some(VariableHolders { variable: variable("f"), holders: vec![(11, 4)] }),
                global_variable: Some(VariableValue { variable: variable("g"), value: 8 }),
                reference_variables: Some(vec![SharedVariable { room_id: 2, room_name: "Lab".into(), variable: variable("r") }]),
                ruleset_variables: Some(vec![variable("s")]),
                reference_placeholders: Some(vec![SharedPlaceholder {
                    room_id: 2,
                    room_name: "Lab".into(),
                    placeholder_name: "#name".into(),
                }]),
                text_placeholders: Some(TextPlaceholders { placeholder_names: vec!["#a".into()], capturer_names: vec!["#b".into()] }),
                leaderboard: Some(LeaderboardContext {
                    overlay_instance_id: 4,
                    tile: (3, 5),
                    total_candidate_count: 2,
                    choices: vec![LeaderboardChoice {
                        variable_id: "v1".into(),
                        technical_name: "@points".into(),
                        persistent: true,
                        has_value: true,
                        applicable_level_up_count: 1,
                    }],
                }),
                ..WiredContext::default()
            },
            default_int_params: vec![0, 1, 0],
        }
    }

    #[test]
    fn every_definition_kind_round_trips_with_its_specifics() {
        let cases = [
            Specifics::Trigger,
            Specifics::Action { delay_in_pulses: -100 },
            Specifics::Condition { quantifier_code: 1, quantifier_type: QuantifierType::Users, invert: true },
            Specifics::Addon,
            Specifics::Selector { filter: true, invert: false },
            Specifics::Variable,
        ];
        for specifics in cases {
            let def = definition(specifics);
            let b = body(|w| def.write(w));
            let mut r = Reader::new(&b);
            assert_eq!(parse_wired_definition(&mut r, specifics.kind()).unwrap(), def);
            assert_eq!(r.remaining(), 0);
        }
    }

    #[test]
    fn input_sources_detect_furni_picking_modes() {
        let def = definition(Specifics::Trigger);
        assert!(def.input_sources.allow_furni_selection());
        assert!(def.input_sources.dual_furni_picking());
        assert!(def.input_sources.furni_selection_default());
        let single = InputSources { allowed_furni: vec![vec![FURNI_SOURCE_SNAPSHOT]], ..InputSources::default() };
        assert!(single.allow_furni_selection() && !single.dual_furni_picking() && !single.furni_selection_default());
    }

    #[test]
    fn update_composers_follow_the_reference_field_order() {
        let update = WiredUpdate {
            id: 77,
            int_params: vec![1, 0],
            variable_ids: vec!["0".into()],
            string_param: "hi".into(),
            stuff_ids: vec![11],
            stuff_ids2: vec![12],
            extra: UpdateExtra::Delay(4),
            furni_sources: vec![100],
            user_sources: vec![200],
        };
        let b = body(|w| update.write(w));
        let mut r = Reader::new(&b);
        let head = (r.int().unwrap(), r.int().unwrap(), r.int().unwrap(), r.int().unwrap(), r.string().unwrap());
        assert_eq!(head, (77, 2, 1, 0, "hi".to_string()));
        assert_eq!(parse_wired_update(&mut Reader::new(&b), WiredKind::Action).unwrap(), update);
        let selector = WiredUpdate { extra: UpdateExtra::Selector { filter: true, invert: true }, ..update };
        let b = body(|w| selector.write(w));
        assert_eq!(parse_wired_update(&mut Reader::new(&b), WiredKind::Selector).unwrap(), selector);
    }

    #[test]
    fn validation_error_carries_parameters() {
        let e = WiredValidationError { localization_key: "wiredfurni.error.x".into(), parameters: vec![("count".into(), "3".into())] };
        let b = body(|w| e.write(w));
        assert_eq!(parse_wired_validation_error(&mut Reader::new(&b)).unwrap(), e);
    }
}
