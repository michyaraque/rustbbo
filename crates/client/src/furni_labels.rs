use ahash::AHashMap;
use proto::messages::{FurnitureLabel, FurnitureRegion, LabelEntry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelLogic {
    Label,
    Region,
    Other,
}

impl LabelLogic {
    pub fn of(logic_type: &str) -> Self {
        match logic_type {
            "furniture_label" => Self::Label,
            "furniture_region" => Self::Region,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LabelUpdate {
    None,
    Applied,
    LabelChanged,
}

#[derive(Debug, Default)]
struct Buffered {
    label: Option<FurnitureLabel>,
    region: Option<FurnitureRegion>,
}

#[derive(Debug, Default)]
pub struct FurniLabels {
    labels: AHashMap<i32, FurnitureLabel>,
    regions: AHashMap<i32, FurnitureRegion>,
    buffered: AHashMap<i32, Buffered>,
    changed: Vec<i32>,
}

impl FurniLabels {
    pub fn label(&self, id: i32) -> Option<&FurnitureLabel> {
        self.labels.get(&id)
    }

    pub fn region(&self, id: i32) -> Option<&FurnitureRegion> {
        self.regions.get(&id)
    }

    pub fn take_changed(&mut self, out: &mut Vec<i32>) {
        out.clear();
        out.append(&mut self.changed);
    }

    fn apply(&mut self, id: i32, logic: LabelLogic, entry: Option<&LabelEntry>) -> LabelUpdate {
        match entry {
            Some(LabelEntry::Region(region)) => {
                if logic != LabelLogic::Region {
                    if logic == LabelLogic::Label && self.labels.remove(&id).is_some() {
                        return LabelUpdate::LabelChanged;
                    }
                    return LabelUpdate::None;
                }
                if self.regions.get(&id) != Some(region) {
                    self.regions.insert(id, region.clone());
                }
                LabelUpdate::None
            }
            Some(LabelEntry::Label(label)) => {
                if logic != LabelLogic::Label {
                    if logic == LabelLogic::Region {
                        self.regions.remove(&id);
                    }
                    return LabelUpdate::Applied;
                }
                if self.labels.get(&id) == Some(label) {
                    return LabelUpdate::Applied;
                }
                self.labels.insert(id, label.clone());
                LabelUpdate::LabelChanged
            }
            None => {
                match logic {
                    LabelLogic::Label if self.labels.remove(&id).is_some() => return LabelUpdate::LabelChanged,
                    LabelLogic::Region => {
                        self.regions.remove(&id);
                    }
                    _ => {}
                }
                LabelUpdate::None
            }
        }
    }

    fn apply_or_buffer(&mut self, entry: &LabelEntry, logic: Option<LabelLogic>) -> LabelUpdate {
        let id = entry.furniture_id();
        let slot = self.buffered.entry(id).or_default();
        match entry {
            LabelEntry::Region(_) => slot.label = None,
            LabelEntry::Label(_) => slot.region = None,
        }
        let Some(logic) = logic else {
            match entry {
                LabelEntry::Region(r) => slot.region = Some(r.clone()),
                LabelEntry::Label(l) => slot.label = Some(l.clone()),
            }
            return LabelUpdate::None;
        };
        match entry {
            LabelEntry::Region(_) => slot.region = None,
            LabelEntry::Label(_) => slot.label = None,
        }
        self.drop_empty(id);
        self.apply(id, logic, Some(entry))
    }

    fn drop_empty(&mut self, id: i32) {
        if self.buffered.get(&id).is_some_and(|b| b.label.is_none() && b.region.is_none()) {
            self.buffered.remove(&id);
        }
    }

    fn notify(&mut self, id: i32, applied: LabelUpdate) {
        if applied == LabelUpdate::LabelChanged && !self.changed.contains(&id) {
            self.changed.push(id);
        }
    }

    pub fn replace(&mut self, entries: &[LabelEntry], ready: impl Fn(i32) -> Option<LabelLogic>, ready_ids: impl Iterator<Item = i32>) {
        self.buffered.clear();
        for id in ready_ids {
            if let Some(logic) = ready(id) {
                let applied = self.apply(id, logic, None);
                self.notify(id, applied);
            }
        }
        for entry in entries {
            let applied = self.apply_or_buffer(entry, ready(entry.furniture_id()));
            self.notify(entry.furniture_id(), applied);
        }
    }

    pub fn update(&mut self, added: &[LabelEntry], removed: &[i32], ready: impl Fn(i32) -> Option<LabelLogic>) {
        for entry in added {
            let applied = self.apply_or_buffer(entry, ready(entry.furniture_id()));
            if applied != LabelUpdate::None {
                self.changed.retain(|&c| c != entry.furniture_id());
                self.changed.push(entry.furniture_id());
            }
        }
        for &id in removed {
            self.buffered.remove(&id);
            if let Some(logic) = ready(id) {
                let applied = self.apply(id, logic, None);
                self.notify(id, applied);
            }
        }
    }

    pub fn restore(&mut self, id: i32, logic: LabelLogic) {
        let Some(slot) = self.buffered.remove(&id) else { return };
        for entry in [slot.label.map(LabelEntry::Label), slot.region.map(LabelEntry::Region)].into_iter().flatten() {
            let applied = self.apply(id, logic, Some(&entry));
            self.notify(id, applied);
        }
    }

    pub fn dispose(&mut self, id: i32, capture: bool) {
        let (label, region) = (self.labels.remove(&id), self.regions.remove(&id));
        if !capture {
            self.buffered.remove(&id);
            return;
        }
        self.buffered.insert(id, Buffered { label, region });
        self.drop_empty(id);
    }

    pub fn clear(&mut self) {
        self.labels.clear();
        self.regions.clear();
        self.buffered.clear();
        self.changed.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{LABEL_DEFAULT_COLOR, LABEL_VISIBILITY_EVERYONE};

    fn label(id: i32, text: &str) -> LabelEntry {
        LabelEntry::Label(FurnitureLabel {
            furniture_id: id,
            text: text.into(),
            bubble_color: LABEL_DEFAULT_COLOR,
            visibility: LABEL_VISIBILITY_EVERYONE,
            always_open: false,
        })
    }

    #[test]
    fn labels_wait_for_a_ready_label_furni() {
        let mut l = FurniLabels::default();
        l.replace(&[label(5, "hi")], |_| None, std::iter::empty());
        assert!(l.label(5).is_none());
        l.restore(5, LabelLogic::Label);
        assert_eq!(l.label(5).map(|x| x.text.as_str()), Some("hi"));
        let mut changed = Vec::new();
        l.take_changed(&mut changed);
        assert_eq!(changed, [5]);
    }

    #[test]
    fn only_label_logic_furni_keep_a_label() {
        let mut l = FurniLabels::default();
        l.update(&[label(6, "x")], &[], |_| Some(LabelLogic::Other));
        assert!(l.label(6).is_none());
    }

    #[test]
    fn a_full_list_clears_the_old_labels() {
        let mut l = FurniLabels::default();
        l.update(&[label(7, "a")], &[], |_| Some(LabelLogic::Label));
        l.replace(&[], |_| Some(LabelLogic::Label), [7].into_iter());
        assert!(l.label(7).is_none());
    }

    #[test]
    fn removed_ids_drop_the_label_and_capture_keeps_it_for_later() {
        let mut l = FurniLabels::default();
        l.update(&[label(8, "a")], &[], |_| Some(LabelLogic::Label));
        l.dispose(8, true);
        assert!(l.label(8).is_none());
        l.restore(8, LabelLogic::Label);
        assert!(l.label(8).is_some());
        l.update(&[], &[8], |_| Some(LabelLogic::Label));
        assert!(l.label(8).is_none());
    }
}
