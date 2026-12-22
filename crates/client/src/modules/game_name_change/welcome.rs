use proto::messages::{ChangeUserNameInRoom, CheckUserName, NameCheck, NameResult};
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::{NAME, texts};
use crate::content::UiContent;
use crate::host::{Alert, AlertKind, Ctx, Event, Focus};
use crate::content::localization::fill;

const FIELD: &str = "welcome_name";
const CONTENT: &str = "_CONTENT";
const MAIN: &str = "main_view";
const SELECTION: &str = "selection_view";
const CONFIRMATION: &str = "confirmation_view";
const INPUT: &str = "input";
const SUGGESTIONS: &str = "suggestions";
const SUGGESTION_PREFIX: &str = "suggestion_";
const SUGGESTION_COLOR: u32 = 13232628;
const SUGGESTION_OVER: u32 = 11129827;
const SUGGESTION_AREA_HEIGHT: i32 = 150;
const MARGIN: (i32, i32) = (5, 5);
const MIN_SELECTABLE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Panel {
    Main,
    Selection,
    Confirmation,
}

impl Panel {
    fn node(self) -> &'static str {
        match self {
            Self::Main => MAIN,
            Self::Selection => SELECTION,
            Self::Confirmation => CONFIRMATION,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Click {
    Close,
    Change,
    Keep,
    Check,
    Select,
    Confirm,
    Input,
    Suggestion(usize),
}

fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            "header_button_close" | "cancel_selection_button" | "cancel_confirmation_button" => Click::Close,
            "change_name_button" => Click::Change,
            "keep_name_button" => Click::Keep,
            "check_name_button" => Click::Check,
            "select_name_button" => Click::Select,
            "confirm_name_button" => Click::Confirm,
            INPUT => Click::Input,
            other => Click::Suggestion(other.strip_prefix(SUGGESTION_PREFIX)?.parse().ok()?),
        })
    })
}

pub fn flow(widths: &[(i32, i32)], area: (i32, i32)) -> Vec<Option<(i32, i32)>> {
    let (mut x, mut y) = (0, 0);
    widths
        .iter()
        .map(|&(w, h)| {
            if w > area.0 || w < 2 {
                return None;
            }
            if x + w > area.0 {
                x = 0;
                y += h + MARGIN.1;
            }
            if y + h > area.1 {
                return None;
            }
            let at = (x, y);
            x += w + MARGIN.0;
            Some(at)
        })
        .collect()
}

#[derive(Default)]
pub struct Welcome {
    pub window: Option<Window>,
    panel: Option<Panel>,
    checked: Option<String>,
    pending: Option<String>,
    waiting: bool,
    input: String,
    pub placed: bool,
    pub activate: bool,
    pub drag: Option<(i32, i32)>,
}

fn named(mut node: Node, name: &str) -> Node {
    node.name = name.into();
    node.visible = false;
    node
}

impl Welcome {
    fn set(&mut self, name: &str, f: impl FnOnce(&mut Node)) {
        if let Some(n) = self.window.as_mut().and_then(|w| w.node_mut(name)) {
            f(n);
        }
    }

    fn enable(&mut self, name: &str, enabled: bool) {
        if let Some(w) = self.window.as_mut() {
            w.enable(name, enabled);
        }
    }

    fn info(&mut self, text: String) {
        self.set("info_text", |n| n.caption = text);
    }

    pub fn show(&mut self, ctx: &mut Ctx) {
        let (Some(boot), Some(t)) = (ctx.state.boot.clone(), texts(ctx)) else { return };
        let me = ctx.state.me.as_ref().map(|m| m.name.clone()).unwrap_or_default();
        if self.window.is_none() {
            let layouts = &boot.content.ui.name_change;
            let mut root = layouts.welcome.root.clone();
            if let Some(content) = root.find_tag_mut(CONTENT) {
                if let Some(main) = content.children.first_mut() {
                    main.name = MAIN.into();
                }
                content.children.push(named(layouts.selection.root.clone(), SELECTION));
                content.children.push(named(layouts.confirmation.root.clone(), CONFIRMATION));
            }
            fill_names(&mut root, &me);
            self.window = Some(Window::new(root));
            self.placed = false;
            self.panel = None;
        }
        self.caption(&t.get("tutorial.name_change.title.main"));
        self.show_panel(Panel::Main);
        self.activate = true;
    }

