use proto::messages::{DimmerPreset, RoomDimmerPresets, RoomDimmerSavePreset};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Save {
    Keep,
    Apply,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Setting {
    pub effect: i32,
    pub color: u32,
    pub brightness: i32,
    pub keeps_furni_lights: bool,
}

#[derive(Debug)]
pub struct Presets {
    pub item_id: i32,
    pub is_on: bool,
    selected: usize,
    list: Vec<DimmerPreset>,
}

impl Presets {
    pub fn new(message: RoomDimmerPresets) -> Self {
        let selected = usize::try_from(message.selected - 1).unwrap_or(0);
        Self { item_id: message.item_id, is_on: message.is_on, selected, list: message.presets }
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn select(&mut self, index: usize) -> Option<Setting> {
        let preset = self.list.get(index)?;
        self.selected = index;
        Some(Setting {
            effect: preset.effect,
            color: preset.color,
            brightness: preset.brightness,
            keeps_furni_lights: preset.keeps_furni_lights,
        })
    }

    pub fn store(&mut self, setting: Setting, save: Save) -> Option<RoomDimmerSavePreset> {
        if !self.is_on {
            return None;
        }
        let preset = self.list.get_mut(self.selected)?;
        let Setting { effect, color, brightness, keeps_furni_lights } = setting;
        let edited = DimmerPreset { id: preset.id, effect, color, brightness, keeps_furni_lights };
        if edited == *preset && save == Save::Keep {
            return None;
        }
        *preset = edited;
        let sent = DimmerPreset { id: self.selected as i32 + 1, ..edited };
        Some(RoomDimmerSavePreset { preset: sent, apply: save == Save::Apply, item_id: self.item_id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn presets(is_on: bool) -> Presets {
        let preset = |id| DimmerPreset { id, effect: 1, color: 0x74F5F5, brightness: 255, keeps_furni_lights: false };
        Presets::new(RoomDimmerPresets { selected: 2, presets: vec![preset(1), preset(2), preset(3)], is_on, item_id: 8 })
    }

    #[test]
    fn only_changed_or_applied_presets_are_saved() {
        let mut presets = presets(true);
        let setting = presets.select(1).unwrap();
        assert_eq!(presets.store(setting, Save::Keep), None);
        let applied = presets.store(setting, Save::Apply).unwrap();
        assert_eq!((applied.preset.id, applied.apply, applied.item_id), (2, true, 8));
        let darker = Setting { brightness: 90, ..setting };
        assert_eq!(presets.store(darker, Save::Keep).map(|save| (save.preset.brightness, save.apply)), Some((90, false)));
        assert_eq!(presets.store(darker, Save::Keep), None);
        assert_eq!(presets.select(1), Some(darker));
        assert_eq!(presets.select(3), None);
        assert_eq!(presets.selected(), 1);
    }

    #[test]
    fn nothing_is_saved_while_the_dimmer_is_off() {
        let mut presets = presets(false);
        let setting = presets.select(0).unwrap();
        assert_eq!(presets.store(setting, Save::Apply), None);
    }
}
