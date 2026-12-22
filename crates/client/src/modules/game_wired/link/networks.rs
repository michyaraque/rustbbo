use std::cmp::Ordering;

use assets::gamedata::Variables;
use proto::messages::WiredLinkNetwork;

use super::pane::{CLOSE, Pane, is_name};
use super::state::LinkState;
use crate::content::UiContent;
use crate::content::localization::fill;
use crate::modules::game_wired::menu::table::{Align, Cell, Column, TableEvent, TableRow};
use crate::modules::game_wired::variables::locale_compare;

const TABLE: &str = "table_view";
const PREFIX: &str = "link_networks_";
const CONNECTED_COLOR: u32 = 2_650_950;
const LINKED_COLOR: u32 = 5_592_405;
const STATUS_COLUMN: usize = 2;
const MANAGE_COLUMN: usize = 3;
const RECEIVE_LOCAL: &str = "receive_local";

#[derive(Clone)]
pub struct NetworkRow {
    network: WiredLinkNetwork,
    current: bool,
    status: String,
    manage: String,
}

impl NetworkRow {
    fn new(texts: &Variables, network: &WiredLinkNetwork, selected: &str) -> Self {
        let current = network.id == selected;
        let key = match (current, network.linked_in_current_room) {
            (true, _) => "wiredlink.status.connected",
            (false, true) => "wiredlink.status.linked_in_room",
            (false, false) => "wiredlink.status.connect",
        };
        Self {
            network: network.clone(),
            current,
            status: texts.get(key).unwrap_or_default(),
            manage: texts.get("wiredlink.manage").unwrap_or_default(),
        }
    }
}

impl TableRow for NetworkRow {
    fn id(&self) -> String {
        self.network.id.clone()
    }

    fn cell(&self, column: usize) -> Cell {
        match column {
            0 => Cell::text(self.network.name.clone()),
            1 => Cell::text(self.network.connection_count.to_string()),
            STATUS_COLUMN if self.current => Cell::text(self.status.clone()).colored(CONNECTED_COLOR),
            STATUS_COLUMN if self.network.linked_in_current_room => Cell::text(self.status.clone()).colored(LINKED_COLOR),
            STATUS_COLUMN => Cell::link(self.status.clone()),
            _ => Cell::link(self.manage.clone()),
        }
    }

    fn updated(&self, _: usize, _: &Self) -> bool {
        false
    }
}

fn order(a: &NetworkRow, b: &NetworkRow) -> Ordering {
    let linked = |row: &NetworkRow| row.network.linked_in_current_room;
    linked(b).cmp(&linked(a)).then_with(|| locale_compare(&a.network.name, &b.network.name))
}

fn merge(rows: &[NetworkRow], removed: &str, updated: Vec<NetworkRow>) -> Vec<NetworkRow> {
    let mut merged: Vec<NetworkRow> = rows.iter().filter(|row| row.network.id != removed).cloned().collect();
    for row in updated {
        match merged.iter_mut().find(|known| known.network.id == row.network.id) {
            Some(known) => *known = row,
            None => merged.push(row),
        }
    }
    merged.sort_by(order);
    merged
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworksClick {
    Close,
    Create,
    Clear,
    ToggleReceive,
    Name,
    Connect(String),
    Manage(String),
}

fn button(path: &[String]) -> Option<NetworksClick> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            CLOSE => NetworksClick::Close,
            "create_btn" => NetworksClick::Create,
            "clear_btn" | "clear_caption" => NetworksClick::Clear,
            RECEIVE_LOCAL | "receive_label_region" | "receive_label" => NetworksClick::ToggleReceive,
            _ => return None,
        })
    })
}

pub struct NetworksWindow {
    pub pane: Pane<NetworkRow>,
    receive_shown: bool,
}

impl NetworksWindow {
    pub fn new(ui: &UiContent, texts: &Variables) -> Self {
        let title = |key: &str| texts.get(key).unwrap_or_default();
        let columns = vec![
            Column::new(title("wiredlink.column.name"), 0.44, Align::None),
            Column::new(title("wiredlink.column.count"), 0.22, Align::Center),
            Column::new(title("wiredlink.column.status"), 0.21, Align::Center),
            Column::new("", 0.13, Align::Center),
        ];
        let table = Pane::table(&ui.wired_menu.table.root, PREFIX, columns, true);
        Self { pane: Pane::new(&ui.wired_link.networks.root, TABLE, table), receive_shown: false }
    }

