use ahash::AHashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FurniKind {
    pub type_id: i32,
    pub wall: bool,
}

#[derive(Debug, Default)]
pub enum OwnedFurni {
    #[default]
    Unwatched,
    Awaited,
    Listed(AHashMap<FurniKind, Vec<i32>>),
}

impl OwnedFurni {
    pub fn watch(&mut self) {
        *self = Self::Awaited;
    }

    pub fn is_listed(&self) -> bool {
        matches!(self, Self::Listed(_))
    }

    pub fn items(&self, kind: FurniKind) -> &[i32] {
        match self {
            Self::Listed(items) => items.get(&kind).map(Vec::as_slice).unwrap_or_default(),
            Self::Unwatched | Self::Awaited => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_furni_have_items() {
        let kind = FurniKind { type_id: 7, wall: false };
        let mut owned = OwnedFurni::default();
        owned.watch();
        assert!(matches!(owned, OwnedFurni::Awaited) && owned.items(kind).is_empty());
        owned = OwnedFurni::Listed([(kind, vec![4, 5])].into_iter().collect());
        assert_eq!(owned.items(kind), [4, 5]);
        assert!(owned.items(FurniKind { wall: true, ..kind }).is_empty());
    }
}
