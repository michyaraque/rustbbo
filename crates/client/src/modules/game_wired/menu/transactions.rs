use proto::messages::{LOG_LIST_TYPE_CHEST, WiredTransactionInfo, WiredTransactionLogList};
use ui::layout::Node;
use ui::skin::State as SkinState;

use super::chests::summarize;
use super::paged::{Nav, PAGE_INPUT, PagedWindow, last_page};
use crate::windows::table::{Align, Cell, Column, TableEvent, TableRow};
use super::{Env, set_caption};

pub const PAGE_SIZE: i32 = 25;
const REQUEST_PAGERATELIMIT_MS: f64 = 280.0;
const TABLE_PREFIX: &str = "transactions_";

pub struct TransactionLogRow {
    info: WiredTransactionInfo,
    kind: String,
    withdraws: String,
    deposits: String,
    details: String,
}

impl TransactionLogRow {
    fn new(env: &Env, info: WiredTransactionInfo) -> Self {
        let kind = env.loc(&format!("wired_transactions.type.{}", info.transaction_type));
        let withdraws = summarize(env, "wiredchests.logs", info.withdraw_furni_count, info.withdraw_coins_count);
        let deposits = summarize(env, "wiredchests.logs", info.deposit_furni_count, info.deposit_coins_count);
        let details = env.loc("wiredchests.logs.details_text");
        Self { info, kind, withdraws, deposits, details }
    }
}

impl TableRow for TransactionLogRow {
    fn id(&self) -> String {
        self.info.transaction_id.to_string()
    }

    fn cell(&self, column: usize) -> Cell {
        match column {
            0 => Cell::text(self.kind.clone()),
            1 => Cell::text(self.info.readable_timestamp.clone()),
            2 => Cell::link(self.info.user_name.clone()).inspectable(false, None),
            3 => Cell::text(self.withdraws.clone()),
            4 => Cell::text(self.deposits.clone()),
            5 => Cell::text(self.info.chest_count.to_string()),
            6 => Cell::link(self.details.clone()),
            _ => Cell::text(""),
        }
    }

    fn updated(&self, _: usize, _: &Self) -> bool {
        false
    }
}

pub enum TransactionAction {
    FocusPage(String),
}

#[derive(Default)]
pub struct TransactionLogs {
    pub view: Option<PagedWindow<TransactionLogRow>>,
    list: Option<WiredTransactionLogList>,
}

impl TransactionLogs {
    pub fn on_list(&mut self, env: &mut Env, layout: &Node, table: &Node, list: WiredTransactionLogList, screen: (i32, i32)) {
        self.list = Some(list);
        let view = self.view.get_or_insert_with(|| {
            let col = |key: &str, width: f32| Column::new(env.loc_or(key, key), width, Align::Center);
            let columns = vec![
                col("wiredchests.logs.col.type", 0.17),
                col("wiredchests.logs.col.timestamp", 0.15),
                col("wiredchests.logs.col.username", 0.14),
                col("wiredchests.logs.col.withdraws", 0.14),
                col("wiredchests.logs.col.deposits", 0.14),
                col("wiredchests.logs.col.chests", 0.12),
                col("wiredchests.logs.col.details", 0.14),
            ];
            PagedWindow::new(layout, table, TABLE_PREFIX, columns, true)
        });
        let Some(list) = self.list.as_ref() else { return };
        let root = &mut view.window.root;
        set_caption(root, "list_type_value", env.loc(&format!("wiredchests.logs.type.{}", list.list_type)));
        let id_key = if list.list_type == LOG_LIST_TYPE_CHEST { "wiredchests.logs.chest_id" } else { "wiredchests.logs.room_id" };
        set_caption(root, "id_key", env.loc(id_key));
        set_caption(root, "id_value", list.list_id.to_string());
        let last = last_page(list.total_logs, PAGE_SIZE);
        let text = env.loc("wiredchests.logs.bottom_text");
        view.page_loaded_with(list.current_page, last, list.total_logs, &text, "transaction_count");
        let rows = list.logs.iter().cloned().map(|info| TransactionLogRow::new(env, info)).collect();
        view.table.set_rows(rows, env.now);
        view.table.reset_scrolling_next_update();
        view.show(screen);
    }

    pub fn navigate(&mut self, env: &mut Env, nav: Nav, typed: Option<&str>) {
        let Some(list) = self.list.clone() else { return };
        let last = last_page(list.total_logs, PAGE_SIZE);
        let target = match nav {
            Nav::First => Some(1),
            Nav::Previous => Some(list.current_page - 1),
            Nav::Next => Some(list.current_page + 1),
            Nav::Last => Some(last),
            Nav::Refresh => Some(list.current_page),
            Nav::PageInput => {
                let (shown, wanted) = PagedWindow::<TransactionLogRow>::input_page(typed.unwrap_or_default(), list.current_page, last);
                if let Some(view) = self.view.as_mut() {
                    set_caption(&mut view.window.root, PAGE_INPUT, shown.to_string());
                }
                wanted
            }
            Nav::Close => {
                if let Some(view) = self.view.as_mut() {
                    view.hide();
                }
                None
            }
        };
        let Some(page) = target else { return };
        let Some(view) = self.view.as_mut() else { return };
        if !view.request_page(page, env.now, REQUEST_PAGERATELIMIT_MS) {
            return;
        }
        view.loading(true);
        if list.list_type == LOG_LIST_TYPE_CHEST {
            env.send("WiredTransactionGetChestLogs", |w| {
                w.int(list.list_id as i32).int(PAGE_SIZE).int(page);
            });
        } else {
            env.send("WiredTransactionGetRoomLogs", |w| {
                w.int(PAGE_SIZE).int(page);
            });
        }
    }

    pub fn press(&mut self, path: &[String]) {
        if let Some(view) = self.view.as_mut() {
            view.table.press_or_away(path);
        }
    }

    pub fn click(&mut self, env: &mut Env, path: &[String]) -> Option<TransactionAction> {
        let link = {
            let view = self.view.as_mut()?;
            match view.table.click(path) {
                Some(TableEvent::Link(row, column)) => {
                    let info = view.table.rows().get(row)?;
                    Some((column, info.info.user_id, info.info.transaction_id))
                }
                _ => None,
            }
        };
        if let Some((column, user, transaction)) = link {
            match column {
                2 => env.send("GetExtendedProfile", |w| {
                    w.int(user).bool(true);
                }),
                6 => env.send("WiredTransactionGetLogDetails", |w| {
                    w.long(transaction);
                }),
                _ => {}
            }
            return None;
        }
        let name = path.last()?.as_str();
        let disabled = self.view.as_ref()?.window.root.find(name).is_some_and(|n| n.state == SkinState::Disabled);
        if disabled {
            return None;
        }
        let nav = Nav::of(name)?;
        if nav == Nav::PageInput {
            let current = self.list.as_ref().map(|l| l.current_page.to_string()).unwrap_or_default();
            return Some(TransactionAction::FocusPage(current));
        }
        self.navigate(env, nav, None);
        None
    }

    pub fn hide(&mut self) {
        if let Some(view) = self.view.as_mut() {
            view.hide();
        }
    }
}

