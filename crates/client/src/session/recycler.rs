#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecycledItem {
    pub id: i32,
    pub type_id: i32,
    pub wall: bool,
    pub extra: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecyclerEvent {
    Offer { slot: Option<usize> },
    Pick { slot: usize },
    Picked { slot: usize, item: Option<RecycledItem> },
}

#[derive(Debug, Default)]
pub struct Recycling {
    locked: Option<Vec<i32>>,
    revision: u32,
    pub trading: bool,
}

impl Recycling {
    pub fn is_running(&self) -> bool {
        self.locked.is_some()
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }

    pub fn locked(&self) -> &[i32] {
        self.locked.as_deref().unwrap_or_default()
    }

    pub fn set_running(&mut self, running: bool) {
        if self.is_running() != running {
            self.locked = running.then(Vec::new);
            self.revision += 1;
        }
    }

    pub fn lock(&mut self, id: i32) {
        if let Some(locked) = self.locked.as_mut().filter(|locked| !locked.contains(&id)) {
            locked.push(id);
            self.revision += 1;
        }
    }

    pub fn release(&mut self, id: i32) -> bool {
        let Some(locked) = self.locked.as_mut() else { return true };
        let Some(index) = locked.iter().position(|locked| *locked == id) else { return false };
        locked.remove(index);
        self.revision += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_only_locked_while_the_recycler_runs() {
        let mut recycling = Recycling::default();
        recycling.lock(4);
        assert!(recycling.locked().is_empty() && recycling.release(4));
        recycling.set_running(true);
        recycling.lock(4);
        recycling.lock(4);
        assert_eq!(recycling.locked(), [4]);
        assert!(!recycling.release(9) && recycling.release(4));
        recycling.lock(5);
        recycling.set_running(false);
        assert!(recycling.locked().is_empty() && !recycling.is_running());
    }
}