    fn caption(&mut self, text: &str) {
        if let Some(w) = self.window.as_mut() {
            w.root.set_caption(text);
        }
    }

    fn show_panel(&mut self, panel: Panel) {
        self.waiting = false;
        let Some(window) = self.window.as_mut() else { return };
        for p in [Panel::Main, Panel::Selection, Panel::Confirmation] {
            window.show(p.node(), p == panel);
        }
        self.panel = Some(panel);
        let size = window.root.find(panel.node()).map(|n| (n.rect.w, n.rect.h));
        let content = window.root.find_tag(CONTENT).map(|n| (n.rect.w, n.rect.h));
        if let (Some(view), Some(content)) = (size, content) {
            let (w, h) = (window.root.rect.w + view.0 - content.0, window.root.rect.h + view.1 - content.1);
            window.root.resize(w, h);
        }
        window.arrange();
    }

    pub fn hide(&mut self, ctx: &mut Ctx) {
        self.window = None;
        self.panel = None;
        self.checked = None;
        self.pending = None;
        self.waiting = false;
        self.input.clear();
        self.drag = None;
        if ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, FIELD)) {
            ctx.state.focus = None;
        }
    }

    fn normal_view(&mut self, ctx: &Ctx) {
        let Some(t) = texts(ctx) else { return };
        self.info(t.get("help.tutorial.name.info"));
        self.set(SUGGESTIONS, |n| n.visible = false);
    }

    fn show_selection(&mut self, ctx: &Ctx) {
        let Some(t) = texts(ctx) else { return };
        self.caption(&t.get("tutorial.name_change.title.select"));
        self.enable("select_name_button", false);
        self.normal_view(ctx);
        self.show_panel(Panel::Selection);
    }

    fn show_confirmation(&mut self, ctx: &Ctx) {
        let Some(t) = texts(ctx) else { return };
        self.caption(&t.get("tutorial.name_change.title.confirm"));
        let name = self.checked.clone().unwrap_or_default();
        self.set("final_name", |n| n.caption = name);
        self.show_panel(Panel::Confirmation);
    }

    fn wait_begin(&mut self, ctx: &Ctx) {
        let Some(t) = texts(ctx) else { return };
        for name in ["select_name_button", "check_name_button", INPUT] {
            self.enable(name, false);
        }
        self.info(t.get("help.tutorial.name.wait_while_checking"));
        self.waiting = true;
    }

    fn wait_end(&mut self, select: bool) {
        if select {
            self.enable("select_name_button", true);
        }
        self.enable("check_name_button", true);
        self.enable(INPUT, true);
        self.waiting = false;
    }

    fn set_input(&mut self, ctx: &mut Ctx, text: String) {
        if let Some(focus) = ctx.state.focus.as_mut().filter(|f| f.is(NAME, FIELD)) {
            focus.text = text.clone();
        }
        self.input = text;
    }

    fn available(&mut self, ctx: &mut Ctx) {
        let Some(t) = texts(ctx) else { return };
        self.wait_end(true);
        let name = self.checked.clone().unwrap_or_default();
        self.info(fill(&t.get("help.tutorial.name.available"), "name", &name));
        self.set_input(ctx, name);
        self.set(SUGGESTIONS, |n| n.visible = false);
    }

    fn not_available(&mut self, ctx: &mut Ctx, check: &NameCheck) {
        let (Some(t), Some(boot)) = (texts(ctx), ctx.state.boot.clone()) else { return };
        self.wait_end(false);
        if self.panel != Some(Panel::Selection) {
            self.show_selection(ctx);
        }
        self.pending = None;
        self.checked = None;
        let text = match check.result {
            NameResult::InUse => Some(fill(&t.get("help.tutorial.name.taken"), "name", &check.name)),
            NameResult::NotValid => Some(fill(&t.get("help.tutorial.name.invalid"), "name", &check.name)),
            NameResult::TooLong => Some(t.get("help.tutorial.name.long")),
            NameResult::TooShort => Some(t.get("help.tutorial.name.short")),
            NameResult::ChangeNotAllowed => Some(t.get("help.tutorial.name.change_not_allowed")),
            NameResult::MergeHotelDown => Some(t.get("help.tutorial.name.merge_hotel_down")),
            _ => None,
        };
        if let Some(text) = text {
            self.info(text);
        }
        if matches!(check.result, NameResult::MergeHotelDown | NameResult::ChangeNotAllowed) {
            self.set(SUGGESTIONS, |n| n.visible = false);
            return;
        }
        let items = suggestion_items(&boot.content.ui, &mut ctx.state.text, &check.suggestions);
        self.set(SUGGESTIONS, |n| {
            n.visible = true;
            n.children = items;
        });
        if let Some(w) = self.window.as_mut() {
            w.arrange();
        }
    }

    pub fn on_check(&mut self, ctx: &mut Ctx, check: &NameCheck) {
        if self.window.is_none() {
            return;
        }
        if check.result != NameResult::Ok {
            self.not_available(ctx, check);
            return;
        }
        self.checked = Some(check.name.clone());
        if self.pending == self.checked {
            self.show_confirmation(ctx);
        } else {
            self.available(ctx);
        }
    }

    pub fn on_change_result(&mut self, ctx: &mut Ctx, check: &NameCheck) {
        if check.result == NameResult::Ok {
            let Some(t) = texts(ctx) else { return };
            let summary = fill(&t.get("help.tutorial.name.changed"), "name", &check.name);
            ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: "${generic.notice}".into(), summary }));
            self.hide(ctx);
        } else if self.window.is_some() {
            self.not_available(ctx, check);
        }
    }

    fn check_name(&mut self, ctx: &mut Ctx, name: String) {
        ctx.post(&CheckUserName(name));
        self.wait_begin(ctx);
    }

    pub fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        let Some(window) = self.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y)) else { return false };
        let path = window.hit(x, y).unwrap_or_default();
        let refs: Vec<&str> = path.iter().map(String::as_str).collect();
        let disabled = window.node_at(&refs).is_some_and(|n| n.state == State::Disabled);
        let suggestions = window.root.find(SUGGESTIONS).map(|n| n.children.iter().map(|c| c.caption.clone()).collect::<Vec<_>>());
        let click = classify(&path).filter(|_| !disabled);
        if !matches!(click, Some(Click::Input)) && ctx.state.focus.as_ref().is_some_and(|f| f.is(NAME, FIELD)) {
            ctx.state.focus = None;
        }
        let me = ctx.state.me.as_ref().map(|m| m.name.clone()).unwrap_or_default();
        match click {
            Some(Click::Close) => self.hide(ctx),
            Some(Click::Change) => self.show_selection(ctx),
            Some(Click::Keep) => {
                self.checked = Some(me);
                self.show_confirmation(ctx);
            }
            Some(Click::Check) => {
                let name = self.input.clone();
                self.check_name(ctx, name);
            }
            Some(Click::Select) => {
                let name = self.input.clone();
                if name.is_empty() {
                    return true;
                }
                if self.checked.as_deref() != Some(name.as_str()) {
                    self.pending = Some(name.clone());
                    self.check_name(ctx, name);
                } else {
                    self.show_confirmation(ctx);
                }
            }
            Some(Click::Confirm) => {
                if let Some(name) = self.checked.clone() {
                    ctx.post(&ChangeUserNameInRoom(name));
                }
            }
            Some(Click::Input) => ctx.state.focus = Some(Focus::new(NAME, FIELD, self.input.clone())),
            Some(Click::Suggestion(i)) => {
                self.wait_end(true);
                self.normal_view(ctx);
                if let Some(name) = suggestions.and_then(|s| s.get(i).cloned()) {
                    self.set_input(ctx, name);
                }
            }
            None => {}
        }
        true
    }

    pub fn press(&mut self, ctx: &Ctx, x: i32, y: i32) {
        if let Some(w) = self.window.as_ref().filter(|w| w.accepts(&ctx.state.ui, x, y) && w.drag_handle(x, y)) {
            self.drag = Some((x - w.origin.0, y - w.origin.1));
        }
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let Some(window) = self.window.as_mut() else { return };
        if let Some((dx, dy)) = self.drag {
            window.origin = (x - dx, y - dy);
        }
        window.hover(x, y, false);
        let over = window.hit(x, y).and_then(|p| p.last().and_then(|n| n.strip_prefix(SUGGESTION_PREFIX)?.parse::<usize>().ok()));
        if let Some(list) = window.node_mut(SUGGESTIONS) {
            for (i, item) in list.children.iter_mut().enumerate() {
                item.color = Some(if over == Some(i) { SUGGESTION_OVER } else { SUGGESTION_COLOR });
            }
        }
    }

    pub fn update(&mut self, ctx: &mut Ctx) {
        let Some(window) = self.window.as_ref() else { return };
        let max = window.root.find(INPUT).and_then(|n| n.var("max_chars")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(usize::MAX);
        let focused = match ctx.state.focus.as_mut().filter(|f| f.is(NAME, FIELD)) {
            Some(focus) => {
                if focus.text.chars().count() > max {
                    focus.text = focus.text.chars().take(max).collect();
                }
                if focus.text != self.input {
                    self.input = focus.text.clone();
                    if !self.waiting {
                        let selectable = self.input.chars().count() > MIN_SELECTABLE;
                        self.enable("select_name_button", selectable);
                    }
                }
                true
            }
            None => false,
        };
        let text = self.input.clone();
        self.set(INPUT, |n| {
            n.caption = text;
            n.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
        });
    }
}

