use super::{WiredVariable, list, strings, write_strings};
use crate::wire::{Reader, WireResult, Writer};

pub const INSPECTION_TYPE_FURNI: i32 = 0;
pub const INSPECTION_TYPE_USER: i32 = 1;
pub const INSPECTION_TYPE_GLOBAL: i32 = -10;

pub const MENU_ERROR_OBJECT_NOT_FOUND: i16 = 0;
pub const MENU_ERROR_RATE_LIMITED: i16 = 7;

pub const VARIABLE_ACTION_SET_VALUE: i32 = 0;
pub const VARIABLE_ACTION_CREATE: i32 = 1;
pub const VARIABLE_ACTION_DELETE: i32 = 2;

pub const LOG_LIST_TYPE_CHEST: i32 = 0;
pub const LOG_LIST_TYPE_ROOM: i32 = 1;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WiredRoomStats {
    pub execution_cost: f64,
    pub execution_cost_cap: f64,
    pub is_heavy: bool,
    pub floor_item_count: i32,
    pub floor_item_cap: i32,
    pub wall_item_count: i32,
    pub wall_item_cap: i32,
    pub permanent_furni_variables: i32,
    pub max_permanent_furni_variables: i32,
    pub permanent_user_variables: i32,
    pub max_permanent_user_variables: i32,
    pub permanent_global_variables: i32,
    pub max_permanent_global_variables: i32,
}

impl WiredRoomStats {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            execution_cost: r.double()?,
            execution_cost_cap: r.double()?,
            is_heavy: r.bool()?,
            floor_item_count: r.int()?,
            floor_item_cap: r.int()?,
            wall_item_count: r.int()?,
            wall_item_cap: r.int()?,
            permanent_furni_variables: r.int()?,
            max_permanent_furni_variables: r.int()?,
            permanent_user_variables: r.int()?,
            max_permanent_user_variables: r.int()?,
            permanent_global_variables: r.int()?,
            max_permanent_global_variables: r.int()?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.double(self.execution_cost).double(self.execution_cost_cap).bool(self.is_heavy);
        for v in [
            self.floor_item_count,
            self.floor_item_cap,
            self.wall_item_count,
            self.wall_item_cap,
            self.permanent_furni_variables,
            self.max_permanent_furni_variables,
            self.permanent_user_variables,
            self.max_permanent_user_variables,
            self.permanent_global_variables,
            self.max_permanent_global_variables,
        ] {
            w.int(v);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredErrorData {
    pub error_id: i32,
    pub error_name: String,
    pub category: String,
    pub throw_count: i32,
    pub ms_since_last_occurrence: i64,
}

impl WiredErrorData {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            error_id: r.int()?,
            error_name: r.string()?,
            category: r.string()?,
            throw_count: r.int()?,
            ms_since_last_occurrence: r.long()?,
        })
    }
}

pub fn parse_wired_error_logs(r: &mut Reader) -> WireResult<Vec<WiredErrorData>> {
    list(r, WiredErrorData::parse)
}

pub fn write_wired_error_logs(w: &mut Writer, errors: &[WiredErrorData]) {
    w.int(errors.len() as i32);
    for e in errors {
        w.int(e.error_id).str(&e.error_name).str(&e.category).int(e.throw_count).long(e.ms_since_last_occurrence);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredRoomSettings {
    pub modify_permission_mask: i32,
    pub read_permission_mask: i32,
    pub timezone: String,
}

impl WiredRoomSettings {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { modify_permission_mask: r.int()?, read_permission_mask: r.int()?, timezone: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.modify_permission_mask).int(self.read_permission_mask).str(&self.timezone);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredObjectInspection {
    pub kind: i32,
    pub object_id: i32,
    pub user_index: i32,
    pub values: Vec<(String, i32)>,
    pub configured_in_wireds: Option<Vec<i32>>,
}

impl WiredObjectInspection {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let kind = r.int()?;
        let object_id = if kind == INSPECTION_TYPE_FURNI { r.int()? } else { 0 };
        let user_index = if kind == INSPECTION_TYPE_USER { r.int()? } else { 0 };
        let values = list(r, |r| Ok((r.string()?, r.int()?)))?;
        let configured_in_wireds = if kind == INSPECTION_TYPE_FURNI { Some(list(r, |r| r.int())?) } else { None };
        Ok(Self { kind, object_id, user_index, values, configured_in_wireds })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.kind);
        match self.kind {
            INSPECTION_TYPE_FURNI => {
                w.int(self.object_id);
            }
            INSPECTION_TYPE_USER => {
                w.int(self.user_index);
            }
            _ => {}
        }
        w.int(self.values.len() as i32);
        for (id, value) in &self.values {
            w.str(id).int(*value);
        }
        if self.kind == INSPECTION_TYPE_FURNI {
            super::write_ints(w, self.configured_in_wireds.as_deref().unwrap_or_default());
        }
    }

    pub fn value(&self, variable_id: &str) -> Option<i32> {
        self.values.iter().find(|(id, _)| id == variable_id).map(|&(_, v)| v)
    }

    pub fn holds(&self, variable_id: &str) -> bool {
        self.value(variable_id).is_some()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredVariablesDiffs {
    pub all_variables_hash: i32,
    pub is_last_chunk: bool,
    pub removed: Vec<String>,
    pub added_or_updated: Vec<(WiredVariable, i32)>,
}

impl WiredVariablesDiffs {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let all_variables_hash = r.int()?;
        let is_last_chunk = r.bool()?;
        let removed = strings(r)?;
        let added_or_updated = list(r, |r| {
            let hash = r.int()?;
            Ok((WiredVariable::parse(r)?, hash))
        })?;
        Ok(Self { all_variables_hash, is_last_chunk, removed, added_or_updated })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.all_variables_hash).bool(self.is_last_chunk);
        write_strings(w, &self.removed);
        w.int(self.added_or_updated.len() as i32);
        for (variable, hash) in &self.added_or_updated {
            w.int(*hash);
            variable.write(w);
        }
    }
}

pub fn write_variable_hashes<'a>(w: &mut Writer, hashes: impl ExactSizeIterator<Item = (&'a str, i32)>) {
    w.int(hashes.len() as i32);
    for (id, hash) in hashes {
        w.str(id).int(hash);
    }
}

