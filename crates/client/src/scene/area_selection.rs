#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub length: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    NotActive,
    NotSelecting,
    AwaitingMouseDown,
    Selecting,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Highlight {
    #[default]
    Brighten,
    Blue,
    Darken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    AreaHide,
    WiredEditor,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AreaSelection {
    owner: Option<Owner>,
    phase: Phase,
    start: (i32, i32),
    target: (i32, i32),
    highlight: Option<Area>,
    kind: Highlight,
    selected: Option<Area>,
    revision: u64,
}

impl AreaSelection {
    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn look_through(&self) -> bool {
        self.phase != Phase::NotActive
    }

    pub fn highlight(&self) -> Option<(Area, Highlight)> {
        self.highlight.filter(|a| a.width > 0 && a.length > 0).map(|a| (a, self.kind))
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn move_blocked(&self) -> bool {
        matches!(self.phase, Phase::AwaitingMouseDown | Phase::Selecting)
    }

    pub fn is_owned_by(&self, owner: Owner) -> bool {
        self.owner == Some(owner)
    }

    pub fn take_selected(&mut self, owner: Owner) -> Option<Area> {
        if self.is_owned_by(owner) { self.selected.take() } else { None }
    }

    pub fn activate(&mut self, owner: Owner, kind: Highlight) -> bool {
        if self.phase != Phase::NotActive {
            return false;
        }
        self.owner = Some(owner);
        self.kind = kind;
        self.phase = Phase::NotSelecting;
        self.revision += 1;
        true
    }

    pub fn deactivate(&mut self) {
        if self.phase != Phase::NotActive {
            self.clear_highlight();
            self.selected = None;
            self.owner = None;
            self.phase = Phase::NotActive;
            self.revision += 1;
        }
    }

    pub fn start_selecting(&mut self) {
        if self.phase == Phase::NotSelecting {
            self.set_area(None);
            self.phase = Phase::AwaitingMouseDown;
        }
    }

    pub fn clear_highlight(&mut self) {
        if self.phase != Phase::NotActive {
            self.set_area(None);
            self.phase = Phase::NotSelecting;
            self.selected = Some(Area::default());
        }
    }

    pub fn set_highlight(&mut self, area: Area) {
        if self.phase != Phase::NotActive {
            self.set_area(Some(area));
        }
    }

    fn set_area(&mut self, area: Option<Area>) {
        if self.highlight != area {
            self.highlight = area;
            self.revision += 1;
        }
    }

    pub fn mouse_down(&mut self, tile: (i32, i32), shift: bool) -> bool {
        let mut start = self.phase == Phase::AwaitingMouseDown;
        if shift && self.phase == Phase::NotSelecting {
            self.start_selecting();
            start = true;
        }
        if !start {
            return false;
        }
        self.phase = Phase::Selecting;
        (self.start, self.target) = (tile, tile);
        self.set_highlight(Area { x: tile.0, y: tile.1, width: 1, length: 1 });
        true
    }

    pub fn mouse_move(&mut self, tile: (i32, i32)) {
        if self.phase != Phase::Selecting || tile == self.target {
            return;
        }
        self.target = tile;
        let span = |start: i32, target: i32| if target > start { (start, target - start + 1) } else { (target, start - target + 1) };
        let ((x, width), (y, length)) = (span(self.start.0, tile.0), span(self.start.1, tile.1));
        self.set_highlight(Area { x, y, width, length });
    }

    pub fn finish(&mut self) -> bool {
        if self.phase != Phase::Selecting {
            return false;
        }
        self.phase = Phase::NotSelecting;
        self.selected = Some(self.highlight.unwrap_or_default());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_spans_the_rectangle_between_the_two_tiles() {
        let mut s = AreaSelection::default();
        assert!(s.activate(Owner::AreaHide, Highlight::Darken));
        assert!(s.look_through());
        assert!(!s.mouse_down((3, 3), false));
        s.start_selecting();
        assert!(s.mouse_down((5, 4), false));
        s.mouse_move((2, 6));
        assert!(s.finish());
        assert_eq!(s.take_selected(Owner::AreaHide), Some(Area { x: 2, y: 4, width: 4, length: 3 }));
        assert_eq!(s.phase(), Phase::NotSelecting);
    }

    #[test]
    fn shift_starts_a_selection_and_clearing_reports_an_empty_area() {
        let mut s = AreaSelection::default();
        assert!(!s.mouse_down((1, 1), true));
        s.activate(Owner::AreaHide, Highlight::Darken);
        assert!(s.mouse_down((1, 1), true));
        s.clear_highlight();
        assert_eq!(s.take_selected(Owner::AreaHide), Some(Area::default()));
        assert_eq!(s.highlight(), None);
        s.deactivate();
        assert!(!s.look_through());
    }

    #[test]
    fn only_the_owner_receives_the_selected_area() {
        let mut s = AreaSelection::default();
        assert!(s.activate(Owner::WiredEditor, Highlight::Brighten));
        assert!(!s.activate(Owner::AreaHide, Highlight::Darken));
        assert!(s.is_owned_by(Owner::WiredEditor) && !s.is_owned_by(Owner::AreaHide));
        s.set_highlight(Area { x: 1, y: 1, width: 2, length: 2 });
        s.clear_highlight();
        assert_eq!(s.take_selected(Owner::AreaHide), None);
        assert_eq!(s.take_selected(Owner::WiredEditor), Some(Area::default()));
        s.deactivate();
        assert!(!s.is_owned_by(Owner::WiredEditor));
        assert!(s.activate(Owner::AreaHide, Highlight::Darken));
    }
}
