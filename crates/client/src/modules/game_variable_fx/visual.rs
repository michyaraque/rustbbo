use std::rc::Rc;

use ahash::AHashMap;
use proto::messages::fx_extra;

use super::color::{Extra, js_int, parse_number};
use super::model::ConfigData;

const STATUS_BAR_STYLES: i32 = 24;

pub fn style_defined(category_id: i32, style_id: i32) -> bool {
    let styles = match category_id {
        0 => 4,
        1 => 5,
        2 => 2,
        3 => STATUS_BAR_STYLES,
        4 => 3,
        5 => 3,
        _ => 0,
    };
    (0..styles).contains(&style_id)
}

pub fn stack_order(extra: &Extra) -> i32 {
    parse_number(fx_extra(extra, "stack_order")).map_or(0, js_int)
}

#[derive(Default)]
pub struct VisualConfigs {
    configs: AHashMap<i32, (Rc<ConfigData>, u32)>,
    update_id: u32,
}

impl VisualConfigs {
    pub fn upsert(&mut self, id: i32, config: ConfigData) {
        self.update_id += 1;
        self.configs.insert(id, (Rc::new(config), self.update_id));
    }

    pub fn remove(&mut self, id: i32) {
        if self.configs.remove(&id).is_some() {
            self.update_id += 1;
        }
    }

    pub fn get(&self, id: i32) -> Option<Rc<ConfigData>> {
        self.configs.get(&id).map(|(c, _)| c.clone())
    }

    pub fn config_update_id(&self, id: i32) -> u32 {
        self.configs.get(&id).map_or(0, |(_, u)| *u)
    }

    pub fn update_id(&self) -> u32 {
        self.update_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_follow_the_preview_definitions() {
        assert!(style_defined(3, 23));
        assert!(!style_defined(3, 24));
        assert!(style_defined(0, 3));
        assert!(!style_defined(2, 2));
        assert!(!style_defined(9, 0));
    }

    #[test]
    fn stack_order_reads_the_extra() {
        assert_eq!(stack_order(&[("stack_order".into(), "7".into())]), 7);
        assert_eq!(stack_order(&[]), 0);
    }
}
