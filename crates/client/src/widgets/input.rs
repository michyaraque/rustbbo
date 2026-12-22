use ui::layout::Node;
use ui::window::Window;

use crate::host::{Focus, State};

pub const TYPE: &str = "illumina_input";
const EMPTY_MESSAGE: &str = "illumina_input:empty_message";
const BUTTON_CAPTION: &str = "illumina_input:button_caption";
const MULTILINE: &str = "illumina_input:multiline";
const DEFAULT_BUTTON: &str = "${widgets.chatinput.say}";
const SINGLE_LINE_HEIGHT: i32 = 28;
const FIELD: &str = "input";
const EMPTY: &str = "empty_message";
pub const SUBMIT: &str = "submit";

pub fn build(widget: &mut Node, template: &Node, localize: impl Fn(&str) -> String) {
    let mut border = template.clone();
    let multiline = widget.var(MULTILINE) == Some("true");
    border.resize(widget.rect.w, if multiline { widget.rect.h } else { SINGLE_LINE_HEIGHT });
    let button = localize(widget.var(BUTTON_CAPTION).unwrap_or(DEFAULT_BUTTON));
    if button.is_empty() {
        border.take(SUBMIT);
    } else if let Some(submit) = border.find_mut(SUBMIT) {
        submit.set_caption(&button);
    }
    if let Some(label) = border.find_mut(EMPTY) {
        label.caption = widget.var(EMPTY_MESSAGE).map(localize).unwrap_or_default();
    }
    if let Some(field) = border.find_mut(FIELD).filter(|_| multiline) {
        field.vars.insert("multiline".into(), "true".into());
    }
    widget.kind = "container".into();
    widget.children = vec![border];
    fit(widget);
}

pub fn fit(widget: &mut Node) {
    let Some(border) = widget.children.first_mut() else { return };
    let end = border.find(SUBMIT).map_or(border.rect.w, |submit| submit.rect.x);
    if let Some(field) = border.find_mut(FIELD) {
        field.rect.w = end - field.rect.x * 2;
    }
}

pub fn set_empty_message(widget: &mut Node, text: String) {
    if let Some(label) = widget.find_mut(EMPTY) {
        label.caption = text;
    }
}

pub fn limit(widget: &mut Node, max_chars: i32) {
    if let Some(field) = widget.find_mut(FIELD) {
        field.vars.insert("max_chars".into(), max_chars.to_string().into());
    }
}

fn show(widget: &mut Node, text: &str, focused: bool) {
    if let Some(field) = widget.find_mut(FIELD) {
        text.clone_into(&mut field.caption);
        field.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
    }
    if let Some(empty) = widget.find_mut(EMPTY) {
        empty.visible = text.is_empty();
    }
}

#[derive(Debug)]
pub struct InputField {
    owner: &'static str,
    field: &'static str,
    widget: &'static str,
    text: String,
    focused: bool,
    outdated: bool,
}

impl InputField {
    pub fn new(owner: &'static str, field: &'static str, widget: &'static str) -> Self {
        Self { owner, field, widget, text: String::new(), focused: false, outdated: true }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn owns(&self, path: &[String]) -> bool {
        path.last().is_some_and(|name| name == FIELD) && path.iter().any(|name| name == self.widget)
    }

    pub fn submits(&self, path: &[String]) -> bool {
        path.iter().any(|name| name == SUBMIT)
    }

    pub fn focus(&self, state: &mut State) {
        state.focus = Some(Focus::new(self.owner, self.field, self.text.clone()));
    }

    pub fn release(&self, state: &mut State) {
        if state.focus.as_ref().is_some_and(|focus| focus.is(self.owner, self.field)) {
            state.focus = None;
        }
    }

    pub fn set(&mut self, state: &mut State, text: &str) {
        text.clone_into(&mut self.text);
        self.outdated = true;
        if state.focus.as_ref().is_some_and(|focus| focus.is(self.owner, self.field)) {
            self.focus(state);
        }
    }

    pub fn sync(&mut self, state: &State, window: &mut Window) {
        let typed = state.focus.as_ref().filter(|focus| focus.is(self.owner, self.field));
        if let Some(focus) = typed.filter(|focus| focus.text != self.text) {
            self.text.clone_from(&focus.text);
            self.outdated = true;
        }
        let focused = typed.is_some();
        if !std::mem::take(&mut self.outdated) && focused == self.focused {
            return;
        }
        self.focused = focused;
        if let Some(widget) = window.node_mut(self.widget) {
            show(widget, &self.text, focused);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::param::H_STRETCH;
    use ui::skin::Rect;

    fn template() -> Node {
        let part =
            |name: &str, x: i32, w: i32, params: u32| Node { name: name.into(), rect: Rect::new(x, 5, w, 17), params, ..Node::default() };
        Node {
            rect: Rect::new(0, 0, 244, 28),
            children: vec![part(SUBMIT, 165, 86, 0), part(EMPTY, 6, 66, 0), part(FIELD, 5, 235, H_STRETCH)],
            ..Node::default()
        }
    }

    fn widget(vars: &[(&str, &str)]) -> Node {
        let vars = vars.iter().map(|(key, value)| ((*key).into(), (*value).into())).collect();
        Node { name: "input_widget".into(), rect: Rect::new(0, 50, 270, 100), vars, ..Node::default() }
    }

    #[test]
    fn a_field_without_button_fills_its_box() {
        let mut node = widget(&[(BUTTON_CAPTION, ""), (MULTILINE, "true"), (EMPTY_MESSAGE, "Write here")]);
        build(&mut node, &template(), str::to_owned);
        assert!(node.find(SUBMIT).is_none());
        assert_eq!(node.children[0].rect, Rect::new(0, 0, 270, 100));
        assert_eq!(node.find(FIELD).map(|field| field.rect.w), Some(260));
        assert_eq!(node.find(EMPTY).map(|label| label.caption.as_str()), Some("Write here"));
    }

    #[test]
    fn a_field_with_button_ends_before_it() {
        let mut node = widget(&[]);
        build(&mut node, &template(), |_| "Say".to_owned());
        assert_eq!(node.children[0].rect.h, SINGLE_LINE_HEIGHT);
        assert_eq!(node.find(FIELD).map(|field| field.rect.w), Some(155));
    }

    #[test]
    fn typed_text_reaches_the_window_and_hides_the_hint() {
        let mut window = Window::new(Node { children: vec![widget(&[])], ..Node::default() });
        build(window.node_mut("input_widget").unwrap(), &template(), str::to_owned);
        let mut state = crate::engine::Engine::new(crate::host::Settings::default(), |_| {}).state;
        let mut field = InputField::new("owner", "chat", "input_widget");
        field.focus(&mut state);
        state.focus.as_mut().unwrap().text = "hello".into();
        field.sync(&state, &mut window);
        assert_eq!((field.text(), window.root.find(FIELD).unwrap().caption.as_str()), ("hello", "hello"));
        assert!(!window.root.find(EMPTY).unwrap().visible);
        field.set(&mut state, "");
        field.sync(&state, &mut window);
        assert!(window.root.find(EMPTY).unwrap().visible);
        assert_eq!(state.focus.as_ref().map(|focus| focus.text.as_str()), Some(""));
    }
}
