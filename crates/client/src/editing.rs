use std::hash::{Hash, Hasher};

use ui::edit::{Editor, FieldLayout, Restrict, Rules, Selection, Unit};

use crate::input::{DOUBLE_CLICK_MS, DOUBLE_CLICK_SLOP};

const PENDING_FRAMES: u8 = 2;
const MULTI_CLICKS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEdit {
    Press { x: f32, y: f32, clicks: u32, shift: bool },
    Drag { x: f32, y: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldId {
    Chat,
    Focus(&'static str, &'static str),
}

#[derive(Debug, Default)]
struct Clicks {
    last: Option<((f32, f32), f64)>,
    count: u32,
}

impl Clicks {
    fn press(&mut self, at: (f32, f32), now: f64) -> u32 {
        let repeated = self.last.is_some_and(|(p, t)| {
            (now - t) * 1000.0 <= DOUBLE_CLICK_MS as f64
                && (p.0 - at.0).abs() <= DOUBLE_CLICK_SLOP
                && (p.1 - at.1).abs() <= DOUBLE_CLICK_SLOP
        });
        self.count = if repeated { (self.count + 1).min(MULTI_CLICKS) } else { 1 };
        self.last = Some((at, now));
        self.count
    }
}

#[derive(Debug, Default)]
pub struct FieldState {
    pub selection: Selection,
    pub layout: FieldLayout,
    pub rules: Rules,
    restrict: String,
    owner: Option<FieldId>,
    pending: Option<PointerEdit>,
    pending_frames: u8,
    dragging: Option<Unit>,
    resolved: bool,
    clicks: Clicks,
    scratch: String,
    pub(crate) stops: Vec<f32>,
}

impl FieldState {
    pub fn press(&mut self, x: f32, y: f32, now: f64, shift: bool) {
        let clicks = self.clicks.press((x, y), now);
        self.pending = Some(PointerEdit::Press { x, y, clicks, shift });
        self.pending_frames = 0;
        self.dragging = None;
    }

    pub fn hover(&mut self, x: f32, y: f32, down: bool) {
        if down && self.dragging.is_some() && !matches!(self.pending, Some(PointerEdit::Press { .. })) {
            self.pending = Some(PointerEdit::Drag { x, y });
        }
    }

    pub fn release(&mut self) {
        self.dragging = None;
    }

    pub fn begin(&mut self, owner: FieldId, selection: Selection) {
        if self.owner != Some(owner) {
            self.owner = Some(owner);
            self.layout = FieldLayout::default();
            self.rules = Rules::default();
            self.restrict.clear();
        }
        self.selection = selection;
        self.resolved = false;
    }

    pub fn end(&mut self) -> Option<Selection> {
        if self.pending.is_some() {
            self.pending_frames += 1;
            if self.pending_frames > PENDING_FRAMES {
                self.pending = None;
            }
        }
        std::mem::take(&mut self.resolved).then_some(self.selection)
    }

    pub fn fingerprint(&self, h: &mut impl Hasher) {
        self.selection.hash(h);
        self.layout.scroll.to_bits().hash(h);
        self.pending.map(|p| match p {
            PointerEdit::Press { x, y, clicks, shift } => (0u8, x.to_bits(), y.to_bits(), clicks, shift),
            PointerEdit::Drag { x, y } => (1u8, x.to_bits(), y.to_bits(), 0, false),
        })
        .hash(h);
    }

    pub fn set_rules(&mut self, multiline: bool, word_wrap: bool, max_chars: usize, restrict: Option<&str>) {
        let restrict = restrict.unwrap_or_default();
        if self.restrict != restrict {
            self.restrict.clear();
            self.restrict.push_str(restrict);
            self.rules.restrict = Restrict::parse(restrict);
        }
        (self.rules.multiline, self.rules.word_wrap, self.rules.max_chars) = (multiline, word_wrap, max_chars);
    }

    pub fn resolve(&mut self, shown: &str) {
        let Some(pending) = self.pending else { return };
        let point = match pending {
            PointerEdit::Press { x, y, .. } | PointerEdit::Drag { x, y } => (x, y),
        };
        if matches!(pending, PointerEdit::Press { .. }) && !self.layout.contains(point.0, point.1) {
            return;
        }
        self.pending = None;
        self.scratch.clear();
        self.scratch.push_str(shown);
        let mut selection = self.selection.clamp(shown.chars().count());
        let mut editor = Editor { text: &mut self.scratch, selection: &mut selection, rules: &self.rules, layout: &self.layout };
        match (pending, self.dragging.as_ref()) {
            (PointerEdit::Press { x, y, clicks, shift }, _) => self.dragging = Some(editor.press(x, y, clicks, shift)),
            (PointerEdit::Drag { x, y }, Some(unit)) => editor.drag(x, y, unit),
            (PointerEdit::Drag { .. }, None) => {}
        }
        self.resolved |= selection != self.selection;
        self.selection = selection;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_count_repeated_clicks_up_to_a_line_selection() {
        let mut clicks = Clicks::default();
        assert_eq!(clicks.press((10.0, 10.0), 1.0), 1);
        assert_eq!(clicks.press((11.0, 10.0), 1.2), 2);
        assert_eq!(clicks.press((11.0, 10.0), 1.4), 3);
        assert_eq!(clicks.press((11.0, 10.0), 1.6), 3);
        assert_eq!(clicks.press((40.0, 10.0), 1.7), 1);
        assert_eq!(clicks.press((40.0, 10.0), 2.5), 1);
    }

    #[test]
    fn a_press_outside_the_painted_field_stays_pending_then_expires() {
        let mut field = FieldState::default();
        field.begin(FieldId::Chat, Selection::at(0));
        field.press(500.0, 500.0, 0.0, false);
        field.resolve("abc");
        assert!(field.pending.is_some());
        for _ in 0..=PENDING_FRAMES {
            assert_eq!(field.end(), None);
        }
        assert!(field.pending.is_none());
    }

    #[test]
    fn a_new_field_forgets_the_previous_layout_and_rules() {
        let mut field = FieldState::default();
        field.begin(FieldId::Chat, Selection::at(0));
        field.set_rules(false, false, 5, Some("0-9"));
        assert!(field.rules.restrict.is_some());
        field.begin(FieldId::Focus("a", "b"), Selection::at(2));
        assert_eq!((field.rules.clone(), field.selection), (Rules::default(), Selection::at(2)));
    }
}
