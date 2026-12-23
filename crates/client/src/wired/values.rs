use ahash::AHashMap;
use proto::messages::{INSPECTION_TYPE_FURNI, INSPECTION_TYPE_USER, WiredObjectInspection};

const HIDDEN: [i64; 2] = [i32::MAX as i64, i32::MIN as i64];

/// What has a value. The furni of the walls have their number below zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueOwner {
    Room,
    Furni(i32),
    Unit(i32),
}

impl ValueOwner {
    pub fn of(inspection: &WiredObjectInspection) -> Self {
        match inspection.kind {
            INSPECTION_TYPE_FURNI => Self::Furni(inspection.object_id),
            INSPECTION_TYPE_USER => Self::Unit(inspection.user_index),
            _ => Self::Room,
        }
    }
}

/// Who told a value: the effect drawn with it, by its number, or an inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Effect(i32),
    Inspection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownValue {
    pub variable: String,
    pub value: i64,
    source: Source,
}

/// The values of the variables that the hotel has told in this room.
#[derive(Debug, Default)]
pub struct WiredValues(AHashMap<ValueOwner, Vec<KnownValue>>);

pub fn is_hidden(value: i64) -> bool {
    HIDDEN.contains(&value)
}

impl WiredValues {
    pub fn set(&mut self, owner: ValueOwner, source: Source, variable: &str, value: i64) {
        let known = self.0.entry(owner).or_default();
        let mut is_there = false;
        for entry in known.iter_mut().filter(|entry| entry.variable == variable) {
            entry.value = value;
            is_there |= entry.source == source;
        }
        if !is_there {
            known.push(KnownValue { variable: variable.to_owned(), value, source });
        }
    }

    pub fn remove(&mut self, owner: ValueOwner, source: Source, variable: &str) {
        if let Some(known) = self.0.get_mut(&owner) {
            known.retain(|entry| entry.source != source || entry.variable != variable);
        }
    }

    pub fn inspected(&mut self, inspection: &WiredObjectInspection) {
        let owner = ValueOwner::of(inspection);
        if let Some(known) = self.0.get_mut(&owner) {
            known.retain(|entry| entry.source != Source::Inspection);
        }
        for (variable, value) in &inspection.values {
            self.set(owner, Source::Inspection, variable, i64::from(*value));
        }
    }

    pub fn forget(&mut self, owner: ValueOwner) {
        self.0.remove(&owner);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Each variable once, in the order it was told.
    pub fn of(&self, owner: ValueOwner) -> impl Iterator<Item = &KnownValue> {
        let known = self.0.get(&owner).map_or(&[][..], Vec::as_slice);
        known
            .iter()
            .enumerate()
            .filter(|(at, entry)| known[..*at].iter().all(|before| before.variable != entry.variable))
            .map(|(_, entry)| entry)
    }

    pub fn value(&self, owner: ValueOwner, variable: &str) -> Option<i64> {
        self.0.get(&owner)?.iter().find(|entry| entry.variable == variable).map(|entry| entry.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIP: ValueOwner = ValueOwner::Unit(3);

    #[test]
    fn a_value_told_twice_is_one_value() {
        let mut values = WiredValues::default();
        values.set(PIP, Source::Effect(1), "a", 5);
        values.inspected(&WiredObjectInspection {
            kind: INSPECTION_TYPE_USER,
            user_index: 3,
            values: vec![("a".into(), 5), ("b".into(), 1)],
            ..WiredObjectInspection::default()
        });
        values.set(PIP, Source::Effect(1), "a", 8);
        let known: Vec<_> = values.of(PIP).map(|known| (known.variable.as_str(), known.value)).collect();
        assert_eq!(known, [("a", 8), ("b", 1)]);
        assert_eq!((values.value(PIP, "b"), values.value(ValueOwner::Room, "b")), (Some(1), None));
    }

    #[test]
    fn a_value_goes_away_with_the_last_one_who_told_it() {
        let mut values = WiredValues::default();
        values.set(PIP, Source::Effect(1), "a", 5);
        values.set(PIP, Source::Effect(2), "a", 6);
        values.remove(PIP, Source::Effect(1), "a");
        assert_eq!(values.value(PIP, "a"), Some(6));
        values.remove(PIP, Source::Effect(2), "a");
        assert_eq!(values.of(PIP).count(), 0);
    }
}
