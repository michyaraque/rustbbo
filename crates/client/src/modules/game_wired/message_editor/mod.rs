mod layout;
mod preview;
mod tags;
mod toolbar;

use ui::edit::Selection;

pub use self::preview::{Preview, PreviewBubble};
pub use self::toolbar::Toolbar;

use self::tags::{Limits, Message};
use self::toolbar::{Palette, SWATCHES, Tool};
use super::form::{Control, ControlId};
use super::hit::Hit;
use super::{FIELD, NAME, Wired};
use crate::host::{Ctx, Focus};

const TAB_TAG: &str = "[a]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edit<'a> {
    Wrap(&'a str),
    Insert(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Applied,
    Refused,
}

impl Wired {
    fn message_toolbar(&mut self, id: ControlId) -> Option<&mut Toolbar> {
        match self.editor.as_mut()?.form.control_mut(id)? {
            Control::MessageToolbar(toolbar) => Some(toolbar),
            _ => None,
        }
    }

    pub(super) fn remember_selection(&mut self, focus: &Focus) {
        if let Some(id) = self.focused {
            self.selection = Some((id, focus.selection));
        }
    }

    pub(super) fn covers_field(&self, x: i32, y: i32) -> bool {
        let on_menu = |m: &super::ModeMenu| m.window.contains(x, y) && !m.window.hit(x, y).is_some_and(|path| super::search_menu::is_input(&path));
        if self.mode_menu.as_ref().is_some_and(on_menu) {
            return true;
        }
        let hit = self.surface_under(x, y).and_then(|s| self.surface(s)).and_then(|w| w.hit(x, y)).and_then(|p| Hit::from_path(&p));
        matches!(hit, Some(Hit::Tool(..)))
    }

    fn edit_message(&mut self, ctx: &mut Ctx, area: ControlId, edit: Edit) -> Outcome {
        let Some(editor) = self.editor.as_mut() else { return Outcome::Refused };
        let Some(input) = editor.form.input_mut(area) else { return Outcome::Refused };
        let focused = ctx.state.focus.as_ref().filter(|f| f.is(NAME, FIELD) && self.focused == Some(area)).map(|f| f.selection);
        let remembered = self.selection.filter(|(id, _)| *id == area).map(|(_, selection)| selection);
        let before = Message { text: input.text.clone(), selection: focused.or(remembered).unwrap_or(Selection::at(0)) };
        let limits = Limits { max_chars: input.max_chars, filter: input.filter };
        let edited = match edit {
            Edit::Wrap(tag) => tags::wrap(&before, tag, limits),
            Edit::Insert(text) => tags::insert(&before, text, limits),
        };
        let outcome = if edited.is_some() { Outcome::Applied } else { Outcome::Refused };
        let Message { text, selection } = edited.unwrap_or(before);
        input.set(&text);
        if outcome == Outcome::Applied {
            let request = editor.element.changed(&mut editor.form, Some(area));
            self.requests.push(request);
        }
        self.focused = Some(area);
        self.selection = Some((area, selection));
        ctx.state.focus = Some(Focus { selection, ..Focus::tabbed(NAME, FIELD, text) });
        self.dirty = true;
        outcome
    }

    pub(super) fn insert_message(&mut self, ctx: &mut Ctx, area: ControlId, text: &str) {
        self.edit_message(ctx, area, Edit::Insert(text));
    }

    pub(super) fn message_tool(&mut self, ctx: &mut Ctx, id: ControlId, code: i32) {
        let Some(tool) = Tool::of(code) else { return };
        let Some(toolbar) = self.message_toolbar(id) else { return };
        let (area, placeholders) = (toolbar.area, toolbar.placeholders);
        match tool {
            Tool::Bold => _ = self.edit_message(ctx, area, Edit::Wrap("b")),
            Tool::Italic => _ = self.edit_message(ctx, area, Edit::Wrap("i")),
            Tool::Underline => _ = self.edit_message(ctx, area, Edit::Wrap("u")),
            Tool::Align => _ = self.edit_message(ctx, area, Edit::Insert(TAB_TAG)),
            Tool::Color => {
                toolbar.toggle_palette();
                self.dirty = true;
            }
            Tool::Placeholder => {
                if self.editor.as_ref().and_then(|e| e.form.dropdown(placeholders)).is_some_and(|d| !d.options.is_empty()) {
                    self.open_dropdown(ctx, placeholders);
                }
            }
            Tool::Swatch(index) => {
                toolbar.palette = Palette::Closed;
                self.dirty = true;
                let swatch = &SWATCHES[index];
                if self.edit_message(ctx, area, Edit::Wrap(swatch.tag)) == Outcome::Applied
                    && let Some(toolbar) = self.message_toolbar(id)
                {
                    toolbar.color = swatch.text_color;
                }
            }
        }
    }
}
