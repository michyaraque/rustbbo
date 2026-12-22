use ui::layout::Node;

use super::super::inspection::Preview;
use super::super::link::TabId;
use super::super::preview::{FULL_BODY, Subject};
use super::cells::{TableId, TableRef};
use super::{PREVIEW_SLOT, View};
use crate::content::UiContent;
use crate::host::{Frame, State};
use crate::windows::WindowPainter;

const PREVIEW_PARENT: &str = "preview_border";

impl View {
    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame, now: f64) {
        if !self.window.visible {
            return;
        }
        for id in TableId::ALL {
            let Some(node) = self.window.root.find(&id.tab().container()).and_then(|n| n.find(id.container())).cloned() else { continue };
            let mut table = match id {
                TableId::Monitor => TableRef::Monitor(&mut self.monitor.table),
                TableId::List => TableRef::List(&mut self.overview.list),
                TableId::Properties => TableRef::Properties(&mut self.overview.properties),
                TableId::Texts => TableRef::Texts(&mut self.overview.texts),
                TableId::Inspection => TableRef::Inspection(&mut self.inspection.table),
                TableId::Chests => TableRef::Chests(&mut self.chests.table),
            };
            table.sync_scroll(&node);
            table.animate(now);
            if !table.is_dirty() {
                continue;
            }
            let text = &mut state.text;
            if let Some(target) = self.window.root.find_mut(&id.tab().container()).and_then(|n| n.find_mut(id.container())) {
                table.render(target, now, |n: &Node| crate::windows::text_width(ui, text, n));
                self.relayout = true;
            }
        }
        if self.relayout {
            crate::windows::autosize(&mut self.window, ui, &mut state.text);
            self.relayout = false;
        }
        self.render_preview(state);
        let slots = [(PREVIEW_SLOT, self.previewer.quads.as_slice())];
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&slots);
        painter.window(&mut self.window, &mut state.ui);
        if let Some(info) = self.error_info.as_mut() {
            painter.window(info, &mut state.ui);
        }
        if let Some(popup) = self.popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }

    fn render_preview(&mut self, state: &mut State) {
        self.previewer.quads.clear();
        let shown = self.active == Some(TabId::Inspection) && matches!(self.inspection.preview, Preview::Furni(_) | Preview::User(_));
        let Some(parent) = self.window.root.find_mut(PREVIEW_PARENT).map(|p| p.rect) else { return };
        let Some(slot) = self.window.root.find_mut(PREVIEW_SLOT) else { return };
        slot.visible = shown;
        if !shown {
            return;
        }
        slot.rect = ui::skin::Rect::new(0, 0, parent.w, parent.h);
        let center = [(parent.w / 2) as f32, (parent.h / 2) as f32];
        let subject = match self.inspection.preview {
            Preview::Furni(id) if id > 0 => Subject::Floor(id),
            Preview::Furni(id) => Subject::Wall(-id),
            Preview::User(index) => {
                let Some(unit) = state.units.get(index) else { return };
                let figure = unit.info.figure.clone();
                match unit.info.kind {
                    proto::messages::UnitKind::Pet => return self.previewer.render(state, Subject::Pet(&figure), center),
                    _ => return self.previewer.render(state, Subject::Avatar(&figure, FULL_BODY), center),
                }
            }
            _ => return,
        };
        self.previewer.render(state, subject, center);
    }
}
