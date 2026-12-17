const MAX_HISTORY_LENGTH: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    pub flat_id: i32,
    pub room_name: String,
}

#[derive(Debug, Default)]
pub struct RoomVisits {
    history: Vec<Visit>,
    current: Option<usize>,
}

impl RoomVisits {
    pub fn len(&self) -> usize {
        self.history.len()
    }

    pub fn can_go_back(&self) -> bool {
        self.current.is_some_and(|i| i > 0)
    }

    pub fn can_go_forward(&self) -> bool {
        self.current.is_some_and(|i| i + 1 < self.history.len())
    }

    pub fn go_back(&mut self) -> Option<&Visit> {
        if !self.can_go_back() {
            return None;
        }
        let index = self.current? - 1;
        self.current = Some(index);
        self.history.get(index)
    }

    pub fn go_forward(&mut self) -> Option<&Visit> {
        if !self.can_go_forward() {
            return None;
        }
        let index = self.current? + 1;
        self.current = Some(index);
        self.history.get(index)
    }

    pub fn update_room_name(&mut self, flat_id: i32, name: &str) {
        for visit in self.history.iter_mut().filter(|v| v.flat_id == flat_id) {
            visit.room_name = name.to_string();
        }
    }

    pub fn on_room_entered(&mut self, flat_id: i32, name: &str) {
        self.update_room_name(flat_id, name);
        if self.history.is_empty() {
            self.append(flat_id, name);
            return;
        }
        self.normalize();
        let current = self.current.unwrap_or_default();
        if self.history[current].flat_id == flat_id {
            return;
        }
        let last = self.history.len() - 1;
        if current < last {
            self.history[current..].reverse();
        }
        if self.history[last].flat_id == flat_id {
            self.current = Some(last);
            return;
        }
        self.append(flat_id, name);
    }

    pub fn view(&self) -> Vec<Visit> {
        let mut seen = Vec::new();
        let mut out = Vec::new();
        for visit in self.history.iter().rev() {
            if !seen.contains(&visit.flat_id) {
                seen.push(visit.flat_id);
                out.insert(0, visit.clone());
            }
        }
        out
    }

    fn append(&mut self, flat_id: i32, name: &str) {
        self.history.push(Visit { flat_id, room_name: name.to_string() });
        let mut current = self.history.len() as i64 - 1;
        while self.history.len() > MAX_HISTORY_LENGTH {
            self.history.remove(0);
            current -= 1;
        }
        self.current = Some(current.max(0) as usize);
        self.normalize();
    }

    fn normalize(&mut self) {
        self.current = match (self.history.len(), self.current) {
            (0, _) => None,
            (_, None) => Some(0),
            (len, Some(i)) => Some(i.min(len - 1)),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(visits: &RoomVisits) -> Vec<i32> {
        visits.history.iter().map(|v| v.flat_id).collect()
    }

    #[test]
    fn back_and_forward_walk_the_entered_rooms() {
        let mut v = RoomVisits::default();
        assert!(!v.can_go_back() && !v.can_go_forward());
        for id in [11, 22, 33] {
            v.on_room_entered(id, "room");
        }
        assert!(v.can_go_back() && !v.can_go_forward());
        assert_eq!(v.go_back().map(|r| r.flat_id), Some(22));
        assert_eq!(v.go_back().map(|r| r.flat_id), Some(11));
        assert!(v.go_back().is_none());
        assert_eq!(v.go_forward().map(|r| r.flat_id), Some(22));
    }

    #[test]
    fn entering_a_new_room_mid_history_reverses_the_suffix() {
        let mut v = RoomVisits::default();
        for id in [1, 2, 3, 4] {
            v.on_room_entered(id, "r");
        }
        v.go_back();
        v.go_back();
        v.on_room_entered(2, "r");
        assert_eq!(ids(&v), [1, 2, 3, 4]);
        v.on_room_entered(9, "r");
        assert_eq!(ids(&v), [1, 4, 3, 2, 9]);
        assert_eq!(v.current, Some(4));
    }

    #[test]
    fn re_entering_the_current_room_only_renames_it() {
        let mut v = RoomVisits::default();
        for id in [1, 2, 3] {
            v.on_room_entered(id, "r");
        }
        v.go_back();
        v.go_back();
        v.on_room_entered(1, "renamed");
        assert_eq!(ids(&v), [1, 2, 3]);
        assert_eq!(v.current, Some(0));
        assert_eq!(v.history[0].room_name, "renamed");
        v.on_room_entered(3, "r");
        assert_eq!(ids(&v), [3, 2, 1, 3]);
        assert_eq!(v.current, Some(3));
    }

    #[test]
    fn history_keeps_the_last_twenty_and_views_unique_rooms() {
        let mut v = RoomVisits::default();
        for id in 0..25 {
            v.on_room_entered(id, "r");
        }
        assert_eq!(v.len(), 20);
        assert_eq!(ids(&v)[0], 5);
        assert_eq!(v.current, Some(19));
        let mut w = RoomVisits::default();
        for id in [1, 2, 1, 3] {
            w.on_room_entered(id, "r");
        }
        assert_eq!(w.view().iter().map(|v| v.flat_id).collect::<Vec<_>>(), [2, 1, 3]);
        w.update_room_name(1, "new name");
        assert!(w.view().iter().filter(|r| r.flat_id == 1).all(|r| r.room_name == "new name"));
    }
}
