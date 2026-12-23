use std::hash::Hash;

use super::{Change, Kind, Response, Tab, TabHead, Ui, Widget};

impl Ui<'_> {
    fn hold(&mut self, view: impl FnOnce(&mut Self), kind: impl FnOnce(Vec<Widget>) -> Kind) -> Response<'_> {
        let (id, change) = self.touched();
        let inside = self.inside(view);
        self.put(id, kind(inside), change.is_some())
    }

    /// Puts what it draws side by side. It can be clicked whole: `if ui.row(|ui| …).clicked() { … }`.
    pub fn row(&mut self, view: impl FnOnce(&mut Self)) -> Response<'_> {
        self.hold(view, Kind::Row)
    }

    /// Puts what it draws one below another, to use it inside a row. It can be clicked whole, as a row.
    pub fn column(&mut self, view: impl FnOnce(&mut Self)) -> Response<'_> {
        self.hold(view, Kind::Column)
    }

    /// Puts what it draws in rows of so many equal columns.
    pub fn grid(&mut self, columns: u32, view: impl FnOnce(&mut Self)) {
        self.hold(view, |cells| Kind::Grid { columns: columns.max(1), cells });
    }

    /// A box of this height whose contents scroll: `ui.list(200, |ui| for note in &self.notes { ui.text(note); })`.
    pub fn list(&mut self, height: u32, view: impl FnOnce(&mut Self)) {
        self.hold(view, |rows| Kind::List { height, rows });
    }

    /// A box with a title around what it draws.
    pub fn group(&mut self, title: impl ToString, view: impl FnOnce(&mut Self)) {
        self.hold(view, |inside| Kind::Group { title: title.to_string(), inside });
    }

    /// Draws something that can only be used while the condition is true, and is grey otherwise.
    pub fn enabled(&mut self, condition: bool, view: impl FnOnce(&mut Self)) {
        let before = self.is_enabled;
        self.is_enabled &= condition;
        view(self);
        self.is_enabled = before;
    }

    /// Tells apart the things of a list that can change, by something of each one that does not:
    /// `for user in Users.all() { ui.id(user.id, |ui| …); }`. It gives back what is drawn last, such as a row to ask `.clicked()`.
    pub fn id<'u, R>(&'u mut self, key: impl Hash, view: impl FnOnce(&'u mut Self) -> R) -> R {
        self.scoped(key, view)
    }

    /// Goes to the tab with this title, among the ones that are drawn after it.
    pub fn open_tab(&mut self, title: impl ToString) {
        self.wanted = Some(title.to_string());
    }

    /// A tab. Those written one after another go together, and only the open one is drawn. When a window has only tabs and they
    /// do not fit in one line, they go in a column on the left that stays in its place.
    pub fn tab(&mut self, title: impl ToString, view: impl FnOnce(&mut Self)) -> Tab<'_> {
        let title = title.to_string();
        let is_next = matches!(self.widgets.last(), Some(Widget { kind: Kind::Tabs { .. }, .. }));
        if !is_next {
            let (id, change) = self.touched();
            if let Some(Change::Picked(index)) = change {
                self.memory.tabs.insert(id, index);
            }
            let chosen = self.memory.tabs.get(&id).copied().unwrap_or_default();
            self.put::<()>(id, Kind::Tabs { heads: Vec::new(), chosen, body: Vec::new() }, false);
        }
        if let Some((id, index)) = self.begin_tab(title) {
            let shown = self.scoped((id, index), |ui| ui.inside(view));
            if let Some(Widget { kind: Kind::Tabs { body, .. }, .. }) = self.widgets.last_mut() {
                *body = shown;
            }
        }
        Tab::of(self.widgets.last_mut())
    }

    /// Adds a tab to the last ones and says which one it is, when it is the open one.
    fn begin_tab(&mut self, title: String) -> Option<(u32, u32)> {
        let Some(Widget { id, kind: Kind::Tabs { heads, chosen, .. }, .. }) = self.widgets.last_mut() else { return None };
        let (id, index) = (*id, heads.len() as u32);
        if self.wanted.take_if(|wanted| *wanted == title).is_some() {
            *chosen = index;
            self.memory.tabs.insert(id, index);
        }
        heads.push(TabHead { title, icon: None, tip: String::new() });
        (index == *chosen).then_some((id, index))
    }
}
