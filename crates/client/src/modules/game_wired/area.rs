use super::Wired;
use super::elements::custom::Captured;
use crate::host::Ctx;
use crate::scene::area_selection::{Area, AreaSelection, Highlight, Owner};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaRequest {
    Activate(Area),
    Select,
    Clear,
    Release,
}

fn serve(selection: &mut AreaSelection, request: AreaRequest) -> Option<Captured> {
    let owned = selection.is_owned_by(Owner::WiredEditor);
    match request {
        AreaRequest::Activate(area) => {
            if !owned && !selection.activate(Owner::WiredEditor, Highlight::Brighten) {
                return None;
            }
            selection.set_highlight(area);
            return Some(Captured::AreaReady);
        }
        _ if !owned => {}
        AreaRequest::Select => selection.start_selecting(),
        AreaRequest::Clear => selection.clear_highlight(),
        AreaRequest::Release => selection.deactivate(),
    }
    None
}

impl Wired {
    pub(super) fn serve_area(&mut self, ctx: &mut Ctx, request: AreaRequest) {
        if let Some(captured) = serve(&mut ctx.state.area_selection, request) {
            self.capture(captured);
        }
    }

    pub(super) fn sync_area(&mut self, ctx: &mut Ctx) {
        if let Some(area) = ctx.state.area_selection.take_selected(Owner::WiredEditor) {
            self.capture(Captured::Area(area));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area { x: 2, y: 3, width: 4, length: 1 };

    #[test]
    fn the_editor_highlights_its_area_until_it_is_released() {
        let mut s = AreaSelection::default();
        assert_eq!(serve(&mut s, AreaRequest::Activate(AREA)), Some(Captured::AreaReady));
        assert_eq!(s.highlight(), Some((AREA, Highlight::Brighten)));
        serve(&mut s, AreaRequest::Select);
        assert!(s.highlight().is_none() && s.move_blocked());
        serve(&mut s, AreaRequest::Clear);
        assert_eq!(s.take_selected(Owner::WiredEditor), Some(Area::default()));
        serve(&mut s, AreaRequest::Release);
        assert!(!s.look_through());
    }

    #[test]
    fn a_selection_owned_by_another_window_is_left_alone() {
        let mut s = AreaSelection::default();
        s.activate(Owner::AreaHide, Highlight::Darken);
        s.set_highlight(AREA);
        assert_eq!(serve(&mut s, AreaRequest::Activate(Area::default())), None);
        serve(&mut s, AreaRequest::Clear);
        serve(&mut s, AreaRequest::Release);
        assert_eq!(s.highlight(), Some((AREA, Highlight::Darken)));
    }
}
