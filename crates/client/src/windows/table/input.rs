use super::{Table, TableRow};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableEvent {
    Selected(Option<usize>),
    Clicked(usize),
    Link(usize, usize),
    Button(usize),
    Edit { row: usize, column: usize, value: String },
}

pub(super) struct Editing {
    pub(super) row: usize,
    pub(super) column: usize,
    pub(super) text: String,
    editable: bool,
}

impl<R: TableRow> Table<R> {
    pub(super) fn name(&self, kind: char, row: usize, column: usize) -> String {
        format!("{}{kind}{row}_{column}", self.prefix)
    }

    fn parse(&self, name: &str) -> Option<(char, usize, usize)> {
        let rest = name.strip_prefix(self.prefix)?;
        let kind = rest.chars().next()?;
        let (row, column) = rest[1..].split_once('_')?;
        Some((kind, row.parse().ok()?, column.parse().ok()?))
    }

    pub fn row_at(&self, path: &[String]) -> Option<usize> {
        path.iter().rev().find_map(|name| self.parse(name)).map(|(_, row, _)| row)
    }

    pub fn owns(&self, path: &[String]) -> bool {
        path.iter().any(|p| p.starts_with(self.prefix))
    }

    pub fn press(&mut self, path: &[String]) -> Vec<TableEvent> {
        let mut out = Vec::new();
        let Some((_, row, _)) = path.iter().rev().find_map(|p| self.parse(p)) else {
            self.click_away();
            return out;
        };
        out.push(TableEvent::Clicked(row));
        self.focused = true;
        self.dirty = true;
        out.extend(self.try_select(Some(row)));
        out
    }

    pub fn press_or_away(&mut self, path: &[String]) -> Vec<TableEvent> {
        if self.owns(path) {
            return self.press(path);
        }
        self.click_away();
        Vec::new()
    }

    pub fn click_away(&mut self) {
        if self.focused {
            self.focused = false;
            self.dirty = true;
        }
    }

    pub fn click(&self, path: &[String]) -> Option<TableEvent> {
        let (kind, row, column) = path.iter().rev().find_map(|p| self.parse(p))?;
        match kind {
            'l' => Some(TableEvent::Link(row, column)),
            'b' => Some(TableEvent::Button(row)),
            _ => None,
        }
    }

    pub fn double_click(&mut self, path: &[String]) -> Option<String> {
        let (_, row, column) = path.iter().rev().find_map(|p| self.parse(p))?;
        let cell = self.rows.get(row)?.cell(column);
        if !cell.inspectable && !cell.editable {
            return None;
        }
        let text = cell.input_value();
        self.editing = Some(Editing { row, column, text: text.clone(), editable: cell.editable });
        self.dirty = true;
        Some(text)
    }

    pub fn type_text(&mut self, text: &str) {
        if let Some(e) = self.editing.as_mut().filter(|e| e.editable && e.text != text) {
            e.text = text.to_string();
            self.dirty = true;
        }
    }

    pub fn submit(&mut self) -> Option<TableEvent> {
        let e = self.editing.take()?;
        self.dirty = true;
        e.editable.then_some(TableEvent::Edit { row: e.row, column: e.column, value: e.text })
    }

    pub fn cancel_edit(&mut self) {
        if self.editing.take().is_some() {
            self.dirty = true;
        }
    }

    pub fn input_name(&self) -> String {
        format!("{}input", self.prefix)
    }
}
