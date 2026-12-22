use assets::gamedata::Variables;
use proto::messages::{NO_LINK_NETWORK, WiredLinkConnection};

use super::pane::{CLOSE, Pane, is_name};
use crate::content::UiContent;
use crate::content::localization::fill;
use crate::modules::game_wired::menu::table::{Align, Cell, Column, TableEvent, TableRow};

const TABLE: &str = "connections_table";
const PREFIX: &str = "link_connections_";
const LOADING_COLOR: u32 = 5_592_405;
const ERROR_COLOR: u32 = 11_351_092;

pub struct ConnectionRow {
    connection: WiredLinkConnection,
    receive_local: String,
    visit: String,
}

impl ConnectionRow {
    fn new(texts: &Variables, connection: WiredLinkConnection) -> Self {
        let key = if connection.receive_local { "wiredlink.receive_local.yes" } else { "wiredlink.receive_local.no" };
        Self { connection, receive_local: texts.get(key).unwrap_or_default(), visit: texts.get("wiredlink.visit_room").unwrap_or_default() }
    }
}

impl TableRow for ConnectionRow {
    fn id(&self) -> String {
        format!("{}:{}", self.connection.room_id, self.connection.furni_id)
    }

    fn cell(&self, column: usize) -> Cell {
        match column {
            0 => Cell::text(self.connection.room_name.clone()).inspectable(false, Some(self.connection.room_name.clone())),
            1 => Cell::text(self.connection.room_id.to_string()),
            2 => Cell::text(self.connection.furni_id.to_string()),
            3 => Cell::text(self.receive_local.clone()),
            _ => Cell::link(self.visit.clone()),
        }
    }

    fn updated(&self, _: usize, _: &Self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionsClick {
    Close,
    Rename,
    Delete,
    Name,
    Visit(i32),
}

fn button(path: &[String]) -> Option<ConnectionsClick> {
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            CLOSE => ConnectionsClick::Close,
            "rename_btn" => ConnectionsClick::Rename,
            "delete_btn" | "delete_caption" => ConnectionsClick::Delete,
            _ => return None,
        })
    })
}

pub struct ConnectionsWindow {
    pub pane: Pane<ConnectionRow>,
    network: String,
    network_name: String,
}

impl ConnectionsWindow {
    pub fn new(ui: &UiContent, texts: &Variables) -> Self {
        let title = |key: &str| texts.get(key).unwrap_or_default();
        let columns = vec![
            Column::new(title("wiredlink.column.room"), 0.28, Align::None),
            Column::new(title("wiredlink.column.room_id"), 0.2, Align::Center),
            Column::new(title("wiredlink.column.furni"), 0.2, Align::Center),
            Column::new(title("wiredlink.column.receive_local"), 0.2, Align::Center),
            Column::new("", 0.12, Align::Center),
        ];
        let table = Pane::table(&ui.wired_menu.table.root, PREFIX, columns, false);
        Self {
            pane: Pane::new(&ui.wired_link.connections.root, TABLE, table),
            network: NO_LINK_NETWORK.into(),
            network_name: String::new(),
        }
    }

    pub fn network(&self) -> &str {
        &self.network
    }

    pub fn show_loading(&mut self, texts: &Variables, network: &str, name: &str) {
        self.network = network.into();
        self.pane.name = name.into();
        self.update_name(texts, name);
        self.pane.table.clear();
        self.pane.status(&texts.get("wiredlink.loading.connections").unwrap_or_default());
        self.pane.status_color(LOADING_COLOR);
        self.pane.show();
    }

    pub fn show_connections(&mut self, texts: &Variables, connections: Vec<WiredLinkConnection>, now: f64) {
        self.pane.table.set_rows(connections.into_iter().map(|c| ConnectionRow::new(texts, c)).collect(), now);
        self.pane.table.reset_scrolling_next_update();
        self.pane.status("");
    }

    pub fn show_error(&mut self, text: &str) {
        self.pane.status(text);
        self.pane.status_color(ERROR_COLOR);
    }

    pub fn update_name(&mut self, texts: &Variables, name: &str) {
        if self.pane.name == self.network_name {
            self.pane.name = name.into();
        }
        self.network_name = name.into();
        self.pane.title(&fill(&texts.get("wiredlink.connections.title").unwrap_or_default(), "name", name));
    }

    pub fn renamed(&mut self, texts: &Variables, name: &str) {
        self.update_name(texts, name);
        self.pane.status("");
    }

    pub fn hide(&mut self) {
        self.pane.hide();
        self.network = NO_LINK_NETWORK.into();
    }

    pub fn click(&self, path: &[String]) -> Option<ConnectionsClick> {
        if let Some(TableEvent::Link(row, _)) = self.pane.table.click(path) {
            return self.pane.table.rows().get(row).map(|r| ConnectionsClick::Visit(r.connection.room_id));
        }
        if is_name(path) { Some(ConnectionsClick::Name) } else { button(path) }
    }
}
