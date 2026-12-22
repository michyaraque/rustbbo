use proto::messages::{WiredErrorData, WiredRoomStats};
use ui::layout::Node;

use crate::windows::table::{Align, Cell, Column, Table, TableEvent, TableRow};
use super::{Env, set_caption, set_visible};

const POLL_MONITOR_MS: f64 = 500.0;
const CLEAR_LOGS_TIMEOUT_MS: f64 = 4000.0;
const COLOR_RED: &str = "ff5733";
const COLOR_ORANGE: &str = "BD7800";
const COLOR_GREEN: &str = "008000";
const THRESHOLD_USAGE: (f64, f64) = (0.3, 0.7);
const THRESHOLD_FURNI: (f64, f64) = (0.6, 0.85);
const THRESHOLD_VARS: (f64, f64) = (0.5, 0.8);
const MONITOR_HIT: (i32, i32, i32, i32) = (14, 61, 45, 107);
const TREASURE_HUNT: &str = "wf15";

pub fn colorize(value: f64, min: f64, max: f64, (low, high): (f64, f64)) -> &'static str {
    let share = (value - min) / (max - min);
    if share < low {
        COLOR_GREEN
    } else if share < high {
        COLOR_ORANGE
    } else {
        COLOR_RED
    }
}

pub fn timestamp(ms: i64, zone: &jiff::tz::TimeZone) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map_or_else(|_| String::new(), |t| t.to_zoned_datetime(zone.clone()).strftime("%Y-%m-%d %H:%M:%S").to_string())
}

pub struct ErrorRow {
    pub data: WiredErrorData,
    latest: String,
    tooltip: String,
}

impl TableRow for ErrorRow {
    fn id(&self) -> String {
        self.data.error_id.to_string()
    }

    fn cell(&self, column: usize) -> Cell {
        match column {
            0 => Cell::link(self.data.error_name.clone()),
            1 => Cell::text(self.data.category.clone()),
            2 => Cell::text(self.data.throw_count.to_string()),
            3 if self.data.ms_since_last_occurrence < 0 => Cell::text("/"),
            3 => Cell::text(self.latest.clone()).tooltip(self.tooltip.clone(), 0),
            _ => Cell::text(""),
        }
    }

    fn updated(&self, column: usize, old: &Self) -> bool {
        match column {
            2 => self.data.throw_count != old.data.throw_count,
            3 => self.data.ms_since_last_occurrence != old.data.ms_since_last_occurrence,
            _ => false,
        }
    }
}

pub enum MonitorAction {
    ShowError(WiredErrorData),
    RoomLogs,
}

pub struct MonitorTab {
    pub table: Table<ErrorRow>,
    errors: Option<Vec<WiredErrorData>>,
    stats: Option<WiredRoomStats>,
    last_request: f64,
    last_clear: Option<f64>,
}

impl MonitorTab {
    pub fn new(table_template: &Node, env: &Env) -> Self {
        let columns = vec![
            Column::new(env.loc("wiredmenu.monitor.column.type"), 0.33, Align::Center),
            Column::new(env.loc("wiredmenu.monitor.column.category"), 0.22, Align::Center),
            Column::new(env.loc("wiredmenu.monitor.column.occurrences"), 0.15, Align::Center),
            Column::new(env.loc("wiredmenu.monitor.column.latest"), 0.3, Align::Center),
        ];
        Self {
            table: Table::new(table_template, "mon_", columns, true, true),
            errors: None,
            stats: None,
            last_request: f64::NEG_INFINITY,
            last_clear: None,
        }
    }

    pub fn ready(&self) -> bool {
        self.errors.is_some() && self.stats.is_some()
    }

    pub fn start_viewing(&mut self, env: &mut Env) {
        self.errors = None;
        self.stats = None;
        self.request(env);
    }

    fn request(&mut self, env: &mut Env) {
        self.last_request = env.now;
        env.send("WiredGetRoomStats", |_| {});
        env.send("WiredGetErrorLogs", |_| {});
    }

    pub fn update(&mut self, env: &mut Env, node: &mut Node) {
        if self.last_request < env.now - POLL_MONITOR_MS {
            self.request(env);
        }
        if self.last_clear.is_some_and(|t| env.now >= t + CLEAR_LOGS_TIMEOUT_MS + 500.0) {
            self.last_clear = None;
            self.update_buttons(env, node);
        }
    }

