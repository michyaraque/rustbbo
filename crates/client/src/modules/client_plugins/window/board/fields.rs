use std::borrow::Cow;

use plugins::ui::{Change, Kind, PartValue, Touch, Widget, number_text};
use ui::layout::Node;
use ui::property::DISPLAY_AS_PASSWORD;
use ui::window::Caret;

use super::super::markup::MORE;
use super::super::names::Name;
use super::{Board, parts, visit};
use crate::host::{Ctx, Focus};
use crate::modules::client_plugins::NAME;

const FAINT: u8 = 0x8a;
const PASSWORD: &str = "password";

pub struct Field<'a> {
    pub id: u32,
    value: Cow<'a, str>,
    placeholder: &'a str,
    is_number: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    id: u32,
    was: String,
    text: String,
}

fn number_of(text: &str, kind: &Kind) -> Option<f64> {
    let Kind::Number { least, most, decimals, .. } = kind else { return None };
    let number: f64 = text.trim().replace(',', ".").parse().ok()?;
    let shown = number_text(number.clamp(*least, *most), *decimals);
    shown.parse().ok().filter(|_| number.is_finite())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Marked {
    focused: Option<u32>,
    text: Option<String>,
    spun: Option<String>,
}

pub fn stepped(kind: &Kind, value: f64, arrow: u32) -> f64 {
    let Kind::Number { step, .. } = kind else { return value };
    let by = if arrow as usize == MORE { *step } else { -*step };
    number_of(&(value + by).to_string(), kind).unwrap_or(value)
}

pub fn fields(widgets: &[Widget]) -> Vec<Field<'_>> {
    let mut found = Vec::new();
    visit(widgets, &mut |widget| {
        let id = widget.id;
        match &widget.kind {
            Kind::Input { value, placeholder, .. } => {
                found.push(Field { id, value: value.into(), placeholder, is_number: false });
            }
            Kind::Number { value, decimals, .. } => {
                found.push(Field { id, value: number_text(*value, *decimals).into(), placeholder: "", is_number: true });
            }
            _ => {}
        }
        found.extend(parts(widget).iter().filter_map(|part| match &part.value {
            PartValue::Field(value) => Some(Field { id: part.id, value: value.into(), placeholder: "", is_number: false }),
            _ => None,
        }));
    });
    found
}