pub fn parse_variable_hashes(r: &mut Reader) -> WireResult<Vec<(String, i32)>> {
    list(r, |r| Ok((r.string()?, r.int()?)))
}

pub fn parse_all_variable_holders(r: &mut Reader) -> WireResult<super::VariableHolders> {
    r.int()?;
    let variable = WiredVariable::parse(r)?;
    let holders = list(r, |r| Ok((r.int()?, r.int()?)))?;
    Ok(super::VariableHolders { variable, holders })
}

pub fn write_all_variable_holders(w: &mut Writer, holders: &super::VariableHolders) {
    w.int(0);
    holders.variable.write(w);
    w.int(holders.holders.len() as i32);
    for &(id, value) in &holders.holders {
        w.int(id).int(value);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredTransactionInfo {
    pub transaction_id: i64,
    pub flat_id: i32,
    pub transaction_type: i32,
    pub definition_info: String,
    pub user_id: i32,
    pub user_name: String,
    pub timestamp: i64,
    pub readable_timestamp: String,
    pub chest_count: i32,
    pub withdraw_furni_count: i32,
    pub deposit_furni_count: i32,
    pub withdraw_coins_count: i32,
    pub deposit_coins_count: i32,
}

impl WiredTransactionInfo {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            transaction_id: r.long()?,
            flat_id: r.int()?,
            transaction_type: r.int()?,
            definition_info: r.string()?,
            user_id: r.int()?,
            user_name: r.string()?,
            timestamp: r.long()?,
            readable_timestamp: r.string()?,
            chest_count: r.int()?,
            withdraw_furni_count: r.int()?,
            deposit_furni_count: r.int()?,
            withdraw_coins_count: r.int()?,
            deposit_coins_count: r.int()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.long(self.transaction_id).int(self.flat_id).int(self.transaction_type).str(&self.definition_info);
        w.int(self.user_id).str(&self.user_name).long(self.timestamp).str(&self.readable_timestamp);
        w.int(self.chest_count).int(self.withdraw_furni_count).int(self.deposit_furni_count);
        w.int(self.withdraw_coins_count).int(self.deposit_coins_count);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredTransactionLogList {
    pub list_type: i32,
    pub list_id: i64,
    pub total_logs: i32,
    pub current_page: i32,
    pub amount: i32,
    pub logs: Vec<WiredTransactionInfo>,
}

impl WiredTransactionLogList {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            list_type: r.int()?,
            list_id: r.long()?,
            total_logs: r.int()?,
            current_page: r.int()?,
            amount: r.int()?,
            logs: list(r, WiredTransactionInfo::parse)?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.list_type).long(self.list_id).int(self.total_logs).int(self.current_page).int(self.amount);
        w.int(self.logs.len() as i32);
        for log in &self.logs {
            log.write(w);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredLogEntry {
    pub id: i64,
    pub level: i8,
    pub source: i8,
    pub message: String,
    pub timestamp: i64,
    pub timestamp_text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredLogPage {
    pub total_entries: i32,
    pub current_page: i32,
    pub amount: i32,
    pub entries: Vec<WiredLogEntry>,
    pub level_filter: i32,
    pub source_filter: i32,
    pub query: Option<String>,
}

impl WiredLogPage {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (total_entries, current_page, amount) = (r.int()?, r.int()?, r.int()?);
        let entries = list(r, |r| {
            Ok(WiredLogEntry {
                id: r.long()?,
                level: r.byte()?,
                source: r.byte()?,
                message: r.string()?,
                timestamp: r.long()?,
                timestamp_text: r.string()?,
            })
        })?;
        let level_filter = if r.bool()? { i32::from(r.byte()?) } else { -1 };
        let source_filter = if r.bool()? { i32::from(r.byte()?) } else { -1 };
        let query = if r.bool()? { Some(r.string()?) } else { None };
        Ok(Self { total_entries, current_page, amount, entries, level_filter, source_filter, query })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.total_entries).int(self.current_page).int(self.amount).int(self.entries.len() as i32);
        for e in &self.entries {
            w.long(e.id).byte(e.level).byte(e.source).str(&e.message).long(e.timestamp).str(&e.timestamp_text);
        }
        for filter in [self.level_filter, self.source_filter] {
            match filter {
                -1 => w.bool(false),
                f => w.bool(true).byte(f as i8),
            };
        }
        match &self.query {
            Some(q) => w.bool(true).str(q),
            None => w.bool(false),
        };
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VariableStorage {
    pub variable_id: Option<String>,
    pub value: i32,
    pub creation_time: i64,
    pub creation_time_text: String,
    pub last_update_time: i64,
    pub last_update_time_text: String,
}

impl VariableStorage {
    fn parse(r: &mut Reader, with_id: bool) -> WireResult<Self> {
        Ok(Self {
            variable_id: if with_id { Some(r.string()?) } else { None },
            value: r.int()?,
            creation_time: r.long()?,
            creation_time_text: r.string()?,
            last_update_time: r.long()?,
            last_update_time_text: r.string()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        if let Some(id) = &self.variable_id {
            w.str(id);
        }
        w.int(self.value).long(self.creation_time).str(&self.creation_time_text).long(self.last_update_time).str(&self.last_update_time_text);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VariableOwner {
    pub entity_type: i32,
    pub entity_id: i32,
    pub entity_name: String,
    pub storage: VariableStorage,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VariableOwnersPage {
    pub variable_id: String,
    pub total_entries: i32,
    pub current_page: i32,
    pub amount: i32,
    pub owners: Vec<VariableOwner>,
    pub user_type_filter: i32,
    pub sort_type_filter: i32,
}

impl VariableOwnersPage {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let variable_id = r.string()?;
        let (total_entries, current_page, amount) = (r.int()?, r.int()?, r.int()?);
        let owners = list(r, |r| {
            Ok(VariableOwner { entity_type: r.int()?, entity_id: r.int()?, entity_name: r.string()?, storage: VariableStorage::parse(r, false)? })
        })?;
        Ok(Self { variable_id, total_entries, current_page, amount, owners, user_type_filter: r.int()?, sort_type_filter: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.variable_id).int(self.total_entries).int(self.current_page).int(self.amount).int(self.owners.len() as i32);
        for o in &self.owners {
            w.int(o.entity_type).int(o.entity_id).str(&o.entity_name);
            o.storage.write(w);
        }
        w.int(self.user_type_filter).int(self.sort_type_filter);
    }
}

pub const ENTITY_TYPE_USER: i32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PermanentVariables {
    pub entity_type: i32,
    pub entity_id: i32,
    pub entity_name: String,
    pub entity_figure: String,
    pub owner_id: i32,
    pub owner_name: String,
    pub owner_figure: String,
    pub storage: Vec<VariableStorage>,
}

impl PermanentVariables {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (entity_type, entity_id, entity_name, entity_figure) = (r.int()?, r.int()?, r.string()?, r.string()?);
        let (owner_id, owner_name, owner_figure) =
            if entity_type != ENTITY_TYPE_USER { (r.int()?, r.string()?, r.string()?) } else { (0, String::new(), String::new()) };
        let storage = list(r, |r| VariableStorage::parse(r, true))?;
        Ok(Self { entity_type, entity_id, entity_name, entity_figure, owner_id, owner_name, owner_figure, storage })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.entity_type).int(self.entity_id).str(&self.entity_name).str(&self.entity_figure);
        if self.entity_type != ENTITY_TYPE_USER {
            w.int(self.owner_id).str(&self.owner_name).str(&self.owner_figure);
        }
        w.int(self.storage.len() as i32);
        for s in &self.storage {
            s.write(w);
        }
    }

    pub fn holds(&self, variable_id: &str) -> bool {
        self.storage.iter().any(|s| s.variable_id.as_deref() == Some(variable_id))
    }
}