    pub fn initialize(&mut self, env: &Env, node: &mut Node) {
        self.update_stats(env, node);
        self.update_errors(env);
        self.update_buttons(env, node);
        self.update_image(node);
    }

    pub fn on_stats(&mut self, stats: WiredRoomStats, loading: bool, env: &Env, node: &mut Node) {
        self.stats = Some(stats);
        if !loading {
            self.update_stats(env, node);
            self.update_image(node);
        }
    }

    pub fn on_errors(&mut self, errors: Vec<WiredErrorData>, loading: bool, env: &Env, node: &mut Node) {
        self.errors = Some(errors);
        if !loading {
            self.update_errors(env);
            self.update_buttons(env, node);
            self.update_image(node);
        }
    }

    pub fn permissions_updated(&self, env: &Env, node: &mut Node) {
        self.update_buttons(env, node);
    }

    fn update_stats(&self, env: &Env, node: &mut Node) {
        let Some(s) = self.stats.as_ref() else { return };
        let ratio = |key: &str, color: &str, amount: String, limit: String| {
            env.loc_with(key, &[("color", color), ("amount", &amount), ("limit", &limit)])
        };
        let usage = colorize(s.execution_cost, 0.0, s.execution_cost_cap, THRESHOLD_USAGE);
        set_caption(
            node,
            "statistics_usage_html",
            ratio("wiredmenu.monitor.statistics.usage", usage, js_fixed0(s.execution_cost), js_fixed0(s.execution_cost_cap)),
        );
        let (heavy_color, heavy) = match s.is_heavy {
            true => (COLOR_ORANGE, env.loc("wiredmenu.bool.yes")),
            false => (COLOR_GREEN, env.loc("wiredmenu.bool.no")),
        };
        set_caption(
            node,
            "statistics_heavy_html",
            env.loc_with("wiredmenu.monitor.statistics.is_heavy", &[("color", heavy_color), ("bool", &heavy)]),
        );
        let furni = |count: i32, cap: i32| colorize(count as f64, 0.0, cap as f64, THRESHOLD_FURNI);
        let vars = |count: i32, cap: i32| colorize(count as f64, 0.0, cap as f64, THRESHOLD_VARS);
        let rows = [
            (
                "statistics_floorfurni_html",
                "wiredmenu.monitor.statistics.floorfurni",
                furni(s.floor_item_count, s.floor_item_cap),
                s.floor_item_count,
                s.floor_item_cap,
            ),
            (
                "statistics_wallfurni_html",
                "wiredmenu.monitor.statistics.wallfurni",
                furni(s.wall_item_count, s.wall_item_cap),
                s.wall_item_count,
                s.wall_item_cap,
            ),
            (
                "statistics_perm_vars_furni_html",
                "wiredmenu.monitor.statistics.perm_furni_vars",
                vars(s.permanent_furni_variables, s.max_permanent_furni_variables),
                s.permanent_furni_variables,
                s.max_permanent_furni_variables,
            ),
            (
                "statistics_perm_vars_user_html",
                "wiredmenu.monitor.statistics.perm_user_vars",
                vars(s.permanent_user_variables, s.max_permanent_user_variables),
                s.permanent_user_variables,
                s.max_permanent_user_variables,
            ),
            (
                "statistics_perm_vars_global_html",
                "wiredmenu.monitor.statistics.perm_global_vars",
                vars(s.permanent_global_variables, s.max_permanent_global_variables),
                s.permanent_global_variables,
                s.max_permanent_global_variables,
            ),
        ];
        for (name, key, color, amount, limit) in rows {
            set_caption(node, name, ratio(key, color, amount.to_string(), limit.to_string()));
        }
    }

    fn update_errors(&mut self, env: &Env) {
        let rows = self
            .errors
            .iter()
            .flatten()
            .map(|e| {
                let seconds = e.ms_since_last_occurrence as f64 / 1000.0;
                let (key, amount) = crate::modules::game_messenger::time::friendly_key(seconds, ".ago", 3.0);
                let latest = env.loc_with_default(&key, &key, &[("amount", &amount.to_string())]);
                let mut at = env.epoch_ms - e.ms_since_last_occurrence;
                at -= at % 1000;
                ErrorRow { data: e.clone(), latest, tooltip: timestamp(at, &env.zone) }
            })
            .collect();
        self.table.set_rows(rows, env.now);
    }