impl Board {
    fn name_of(&self, id: u32) -> Option<&'static str> {
        self.seat.field(self.fields.iter().position(|field| *field == id)?)
    }

    pub(super) fn focused(&self, ctx: &Ctx) -> Option<u32> {
        let focus = ctx.state.focus.as_ref().filter(|focus| focus.owner == NAME)?;
        self.fields.get(self.seat.index(focus.field)?).copied()
    }

    pub fn turns_field(&mut self, ctx: &Ctx) -> bool {
        let marked = Marked {
            focused: self.focused(ctx),
            text: self.draft.as_ref().map(|draft| draft.text.clone()),
            spun: self.spin.as_ref().and_then(|spin| self.spun_text(spin.id)),
        };
        if self.marked == marked {
            return false;
        }
        self.marked = marked;
        true
    }

    pub fn write_fields(&self, ctx: &Ctx, root: &mut Node) {
        let focused = self.focused(ctx);
        for field in fields(&self.widgets) {
            let Some(node) = root.find_mut(&Name::Field(field.id).to_string()) else { continue };
            let is_focused = focused == Some(field.id);
            let is_faint = field.value.is_empty() && !is_focused && !field.placeholder.is_empty();
            let draft = self.draft.as_ref().filter(|draft| draft.id == field.id).map(|draft| draft.text.clone());
            let own = draft.or_else(|| self.spun_text(field.id));
            let text = if is_faint { field.placeholder } else { own.as_deref().unwrap_or(&field.value) };
            text.clone_into(&mut node.caption);
            node.set_caret(Caret::when(is_focused));
            if &*node.kind == PASSWORD {
                node.write_var(DISPLAY_AS_PASSWORD, if is_faint { "false" } else { "true" });
            }
            if is_faint {
                node.set_text_color(format!("0x{:06x}", self.coat().tone(FAINT).number()));
            }
        }
    }

    pub fn focus(&mut self, ctx: &mut Ctx, id: u32) {
        let field = fields(&self.widgets).into_iter().find(|field| field.id == id).map(|field| (field.value.into_owned(), field.is_number));
        if let (Some((value, is_number)), Some(name)) = (field, self.name_of(id)) {
            self.finished = self.finish();
            let value = self.spun_text(id).unwrap_or(value);
            self.draft = is_number.then(|| Draft { id, was: value.clone(), text: value.clone() });
            self.typed.clone_from(&value);
            if is_number {
                ctx.state.text.field.ignore_press();
            }
            ctx.state.focus = Some(if is_number { Focus::tabbed(NAME, name, value) } else { Focus::new(NAME, name, value) });
        }
    }

    fn finish(&mut self) -> Option<Touch> {
        let Draft { id, was, text } = self.draft.take()?;
        let number = number_of(&text, &self.find(id).filter(|widget| widget.is_enabled && was != text)?.kind)?;
        self.expect(id, number);
        Some(Touch { id, change: Change::Number(number) })
    }

    pub(super) fn drafted(&mut self, id: u32) -> Option<f64> {
        let draft = self.draft.take_if(|draft| draft.id == id)?;
        number_of(&draft.text, &self.find(id)?.kind)
    }

    pub fn typed(&mut self, ctx: &Ctx) -> Option<Touch> {
        if let Some(news) = self.canvases.news(ctx.state) {
            return Some(news);
        }
        if self.finished.is_some() {
            return self.finished.take();
        }
        if let Some(spun) = self.spun(ctx.time()) {
            return Some(spun);
        }
        let focused = self.focused(ctx);
        if self.draft.as_ref().is_some_and(|draft| focused != Some(draft.id)) {
            return self.finish();
        }
        let id = focused?;
        let text = &ctx.state.focus.as_ref()?.text;
        if let Some(draft) = &mut self.draft {
            draft.text.clone_from(text);
            return None;
        }
        if *text == self.typed {
            return None;
        }
        self.typed.clone_from(text);
        Some(Touch { id, change: Change::Text(text.clone()) })
    }

    pub fn agree(&mut self, ctx: &mut Ctx) {
        let Some(id) = self.focused(ctx).filter(|_| self.draft.is_none()) else { return };
        let Some(field) = fields(&self.widgets).into_iter().find(|field| field.id == id) else { return };
        if field.value != self.typed {
            self.typed = field.value.into_owned();
            if let Some(focus) = ctx.state.focus.as_mut() {
                *focus = Focus::new(NAME, focus.field, self.typed.clone());
            }
        }
    }

    pub fn leave(&self, ctx: &mut Ctx) {
        if self.focused(ctx).is_some() {
            ctx.state.focus = None;
        }
    }

    pub fn owns(&self, focus: &Focus) -> bool {
        focus.owner == NAME && self.seat.index(focus.field).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::edit::Selection;

    use crate::engine::Engine;
    use crate::host::{Event, Settings};

    const HEIGHT: u32 = 4;
    const NAME_OF_IT: u32 = 9;

    fn board() -> Board {
        let height = Kind::Number { label: String::new(), value: 1.5, least: 0.0, most: 80.0, decimals: 2, step: 0.1 };
        let [label, value, placeholder] = [(); 3].map(|()| String::new());
        let name = Kind::Input { label, value, placeholder, longest: 0, lines: 1, is_secret: false };
        let widgets = vec![Widget::new(HEIGHT, height), Widget::new(NAME_OF_IT, name)];
        Board { fields: vec![HEIGHT, NAME_OF_IT], widgets, ..Board::new() }
    }

    fn written(text: &str, leave: impl FnOnce(&mut Board, &mut Ctx)) -> Option<Change> {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: NAME };
        let mut board = board();
        board.focus(&mut ctx, HEIGHT);
        assert_eq!(ctx.state.focus.as_ref().map(|focus| focus.selection), Some(Selection::range(0, "1.50".len())), "writing replaces it");
        for end in 1..=text.len() {
            ctx.state.focus.as_mut().expect("the field").text = text[..end].to_owned();
            assert_eq!(board.typed(&ctx), None, "each digit is not a change");
            board.agree(&mut ctx);
            assert_eq!(ctx.state.focus.as_ref().map(|focus| focus.text.as_str()), Some(&text[..end]));
        }
        leave(&mut board, &mut ctx);
        let told = board.typed(&ctx);
        assert_eq!(board.typed(&ctx), None, "it is told once");
        told.map(|touch| touch.change)
    }

    fn enter(board: &mut Board, ctx: &mut Ctx) {
        let focus = ctx.state.focus.clone().expect("the field");
        board.follow(ctx, &Event::Submit { focus });
    }

    #[test]
    fn a_number_changes_with_enter_or_when_its_field_is_left() {
        let number = |value| Some(Change::Number(value));
        assert_eq!(written("12.25", enter), number(12.25));
        assert_eq!(written("12,256", |_, ctx| ctx.state.focus = None), number(12.26));
        assert_eq!(written("3", |board, ctx| board.focus(ctx, NAME_OF_IT)), number(3.0));
        assert_eq!(written("900", enter), number(80.0));
    }

    #[test]
    fn a_password_is_hidden_and_its_placeholder_is_not() {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: NAME };
        let shown = |value: &str| {
            let placeholder = "Paste the token".to_owned();
            let token = Kind::Input { label: String::new(), value: value.to_owned(), placeholder, longest: 0, lines: 1, is_secret: true };
            let board = Board { fields: vec![NAME_OF_IT], widgets: vec![Widget::new(NAME_OF_IT, token)], ..Board::new() };
            let field = Node { kind: PASSWORD.into(), name: Name::Field(NAME_OF_IT).to_string().into(), ..Node::default() };
            let mut root = Node { children: vec![field], ..Node::default() };
            board.write_fields(&ctx, &mut root);
            (root.children[0].caption.clone(), root.children[0].var(DISPLAY_AS_PASSWORD).map(str::to_owned))
        };
        assert_eq!(shown(""), ("Paste the token".to_owned(), Some("false".to_owned())));
        assert_eq!(shown("MTA.test-token"), ("MTA.test-token".to_owned(), Some("true".to_owned())));
    }

    #[test]
    fn its_arrows_stop_at_the_limits() {
        let height = Kind::Number { label: String::new(), value: 1.5, least: 0.0, most: 80.0, decimals: 2, step: 0.1 };
        assert_eq!([stepped(&height, 1.5, 0), stepped(&height, 1.5, 1)], [1.6, 1.4]);
        assert_eq!([stepped(&height, 80.0, 0), stepped(&height, 0.05, 1)], [80.0, 0.0]);
    }

    #[test]
    fn escape_and_what_is_not_a_number_change_nothing() {
        let escape = |board: &mut Board, ctx: &mut Ctx| {
            let focus = ctx.state.focus.clone().expect("the field");
            _ = board.follow(ctx, &Event::Cancel { focus });
        };
        assert_eq!(written("12", escape), None);
        assert_eq!(written("high", enter), None);
        assert_eq!(written("nan", enter), None);
        assert_eq!(written("1.50", enter), None);
    }
}