    pub fn configure(&mut self, texts: &Variables, state: &LinkState, now: f64) {
        let mut rows: Vec<NetworkRow> = state.networks().iter().map(|n| NetworkRow::new(texts, n, state.selected())).collect();
        rows.sort_by(order);
        self.pane.table.set_rows(rows, now);
        self.pane.table.reset_scrolling_next_update();
        self.sync_receive(state);
        self.sync_selected(texts, state);
        self.pane.name.clear();
        self.set_status("");
        self.pane.show();
    }

    pub fn update_rows(&mut self, texts: &Variables, state: &LinkState, removed: &str, networks: &[WiredLinkNetwork], now: f64) {
        let updated = networks.iter().map(|n| NetworkRow::new(texts, n, state.selected())).collect();
        let rows = merge(self.pane.table.rows(), removed, updated);
        self.pane.table.set_rows(rows, now);
    }

    pub fn sync_receive(&mut self, state: &LinkState) {
        self.show_receive(state.receive_local());
    }

    fn show_receive(&mut self, on: bool) {
        self.receive_shown = on;
        self.pane.dialog.window.select(RECEIVE_LOCAL, on);
    }

    pub fn toggle_receive(&mut self) -> bool {
        self.show_receive(!self.receive_shown);
        self.receive_shown
    }

    pub fn sync_selected(&mut self, texts: &Variables, state: &LinkState) {
        let text = match state.network(state.selected()) {
            Some(network) => fill(&texts.get("wiredlink.selected").unwrap_or_default(), "name", &network.name),
            None => texts.get("wiredlink.selected.none").unwrap_or_default(),
        };
        self.pane.caption("selected_text", &text);
    }

    pub fn set_status(&mut self, text: &str) {
        self.pane.status(text);
        self.pane.show_status(!text.is_empty());
    }

    pub fn click(&self, path: &[String]) -> Option<NetworksClick> {
        if let Some(TableEvent::Link(row, column)) = self.pane.table.click(path) {
            let id = self.pane.table.rows().get(row)?.network.id.clone();
            return match column {
                STATUS_COLUMN => Some(NetworksClick::Connect(id)),
                MANAGE_COLUMN => Some(NetworksClick::Manage(id)),
                _ => None,
            };
        }
        if is_name(path) { Some(NetworksClick::Name) } else { button(path) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, name: &str, linked: bool) -> NetworkRow {
        let network = WiredLinkNetwork { id: id.into(), name: name.into(), connection_count: 0, linked_in_current_room: linked };
        NetworkRow::new(&Variables::default(), &network, "1")
    }

    fn ids(rows: &[NetworkRow]) -> Vec<&str> {
        rows.iter().map(|r| r.network.id.as_str()).collect()
    }

    #[test]
    fn linked_networks_come_first_and_then_by_name() {
        let rows = merge(&[row("1", "beta", false), row("2", "zeta", true)], "0", vec![row("3", "alpha", false)]);
        assert_eq!(ids(&rows), ["2", "3", "1"]);
        let rows = merge(&rows, "2", vec![row("1", "aaa", false)]);
        assert_eq!(ids(&rows), ["1", "3"]);
    }

    #[test]
    fn only_free_networks_offer_to_connect() {
        assert_eq!(row("2", "a", false).cell(STATUS_COLUMN), Cell::link(""));
        assert_eq!(row("2", "a", true).cell(STATUS_COLUMN), Cell::text("").colored(LINKED_COLOR));
        assert_eq!(row("1", "a", true).cell(STATUS_COLUMN), Cell::text("").colored(CONNECTED_COLOR));
    }

    #[test]
    fn the_label_toggles_the_checkbox() {
        let path = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(button(&path(&["footer", "receive_label_region", "receive_label"])), Some(NetworksClick::ToggleReceive));
        assert_eq!(button(&path(&["connection_summary", "clear_btn", "clear_caption"])), Some(NetworksClick::Clear));
        assert_eq!(button(&path(&["footer"])), None);
    }
}
