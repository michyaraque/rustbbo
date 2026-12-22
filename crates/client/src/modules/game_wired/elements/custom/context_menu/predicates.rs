use proto::messages::WiredVariable;

use super::super::Def;
use super::CONDITIONS;
use super::condition::{CONDITION_PARAMS, Condition};
use crate::modules::game_wired::form::{Block, Caption, Control, ControlId, DetachedId, Form, HeaderOption, List, Text, section};

const LIST_SPACING: i32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PredicateList {
    hint: &'static str,
    index: usize,
    pub(super) rows: Vec<Condition>,
    add: ControlId,
}

impl PredicateList {
    pub(super) fn build(form: &mut Form, claimed: usize, title: &'static str, hint: &'static str) -> Self {
        let mut rows = Vec::with_capacity(CONDITIONS);
        let mut items = vec![Block::Text(Text::multiline(Caption::key(hint)).colored(form.metrics().soft_text_color))];
        for r in 0..CONDITIONS {
            let (row, block) = Condition::build(form, claimed + r * 4, title);
            rows.push(row);
            items.push(block);
        }
        let add = form.add(Control::Button(Caption::key("wiredfurni.context_menu.conditions.add")));
        items.push(Block::Control(add));
        let Block::Section(mut s) = section(Caption::key(title), Block::List(List::vertical(items).spaced(LIST_SPACING))) else {
            unreachable!()
        };
        s.right.push(HeaderOption::Text(Caption::Raw(String::new())));
        let index = form.blocks.len();
        form.blocks.push(Block::Section(s));
        Self { hint, index, rows, add }
    }

    pub(super) fn initialize(&mut self, def: &Def, form: &mut Form, claimed: usize) {
        for (r, row) in self.rows.iter_mut().enumerate() {
            row.init(def, form, 1 + (claimed / 2 + r * 2) * CONDITION_PARAMS);
        }
        self.refresh(form);
    }

    fn refresh(&self, form: &mut Form) {
        let count = self.rows.iter().filter(|r| r.enabled).count();
        for row in &self.rows {
            form.set_visible(row.summary, row.enabled);
        }
        form.set_visible(self.add, count < CONDITIONS);
        let hint = if count == 0 { self.hint } else { "wiredfurni.context_menu.conditions.all" };
        let counter = Caption::Params {
            key: "wiredfurni.context_menu.conditions.count".into(),
            params: vec![("count", count.to_string()), ("max", CONDITIONS.to_string())],
        };
        if let Some(Block::Section(s)) = form.blocks.get_mut(self.index) {
            s.right = vec![HeaderOption::Text(counter)];
            if let Block::List(l) = s.child.as_mut()
                && let Some(Block::Text(t)) = l.items.first_mut()
            {
                t.caption = Caption::key(hint);
            }
        }
    }

    pub(super) fn retarget(&mut self, form: &mut Form, targets: &[i32]) {
        for row in &mut self.rows {
            row.retarget(form, targets);
        }
    }

    pub(super) fn validation_error(&self, form: &Form, variables: &[WiredVariable]) -> Option<String> {
        self.rows.iter().find_map(|r| r.validation_error(form, variables))
    }

    pub(super) fn changed(&mut self, form: &mut Form, control: ControlId, variables: &[WiredVariable]) -> bool {
        if control == self.add {
            if let Some(row) = self.rows.iter_mut().find(|r| !r.enabled) {
                row.reset(form, variables);
                row.enabled = true;
                row.open(form);
            }
            self.refresh(form);
            return true;
        }
        for row in &mut self.rows {
            if control == row.remove {
                row.reset(form, variables);
                self.refresh(form);
                return true;
            }
            if control == row.summary {
                row.open(form);
                return true;
            }
            if control == row.ok {
                row.close(form, variables);
                return true;
            }
            if control == row.sources {
                row.target = form.source_types(row.sources).map_or(row.target, |t| t.selected);
                form.set_visible(row.source, row.target >= 0);
                if let Some(p) = form.variable_mut(row.picker) {
                    let _ = p.set_target(row.target);
                }
                row.summarize(form, variables);
                return true;
            }
            if control == row.mode {
                row.mode_changed(form, variables);
                return true;
            }
            if [row.picker, row.comparison, row.value].contains(&control) {
                row.summarize(form, variables);
                return true;
            }
        }
        false
    }

    pub(super) fn closed(&self, form: &mut Form, frame: DetachedId, variables: &[WiredVariable]) -> bool {
        match self.rows.iter().find(|r| r.frame == frame) {
            Some(row) => {
                row.close(form, variables);
                true
            }
            None => false,
        }
    }
}