fn fill_names(node: &mut Node, name: &str) {
    if node.caption.contains("%name%") {
        node.caption = fill(&node.caption, "name", name);
    }
    for child in &mut node.children {
        fill_names(child, name);
    }
}

fn suggestion_items(ui: &UiContent, text: &mut crate::engine::text::TextCache, names: &[String]) -> Vec<Node> {
    let template = &ui.name_change.suggestion.root;
    let sized: Vec<Node> = names
        .iter()
        .map(|name| {
            let mut item = template.clone();
            item.caption = name.clone();
            let mut window = Window::new(item);
            crate::windows::autosize(&mut window, ui, text);
            window.root.into_node()
        })
        .collect();
    let widths: Vec<(i32, i32)> = sized.iter().map(|n| (n.rect.w, n.rect.h)).collect();
    let area = ui.name_change.selection.root.find(SUGGESTIONS).map_or(0, |n| n.rect.w);
    flow(&widths, (area, SUGGESTION_AREA_HEIGHT))
        .into_iter()
        .zip(sized)
        .enumerate()
        .filter_map(|(i, (at, mut node))| {
            let (x, y) = at?;
            node.rect.x += x;
            node.rect.y += y;
            node.name = format!("{SUGGESTION_PREFIX}{i}").into();
            node.color = Some(SUGGESTION_COLOR);
            Some(node)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_wrap_and_drop_what_does_not_fit() {
        let placed = flow(&[(100, 16), (100, 16), (100, 16), (300, 16), (1, 16)], (280, 40));
        assert_eq!(placed, vec![Some((0, 0)), Some((105, 0)), Some((0, 21)), None, None]);
        let tall = flow(&[(200, 16), (200, 16), (200, 16)], (280, 40));
        assert_eq!(tall, vec![Some((0, 0)), Some((0, 21)), None]);
    }

    #[test]
    fn clicks_name_the_welcome_actions() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", SELECTION, SUGGESTIONS, "suggestion_2"])), Some(Click::Suggestion(2)));
        assert_eq!(classify(&path(&["", CONFIRMATION, "cancel_confirmation_button"])), Some(Click::Close));
        assert_eq!(classify(&path(&["", MAIN, "keep_name_button"])), Some(Click::Keep));
    }
}
