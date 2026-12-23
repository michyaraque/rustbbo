use std::hash::{Hash, Hasher};

use ui::edit::{Editor, FieldLayout, Restrict, Rules, Selection, Unit};

use crate::engine::input::{DOUBLE_CLICK_MS, DOUBLE_CLICK_SLOP};
use crate::host::Access;

const PENDING_FRAMES: u8 = 2;
const MULTI_CLICKS: u32 = 3;
const REMEMBERED_FIELDS: usize = 16;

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Remembered {
    pub field: FieldId,
    text: u64,
    pub selection: Selection,
    pub scroll: f32,
    pub scroll_v: usize,
}

pub fn text_key(text: &str) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

#[derive(Debug, Default)]
pub struct FieldMemory {
    current: Option<Remembered>,
    kept: Vec<Remembered>,
}

impl FieldMemory {
    pub fn current(&self) -> Option<FieldId> {
        self.current.map(|c| c.field)
    }

    pub fn track(&mut self, field: FieldId, text: &str, selection: Selection, layout: &FieldLayout) {
        self.current = Some(Remembered { field, text: text_key(text), selection, scroll: layout.scroll, scroll_v: layout.scroll_v });
    }

    pub fn leave(&mut self) {
        let Some(left) = self.current.take() else { return };
        self.kept.retain(|k| k.field != left.field);
        if self.kept.len() == REMEMBERED_FIELDS {
            self.kept.remove(0);
        }
        self.kept.push(left);
    }

    pub fn recall(&self, field: FieldId, text: &str) -> Option<Remembered> {
        let key = text_key(text);
        self.kept.iter().rev().find(|k| k.field == field && k.text == key).copied()
    }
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
    pub access: Access,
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

    pub fn ignore_press(&mut self) {
        self.pending = None;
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

    pub fn holds(&self, owner: FieldId, x: f32, y: f32) -> bool {
        self.owner == Some(owner) && self.layout.contains(x, y)
    }

    pub fn restore(&mut self, remembered: &Remembered) {
        self.layout.scroll = remembered.scroll;
        self.layout.scroll_v = remembered.scroll_v;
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
        self.layout.scroll_v.hash(h);
        self.pending.map(|p| match p {
            PointerEdit::Press { x, y, clicks, shift } => (0u8, x.to_bits(), y.to_bits(), clicks, shift),
            PointerEdit::Drag { x, y } => (1u8, x.to_bits(), y.to_bits(), 0, false),
        })
        .hash(h);
    }

    pub fn set_rules(&mut self, spec: &ui::spec::TextSpec) {
        let (multiline, word_wrap, max_chars, restrict) = (spec.newlines, spec.wrap, spec.max_chars, spec.restrict);
        let restrict = restrict.unwrap_or_default();
        if self.restrict != restrict {
            self.restrict.clear();
            self.restrict.push_str(restrict);
            self.rules.restrict = Restrict::parse(restrict);
        }
        (self.rules.multiline, self.rules.word_wrap, self.rules.max_chars) = (multiline, word_wrap, max_chars);
        (self.rules.max_lines, self.rules.filter) = (spec.max_lines, spec.filter);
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
    fn left_fields_recall_their_selection_and_scroll_while_their_text_is_unchanged() {
        let mut memory = FieldMemory::default();
        let mut layout = FieldLayout::default();
        layout.scroll = 12.0;
        layout.scroll_v = 2;
        let field = FieldId::Focus("gift", "message");
        memory.track(field, "hello", Selection::range(1, 3), &layout);
        memory.leave();
        let recalled = memory.recall(field, "hello").unwrap();
        assert_eq!((recalled.selection, recalled.scroll, recalled.scroll_v), (Selection::range(1, 3), 12.0, 2));
        assert!(memory.recall(field, "hello!").is_none());
        assert!(memory.recall(FieldId::Chat, "hello").is_none());
        for i in 0..REMEMBERED_FIELDS {
            memory.track(FieldId::Focus("other", ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p"][i]), "", Selection::at(0), &layout);
            memory.leave();
        }
        assert!(memory.recall(field, "hello").is_none());
    }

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
        let mut node = ui::layout::Node::default();
        node.vars.insert("max_chars".into(), "5".into());
        node.vars.insert("restrict".into(), "0-9".into());
        let styles = ui::text::TextStyles::default();
        field.set_rules(&ui::spec::text_spec(&node, &styles));
        assert!(field.rules.restrict.is_some());
        field.begin(FieldId::Focus("a", "b"), Selection::at(2));
        assert_eq!((field.rules.clone(), field.selection), (Rules::default(), Selection::at(2)));
    }
}
