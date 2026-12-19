use super::{list, strings, write_strings};
use crate::wire::{Reader, WireResult, Writer};

const ROOM_VARIABLES_LIST: i32 = 0;
const FURNI_VARIABLE_INFO: i32 = 1;
const USER_VARIABLE_INFO: i32 = 2;
const GLOBAL_VARIABLE_INFO: i32 = 3;
const REFERENCE_VARIABLES_LIST: i32 = 4;
const RULESET_VARIABLES: i32 = 5;
const REFERENCE_PLACEHOLDER_LIST: i32 = 6;
const TEXT_PLACEHOLDERS: i32 = 7;
const VARIABLE_LEADERBOARD: i32 = 8;
const GROUP_LIST: i32 = 9;
const UI_INPUT_PATHS: i32 = 10;
const CONTEXT_MENU_LIST: i32 = 11;
const SPEECH_VISIBILITY: i32 = 12;
const EFFECT_IDS: i32 = 13;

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
pub struct ContextMenuEntry {
    pub id: i32,
    pub name: String,
    pub for_users: bool,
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
    pub groups: Option<Vec<(i32, String)>>,
    pub ui_input_paths: Option<Vec<String>>,
    pub context_menus: Option<Vec<ContextMenuEntry>>,
    pub speech_visibility: Option<bool>,
    pub effect_ids: Vec<i32>,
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
                GROUP_LIST => c.groups = Some(list(r, |r| Ok((r.int()?, r.string()?)))?),
                UI_INPUT_PATHS => c.ui_input_paths = Some(strings(r)?),
                CONTEXT_MENU_LIST => {
                    c.context_menus = Some(list(r, |r| Ok(ContextMenuEntry { id: r.int()?, name: r.string()?, for_users: r.bool()? }))?)
                }
                SPEECH_VISIBILITY => c.speech_visibility = Some(r.bool()?),
                EFFECT_IDS => {
                    for _ in 0..r.int()?.max(0) {
                        c.effect_ids.push(r.int()?);
                    }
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
            self.groups.is_some(),
            self.ui_input_paths.is_some(),
            self.context_menus.is_some(),
            self.speech_visibility.is_some(),
            !self.effect_ids.is_empty(),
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
        if let Some(groups) = &self.groups {
            w.int(GROUP_LIST).int(groups.len() as i32);
            for (id, name) in groups {
                w.int(*id).str(name);
            }
        }
        if let Some(paths) = &self.ui_input_paths {
            w.int(UI_INPUT_PATHS);
            write_strings(w, paths);
        }
        if let Some(menus) = &self.context_menus {
            w.int(CONTEXT_MENU_LIST).int(menus.len() as i32);
            for m in menus {
                w.int(m.id).str(&m.name).bool(m.for_users);
            }
        }
        if let Some(visible) = self.speech_visibility {
            w.int(SPEECH_VISIBILITY).bool(visible);
        }
        if !self.effect_ids.is_empty() {
            w.int(EFFECT_IDS).int(self.effect_ids.len() as i32);
            for id in &self.effect_ids {
                w.int(*id);
            }
        }
    }
}
