use ui::layout::Node;

use super::super::Env;
use super::super::link::TabId;
use super::View;
use crate::windows::table::{Table, TableEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TableId {
    Monitor,
    List,
    Properties,
    Texts,
    Inspection,
    Chests,
}

impl TableId {
    pub(super) const ALL: [TableId; 6] = [Self::Monitor, Self::List, Self::Properties, Self::Texts, Self::Inspection, Self::Chests];

    pub(super) fn tab(self) -> TabId {
        match self {
            Self::Monitor => TabId::Monitor,
            Self::List | Self::Properties | Self::Texts => TabId::Overview,
            Self::Inspection => TabId::Inspection,
            Self::Chests => TabId::Chests,
        }
    }

    pub(super) fn container(self) -> &'static str {
        match self {
            Self::Monitor => "log_table_container",
            Self::List => "variable_list_container",
            Self::Properties => "variable_properties_table_container",
            Self::Texts => "variable_texts_table_container",
            Self::Inspection => "variable_values_table_container",
            Self::Chests => "logs_table_container",
        }
    }
}

impl View {
    pub(super) fn table_away(&mut self, id: TableId) {
        match id {
            TableId::Monitor => self.monitor.table.click_away(),
            TableId::List => self.overview.list.click_away(),
            TableId::Properties => self.overview.properties.click_away(),
            TableId::Texts => self.overview.texts.click_away(),
            TableId::Inspection => self.inspection.table.click_away(),
            TableId::Chests => self.chests.table.click_away(),
        }
    }

    fn table_mut(&mut self, id: TableId) -> TableRef<'_> {
        match id {
            TableId::Monitor => TableRef::Monitor(&mut self.monitor.table),
            TableId::List => TableRef::List(&mut self.overview.list),
            TableId::Properties => TableRef::Properties(&mut self.overview.properties),
            TableId::Texts => TableRef::Texts(&mut self.overview.texts),
            TableId::Inspection => TableRef::Inspection(&mut self.inspection.table),
            TableId::Chests => TableRef::Chests(&mut self.chests.table),
        }
    }

    pub fn double_click(&mut self, x: i32, y: i32) -> Option<String> {
        let path = self.window.hit(x, y)?;
        let tab = self.active?;
        for id in TableId::ALL.into_iter().filter(|t| t.tab() == tab) {
            let text = self.table_mut(id).double_click(&path);
            if text.is_some() {
                self.editing = Some(id);
                return text;
            }
        }
        None
    }

    pub fn typed(&mut self, text: Option<&str>) {
        let Some(id) = self.editing else { return };
        match text {
            Some(t) => self.table_mut(id).type_text(t),
            None => self.cancel_cell(),
        }
    }

    pub fn submit_cell(&mut self, env: &mut Env, text: &str) {
        let Some(id) = self.editing.take() else { return };
        let mut table = self.table_mut(id);
        table.type_text(text);
        if let Some(TableEvent::Edit { row, column, value }) = table.submit()
            && id == TableId::Inspection
        {
            self.inspection.edit(env, row, column, &value);
        }
    }

    pub fn cancel_cell(&mut self) {
        if let Some(id) = self.editing.take() {
            self.table_mut(id).cancel_edit();
        }
    }
}

pub(super) enum TableRef<'a> {
    Monitor(&'a mut Table<super::super::monitor::ErrorRow>),
    List(&'a mut Table<super::super::overview::VariableRow>),
    Properties(&'a mut Table<super::super::overview::PropertyRow>),
    Texts(&'a mut Table<super::super::overview::TextRow>),
    Inspection(&'a mut Table<super::super::inspection::ValueRow>),
    Chests(&'a mut Table<super::super::chests::TransactionRow>),
}

macro_rules! each {
    ($self:ident, |$t:ident| $body:expr) => {
        match $self {
            TableRef::Monitor($t) => $body,
            TableRef::List($t) => $body,
            TableRef::Properties($t) => $body,
            TableRef::Texts($t) => $body,
            TableRef::Inspection($t) => $body,
            TableRef::Chests($t) => $body,
        }
    };
}

impl TableRef<'_> {
    fn double_click(&mut self, path: &[String]) -> Option<String> {
        each!(self, |t| t.double_click(path))
    }

    fn type_text(&mut self, text: &str) {
        each!(self, |t| t.type_text(text))
    }

    fn submit(&mut self) -> Option<TableEvent> {
        each!(self, |t| t.submit())
    }

    fn cancel_edit(&mut self) {
        each!(self, |t| t.cancel_edit())
    }

    pub(super) fn sync_scroll(&mut self, node: &Node) {
        each!(self, |t| t.sync_scroll(node))
    }

    pub(super) fn animate(&mut self, now: f64) -> bool {
        each!(self, |t| t.animate(now))
    }

    pub(super) fn is_dirty(&self) -> bool {
        each!(self, |t| t.is_dirty())
    }

    pub(super) fn render(&mut self, node: &mut Node, now: f64, measure: impl FnMut(&Node) -> i32) {
        each!(self, |t| t.render(node, now, measure))
    }
}
