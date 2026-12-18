use std::rc::Rc;

use ahash::AHashMap;
use proto::messages::{FxExtra, VariableFxConfig};

pub const SHOW_ALWAYS: i32 = 0;
pub const SHOW_ON_CHANGE: i32 = 1;
const CHANGE_CREATED: i32 = 1;
const CHANGE_INCREASED: i32 = 2;
const CHANGE_DECREASED: i32 = 4;
const CHANGE_UNCHANGED: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicConfig {
    pub show_mode: i32,
    pub show_on_change_mask: i32,
    pub show_on_mouse_hover: bool,
    pub show_duration: i32,
}

impl LogicConfig {
    pub fn from_message(c: &VariableFxConfig) -> Self {
        Self {
            show_mode: c.show_mode,
            show_on_change_mask: c.show_on_change_mask,
            show_on_mouse_hover: c.show_on_mouse_hover,
            show_duration: c.show_duration,
        }
    }
}

#[derive(Debug, Default)]
pub struct LogicConfigs {
    configs: AHashMap<i32, LogicConfig>,
    update_id: u32,
}

impl LogicConfigs {
    pub fn upsert(&mut self, id: i32, config: LogicConfig) {
        self.update_id += 1;
        self.configs.insert(id, config);
    }

    pub fn remove(&mut self, id: i32) {
        if self.configs.remove(&id).is_some() {
            self.update_id += 1;
        }
    }

    pub fn get(&self, id: i32) -> Option<&LogicConfig> {
        self.configs.get(&id)
    }