    fn panicking(&self) -> bool {
        let Some(s) = self.stats.as_ref() else { return false };
        let green = |c: &str| c == COLOR_GREEN;
        if s.is_heavy
            || !green(colorize(s.execution_cost, 0.0, s.execution_cost_cap, THRESHOLD_USAGE))
            || !green(colorize(s.floor_item_count as f64, 0.0, s.floor_item_cap as f64, THRESHOLD_FURNI))
            || !green(colorize(s.wall_item_count as f64, 0.0, s.wall_item_cap as f64, THRESHOLD_FURNI))
        {
            return true;
        }
        self.errors.iter().flatten().any(|e| e.throw_count > 0)
    }

    fn update_image(&self, node: &mut Node) {
        let panic = self.panicking();
        set_visible(node, "monitor_image_1", !panic);
        set_visible(node, "monitor_image_2", panic);
    }

    fn update_buttons(&self, env: &Env, node: &mut Node) {
        if let Some(b) = node.find_mut("log_overview_btn") {
            crate::windows::disable_section(b, !env.read);
        }
        let cooling = self.last_clear.is_some_and(|t| env.now < t + CLEAR_LOGS_TIMEOUT_MS);
        if let Some(b) = node.find_mut("clear_log_btn") {
            crate::windows::disable_section(b, !env.write || cooling);
        }
    }

    pub fn click(&mut self, env: &mut Env, node: &mut Node, path: &[String], local: Option<(i32, i32)>) -> Option<MonitorAction> {
        if let Some(TableEvent::Link(row, _)) = self.table.click(path) {
            return self.table.rows().get(row).map(|r| MonitorAction::ShowError(r.data.clone()));
        }
        let name = path.last()?.as_str();
        match name {
            "clear_log_btn" if env.write && self.last_clear.is_none_or(|t| env.now >= t + CLEAR_LOGS_TIMEOUT_MS) => {
                if let Some(b) = node.find_mut("clear_log_btn") {
                    crate::windows::disable_section(b, true);
                }
                env.send("WiredClearErrorLogs", |_| {});
                self.last_clear = Some(env.now);
                None
            }
            "log_overview_btn" if env.read => Some(MonitorAction::RoomLogs),
            "monitor_image_2" => {
                let (x, y) = local?;
                let (x0, x1, y0, y1) = MONITOR_HIT;
                if x >= x0 && x <= x1 && y >= y0 && y <= y1 {
                    let uri = node.find("monitor_image_2").and_then(|n| n.var("asset_uri")).unwrap_or_default().to_string();
                    env.send("ProgressTreasureHunt", |w| {
                        w.str(TREASURE_HUNT).str(&uri);
                    });
                }
                None
            }
            _ => None,
        }
    }
}

fn js_fixed0(v: f64) -> String {
    format!("{:.0}", v.round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_turn_orange_then_red_past_their_thresholds() {
        assert_eq!(colorize(29.0, 0.0, 100.0, THRESHOLD_USAGE), COLOR_GREEN);
        assert_eq!(colorize(30.0, 0.0, 100.0, THRESHOLD_USAGE), COLOR_ORANGE);
        assert_eq!(colorize(70.0, 0.0, 100.0, THRESHOLD_USAGE), COLOR_RED);
        assert_eq!(colorize(85.0, 0.0, 100.0, THRESHOLD_FURNI), COLOR_RED);
    }

    #[test]
    fn timestamps_print_as_date_and_time() {
        let utc = jiff::tz::TimeZone::UTC;
        assert_eq!(timestamp(0, &utc), "1970-01-01 00:00:00");
        assert_eq!(timestamp(951_827_696_000, &utc), "2000-02-29 12:34:56");
    }

    #[test]
    fn usage_rounds_like_to_fixed() {
        assert_eq!(js_fixed0(12.5), "13");
        assert_eq!(js_fixed0(12.4), "12");
        assert_eq!(js_fixed0(100.0), "100");
    }
}
