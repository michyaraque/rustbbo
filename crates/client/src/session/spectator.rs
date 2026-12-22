#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spectator {
    flat_id: Option<i32>,
}

impl Spectator {
    pub fn begin(&mut self, flat_id: i32) {
        self.flat_id = Some(flat_id);
    }

    pub fn end(&mut self, flat_id: i32) {
        self.flat_id.take_if(|watched| *watched == flat_id);
    }

    pub fn enter(&mut self, flat_id: i32) {
        self.flat_id.take_if(|watched| *watched != flat_id);
    }

    pub fn clear(&mut self) {
        self.flat_id = None;
    }

    pub fn is_watching(self) -> bool {
        self.flat_id.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_watched_room_keeps_and_ends_the_mode() {
        let mut spectator = Spectator::default();
        spectator.begin(7);
        spectator.enter(7);
        spectator.end(8);
        assert!(spectator.is_watching());
        spectator.end(7);
        assert!(!spectator.is_watching());
        spectator.begin(7);
        spectator.enter(9);
        assert!(!spectator.is_watching());
    }
}