    pub fn update_id(&self) -> u32 {
        self.update_id
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatusUpdate {
    pub config_id: i32,
    pub variable_id: String,
    pub value: f64,
    pub override_range: Option<(f64, f64)>,
    pub extra: FxExtra,
    pub is_initialize: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct LogicStatus {
    update: StatusUpdate,
    created_at: f64,
    update_id: u32,
    visible_until: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelEntry {
    pub variable_id: String,
    pub created_at: f64,
    pub update_id: u32,
    pub value: f64,
    pub override_range: Option<(f64, f64)>,
    pub extra: FxExtra,
    pub is_initialize: bool,
    pub invisible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelData {
    pub update_id: u32,
    pub by_config: Vec<(i32, Vec<ModelEntry>)>,
}

#[derive(Debug, Default)]
pub struct HolderLogic {
    statuses: Vec<(i32, Vec<LogicStatus>)>,
    update_counter: u32,
    publish_counter: u32,
    last_config_update: Option<u32>,
    next_change: f64,
    dirty: bool,
    hovered: bool,
    published: Option<Rc<ModelData>>,
}

fn change_mask(old: f64, new: f64) -> i32 {
    if new > old {
        CHANGE_INCREASED
    } else if new < old {
        CHANGE_DECREASED
    } else {
        CHANGE_UNCHANGED
    }
}

impl HolderLogic {
    pub fn published(&self) -> Option<&Rc<ModelData>> {
        self.published.as_ref()
    }

    pub fn is_empty(&self) -> bool {
        self.statuses.is_empty() && self.published.is_none()
    }

    pub fn set_hovered(&mut self, hovered: bool) {
        if self.hovered != hovered {
            self.hovered = hovered;
            self.dirty = true;
        }
    }

    pub fn upsert(&mut self, update: StatusUpdate, now: f64, configs: &LogicConfigs) {
        let config_id = update.config_id;
        let index = match self.statuses.iter().position(|(id, _)| *id == config_id) {
            Some(i) => i,
            None => {
                self.statuses.push((config_id, Vec::new()));
                self.statuses.len() - 1
            }
        };
        self.update_counter += 1;
        let mut status = LogicStatus { update, created_at: now, update_id: self.update_counter, visible_until: 0.0 };
        let list = &mut self.statuses[index].1;
        let mut mask = CHANGE_CREATED;
        match list.iter_mut().find(|s| s.update.variable_id == status.update.variable_id) {
            Some(existing) => {
                mask = change_mask(existing.update.value, status.update.value);
                status.created_at = existing.created_at;
                status.visible_until = existing.visible_until;
                if !status.update.is_initialize {
                    open_window(&mut status, mask, now, configs);
                }
                *existing = status;
            }
            None => {
                if !status.update.is_initialize {
                    open_window(&mut status, mask, now, configs);
                }
                list.push(status);
            }
        }
        self.dirty = true;
    }

    pub fn remove(&mut self, config_id: i32, variable_id: &str) {
        let Some(index) = self.statuses.iter().position(|(id, _)| *id == config_id) else { return };
        let list = &mut self.statuses[index].1;
        let before = list.len();
        list.retain(|s| s.update.variable_id != variable_id);
        if list.len() != before {
            self.dirty = true;
        }
        if list.is_empty() {
            self.statuses.remove(index);
        }
    }

    pub fn captured(&self) -> Vec<StatusUpdate> {
        self.statuses.iter().flat_map(|(_, l)| l.iter().map(|s| StatusUpdate { is_initialize: true, ..s.update.clone() })).collect()
    }

    fn visible(&self, status: &LogicStatus, config: &LogicConfig, now: f64) -> bool {
        if config.show_mode == SHOW_ALWAYS || (config.show_on_mouse_hover && self.hovered) {
            return true;
        }
        config.show_mode == SHOW_ON_CHANGE && status.visible_until > now
    }

    pub fn update_publication(&mut self, now: f64, configs: &LogicConfigs) -> bool {
        if self.statuses.is_empty() && self.published.is_none() {
            self.dirty = false;
            self.next_change = 0.0;
            return false;
        }
        if self.last_config_update != Some(configs.update_id()) {
            self.last_config_update = Some(configs.update_id());
            self.dirty = true;
        }
        if !self.dirty && (self.next_change <= 0.0 || now < self.next_change) {
            return false;
        }
        self.publish(now, configs)
    }

    fn publish(&mut self, now: f64, configs: &LogicConfigs) -> bool {
        let mut by_config: Vec<(i32, Vec<ModelEntry>)> = Vec::new();
        let mut next = 0.0;
        for (config_id, list) in &self.statuses {
            let Some(config) = configs.get(*config_id) else { continue };
            let mut entries = Vec::with_capacity(list.len());
            for s in list {
                let visible = self.visible(s, config, now);
                entries.push(ModelEntry {
                    variable_id: s.update.variable_id.clone(),
                    created_at: s.created_at,
                    update_id: s.update_id,
                    value: s.update.value,
                    override_range: s.update.override_range,
                    extra: s.update.extra.clone(),
                    is_initialize: s.update.is_initialize || !visible,
                    invisible: !visible,
                });
                if visible
                    && config.show_mode == SHOW_ON_CHANGE
                    && (!self.hovered || !config.show_on_mouse_hover)
                    && s.visible_until > now
                    && (next <= 0.0 || s.visible_until < next)
                {
                    next = s.visible_until;
                }
            }
            if !entries.is_empty() {
                by_config.push((*config_id, entries));
            }
        }
        let data = (!by_config.is_empty()).then(|| {
            self.publish_counter += 1;
            Rc::new(ModelData { update_id: self.publish_counter, by_config })
        });
        self.dirty = false;
        self.next_change = next;
        if self.published.is_none() && data.is_none() {
            return false;
        }
        self.published = data;
        true
    }
}

fn open_window(status: &mut LogicStatus, mask: i32, now: f64, configs: &LogicConfigs) {
    if let Some(config) = configs.get(status.update.config_id)
        && config.show_mode == SHOW_ON_CHANGE
        && config.show_on_change_mask & mask != 0
    {
        status.visible_until = now + config.show_duration as f64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(value: f64, initialize: bool) -> StatusUpdate {
        StatusUpdate { config_id: 3, variable_id: "@hp".into(), value, override_range: None, extra: Vec::new(), is_initialize: initialize }
    }

    fn configs(mode: i32, mask: i32, hover: bool) -> LogicConfigs {
        let mut c = LogicConfigs::default();
        c.upsert(3, LogicConfig { show_mode: mode, show_on_change_mask: mask, show_on_mouse_hover: hover, show_duration: 1000 });
        c
    }

    #[test]
    fn always_shown_statuses_publish_visible_entries() {
        let c = configs(SHOW_ALWAYS, 0, false);
        let mut h = HolderLogic::default();
        h.upsert(update(5.0, false), 0.0, &c);
        assert!(h.update_publication(0.0, &c));
        let entry = &h.published().unwrap().by_config[0].1[0];
        assert!(!entry.invisible && !entry.is_initialize);
        assert!(!h.update_publication(10.0, &c));
    }

    #[test]
    fn on_change_windows_follow_the_mask_and_expire() {
        let c = configs(SHOW_ON_CHANGE, CHANGE_DECREASED, false);
        let mut h = HolderLogic::default();
        h.upsert(update(5.0, true), 0.0, &c);
        h.update_publication(0.0, &c);
        assert!(h.published().unwrap().by_config[0].1[0].invisible);
        h.upsert(update(6.0, false), 100.0, &c);
        h.update_publication(100.0, &c);
        assert!(h.published().unwrap().by_config[0].1[0].invisible);
        h.upsert(update(2.0, false), 200.0, &c);
        h.update_publication(200.0, &c);
        assert!(!h.published().unwrap().by_config[0].1[0].invisible);
        assert!(!h.update_publication(900.0, &c));
        assert!(h.update_publication(1200.0, &c));
        assert!(h.published().unwrap().by_config[0].1[0].invisible);
    }

    #[test]
    fn hover_reveals_hover_configs() {
        let c = configs(SHOW_ON_CHANGE, 0, true);
        let mut h = HolderLogic::default();
        h.upsert(update(1.0, true), 0.0, &c);
        h.set_hovered(true);
        h.update_publication(0.0, &c);
        assert!(!h.published().unwrap().by_config[0].1[0].invisible);
    }

    #[test]
    fn removing_the_last_status_unpublishes() {
        let c = configs(SHOW_ALWAYS, 0, false);
        let mut h = HolderLogic::default();
        h.upsert(update(1.0, false), 0.0, &c);
        h.update_publication(0.0, &c);
        h.remove(3, "@hp");
        assert!(h.update_publication(1.0, &c));
        assert!(h.published().is_none() && h.is_empty());
    }
}
