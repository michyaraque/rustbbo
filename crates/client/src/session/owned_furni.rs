use ahash::AHashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FurniKind {
    pub type_id: i32,
    pub wall: bool,
}

#[derive(Debug, Default)]
enum Listing {
    #[default]
    Unwatched,
    Awaited,
    Listed(AHashMap<FurniKind, Vec<i32>>),
}

#[derive(Debug, Default)]
pub struct OwnedFurni {
    listing: Listing,
    revision: u32,
}

impl OwnedFurni {
    pub fn watch(&mut self) {
        self.listing = Listing::Awaited;
    }

    pub fn forget(&mut self) {
        self.listing = Listing::Unwatched;
    }

    pub fn list(&mut self, items: AHashMap<FurniKind, Vec<i32>>) {
        self.listing = Listing::Listed(items);
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn is_awaited(&self) -> bool {
        matches!(self.listing, Listing::Awaited)
    }

    pub fn is_unwatched(&self) -> bool {
        matches!(self.listing, Listing::Unwatched)
    }

    pub fn is_listed(&self) -> bool {
        matches!(self.listing, Listing::Listed(_))
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn items(&self, kind: FurniKind) -> &[i32] {
        match &self.listing {
            Listing::Listed(items) => items.get(&kind).map(Vec::as_slice).unwrap_or_default(),
            Listing::Unwatched | Listing::Awaited => &[],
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
        assert!(owned.is_awaited() && owned.items(kind).is_empty());
        let before = owned.revision();
        owned.list([(kind, vec![4, 5])].into_iter().collect());
        assert!(owned.is_listed() && owned.revision() != before);
        assert_eq!(owned.items(kind), [4, 5]);
        assert!(owned.items(FurniKind { wall: true, ..kind }).is_empty());
        owned.forget();
        assert!(owned.is_unwatched() && owned.items(kind).is_empty());
    }
}
