use proto::messages::{LOG_LIST_TYPE_ROOM, WiredTransactionInfo, WiredTransactionLogList};
use ui::layout::Node;

use super::table::{Align, Cell, Column, Table, TableEvent, TableRow};
use super::{Env, disable};

const POLL_PREVIEW_MS: f64 = 20_000.0;
const LOCK_TIMEOUT_MS: f64 = 500.0;
const PREVIEW_AMOUNT: i32 = 10;
const FIRST_PAGE: i32 = 1;
const TRANSACTION_PAGE_SIZE: i32 = 25;

pub struct TransactionRow {
    info: WiredTransactionInfo,
    kind: String,
    withdraws: String,
    deposits: String,
}

impl TableRow for TransactionRow {
    fn id(&self) -> String {
        self.info.transaction_id.to_string()
    }

    fn cell(&self, column: usize) -> Cell {
        match column {
            0 => Cell::text(self.kind.clone()),
            1 => Cell::link(self.info.user_name.clone()).inspectable(false, None),
            2 => Cell::text(self.withdraws.clone()),
            3 => Cell::text(self.deposits.clone()),
            _ => Cell::text(""),
        }
    }

    fn updated(&self, _: usize, _: &Self) -> bool {
        false
    }
}

pub(super) fn summarize(env: &Env, prefix: &str, furni: i32, coins: i32) -> String {
    match (furni, coins) {
        (f, c) if f <= 0 && c <= 0 => "-".into(),
        (f, 0) if f > 0 => env.loc_with(&format!("{prefix}.only_furni"), &[("amount", &f.to_string())]),
        (0, c) if c > 0 => env.loc_with(&format!("{prefix}.only_coins"), &[("amount", &c.to_string())]),
        (f, c) => env.loc_with(
            &format!("{prefix}.furni_and_coins"),
            &[("amount", &f.to_string()), ("amount2", &c.to_string())],
        ),
    }
}

pub enum ChestsAction {
    ConfirmLockAll,
}

pub struct ChestsTab {
    pub table: Table<TransactionRow>,
    logs: Option<Vec<WiredTransactionInfo>>,
    last_request: f64,
    lock_started: Option<f64>,
}

impl ChestsTab {
    pub fn new(table_template: &Node, env: &Env) -> Self {
        let columns = vec![
            Column::new(env.loc("wiredmenu.chests.room_logs.column.type"), 0.28, Align::Center),
            Column::new(env.loc("wiredmenu.chests.room_logs.column.username"), 0.24, Align::Center),
            Column::new(env.loc("wiredmenu.chests.room_logs.column.withdraws"), 0.24, Align::Center),
            Column::new(env.loc("wiredmenu.chests.room_logs.column.deposits"), 0.24, Align::Center),
        ];
        Self {
            table: Table::new(table_template, "chest_", columns, true, true),
            logs: None,
            last_request: f64::NEG_INFINITY,
            lock_started: None,
        }
    }

    pub fn ready(&self) -> bool {
        self.logs.is_some()
    }

    pub fn start_viewing(&mut self, env: &mut Env) {
        self.logs = None;
        self.request(env);
    }

    fn request(&mut self, env: &mut Env) {
        self.last_request = env.now;
        env.send("WiredTransactionGetRoomLogs", |w| {
            w.int(PREVIEW_AMOUNT).int(FIRST_PAGE);
        });
    }

    pub fn update(&mut self, env: &mut Env, node: &mut Node, loading: bool) {
        if self.last_request < env.now - POLL_PREVIEW_MS {
            self.request(env);
        }
        if !loading && self.lock_started.is_some_and(|t| t < env.now - LOCK_TIMEOUT_MS) {
            self.lock_started = None;
            self.update_buttons(env, node);
        }
    }

    pub fn initialize(&mut self, env: &Env, node: &mut Node) {
        self.update_logs(env, node);
        self.update_buttons(env, node);
    }

    pub fn permissions_updated(&self, env: &Env, node: &mut Node) {
        self.update_buttons(env, node);
    }

    pub fn on_logs(&mut self, list: &WiredTransactionLogList, loading: bool, env: &Env, node: &mut Node) {
        if list.amount != PREVIEW_AMOUNT || list.current_page != FIRST_PAGE || list.list_type != LOG_LIST_TYPE_ROOM {
            return;
        }
        self.logs = Some(list.logs.clone());
        if !loading {
            self.update_logs(env, node);
        }
    }

    fn update_buttons(&self, env: &Env, node: &mut Node) {
        let locking = self.lock_started.is_some();
        disable(node, "lock_own_button", !env.write || locking);
        disable(node, "unlock_own_button", !env.write || locking);
        disable(node, "lock_all_button", !env.owner_or_staff || locking);
    }

    fn update_logs(&mut self, env: &Env, node: &mut Node) {
        let logs = self.logs.clone().unwrap_or_default();
        disable(node, "logs_table_container", logs.is_empty());
        let rows = logs
            .into_iter()
            .map(|info| TransactionRow {
                kind: env.loc(&format!("wiredmenu.chests.transaction.type.{}", info.transaction_type)),
                withdraws: summarize(env, "wiredmenu.chests.room_logs", info.withdraw_furni_count, info.withdraw_coins_count),
                deposits: summarize(env, "wiredmenu.chests.room_logs", info.deposit_furni_count, info.deposit_coins_count),
                info,
            })
            .collect();
        self.table.set_rows(rows, env.now);
    }

    fn start_lock_timeout(&mut self, env: &Env, node: &mut Node, loading: bool) {
        self.lock_started = Some(env.now);
        if !loading {
            self.update_buttons(env, node);
        }
    }

    pub fn lock_all_confirmed(&mut self, env: &mut Env, node: &mut Node, loading: bool) {
        env.send("LockAllChests", |w| {
            w.bool(true).bool(true);
        });
        self.start_lock_timeout(env, node, loading);
    }

    pub fn click(&mut self, env: &mut Env, node: &mut Node, path: &[String], loading: bool) -> Option<ChestsAction> {
        if let Some(TableEvent::Link(row, _)) = self.table.click(path) {
            if let Some(user) = self.table.rows().get(row).map(|r| r.info.user_id) {
                env.send("GetExtendedProfile", |w| {
                    w.int(user).bool(true);
                });
            }
            return None;
        }
        let name = path.last()?.as_str();
        if node.find(name).is_some_and(|n| n.state == ui::skin::State::Disabled) {
            return None;
        }
        match name {
            "lock_own_button" | "unlock_own_button" => {
                let lock = name == "lock_own_button";
                env.send("LockAllChests", |w| {
                    w.bool(lock).bool(false);
                });
                self.start_lock_timeout(env, node, loading);
                None
            }
            "lock_all_button" => Some(ChestsAction::ConfirmLockAll),
            "view_in_detail_button" => {
                env.send("WiredTransactionGetRoomLogs", |w| {
                    w.int(TRANSACTION_PAGE_SIZE).int(1);
                });
                None
            }
            _ => None,
        }
    }
}
