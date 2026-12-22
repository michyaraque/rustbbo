mod rows;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{AppealCfh, CfhReport, GetCfhMyReportStatus, parse_cfh_reports};
use proto::wire::Reader;
use ui::window::Window;

use self::rows::{Details, Row};
use super::panel::{Layer, Panel, has, is_close};
use crate::content::localization::fill;
use crate::engine::browser;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::session::notification::HelpRequest;
use crate::windows::table::{Align, Column, Table, TableEvent};
use crate::windows::text_width;

const VIEW: &str = "my_reports";
const TABLE: &str = "reports_table_cont";
const PREFIX: &str = "own_report_";
const BUBBLE: &str = "status_info_bubble";
const APPEAL: &str = "appeal_button";
const SANCTION_HELP: &str = "sanction_info_txt";
const HELP_URL: &str = "zendesk.url";
const COLUMNS: [(&str, f32); 4] = [
    ("report.status.col.report_date", 0.26),
    ("report.status.col.reported_account", 0.18),
    ("report.status.col.reason", 0.38),
    ("report.status.col.appeal_status", 0.18),
];
const BUBBLE_OVERLAP: i32 = 2;

struct Open {
    panel: Panel,
    table: Table<Row>,
    bubble: Panel,
    pinned: bool,
    shown: Option<usize>,
    aimed: bool,
}

impl Open {
    fn focus(&mut self, state: &mut State, row: Option<usize>) {
        if row == self.shown {
            return;
        }
        self.shown = row;
        let Some(report) = row.and_then(|index| self.table.rows().get(index)).map(|row| row.report.clone()) else { return };
        self.describe(state, &report);
        self.aimed = false;
    }

    fn describe(&mut self, state: &mut State, report: &CfhReport) {
        let Some(boot) = state.boot.clone() else { return };
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_else(|| key.to_owned());
        let details = Details::of(report);
        let bubble = &mut self.bubble;
        bubble.caption("created_key_txt", text(details.created_key));
        bubble.caption("reported_date_txt", details.created);
        bubble.caption("decision_date_txt", details.decided);
        bubble.caption("action_txt", text(details.action_key));
        bubble.caption("action_desc_txt", details.explanation_key.map(text).unwrap_or_default());
        bubble.window.enable(APPEAL, details.may_appeal);
        let help = if report.sanctioned {
            let url = boot.gamedata.variables.get(HELP_URL).unwrap_or_default();
            fill(&text("report.status.info.sanction_help"), "url", &url)
        } else {
            String::new()
        };
        bubble.html(state, SANCTION_HELP, &help);
    }

    fn aim(&mut self, state: &mut State) {
        let Some(row) = self.shown.filter(|_| !self.aimed) else { return };
        self.bubble.settle(state);
        let Some(area) = self.panel.window.rect_of(&format!("{PREFIX}r{row}_0")) else { return };
        self.aimed = true;
        let height = self.bubble.window.root.rect.h;
        self.bubble.window.root.rect.x = 0;
        self.bubble.window.root.rect.y = 0;
        self.bubble.window.origin = (area.x + area.w - BUBBLE_OVERLAP, area.y + area.h / 2 - height / 2);
        state.ui.activate(self.bubble.window.id());
    }

    fn hovered(&self, state: &State, event: &Event) -> Option<usize> {
        let &Event::Hover { x, y } = event else { return None };
        let (x, y) = (x as i32, y as i32);
        let window: &Window = &self.panel.window;
        window.accepts(&state.ui, x, y).then(|| window.hit(x, y)).flatten().and_then(|path| self.table.row_at(&path))
    }
}

#[derive(Default)]
pub struct ReportStatus {
    open: Option<Open>,
}

impl ModuleDef<Client> for ReportStatus {
    const MANIFEST: Manifest = Manifest::new("game_help_report_status")
        .views(views::VIEWS)
        .describe("State of the own reports and their appeals")
        .deps(&["game_help"])
        .autoload(40)
        .packets(&["MyCfhReportStatus"])
        .layer(97);
}

impl ReportStatus {
    fn show(&mut self, ctx: &mut Ctx, mut reports: Vec<CfhReport>) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(mut panel) = Panel::open(ctx, VIEW, Layer::Window).map(Panel::centred) else { return };
        let Some(bubble) = panel.window.root.take(BUBBLE).map(|root| Panel::of(ctx, Window::new(root))) else { return };
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_else(|| key.to_owned());
        let columns = COLUMNS.map(|(key, width)| Column::new(text(key), width, Align::None)).into();
        let mut table = Table::new(&boot.content.ui.table.root, PREFIX, columns, true, false);
        reports.sort_by_key(|report| std::cmp::Reverse(report.created_ms));
        table.set_rows(reports.into_iter().map(|report| Row::new(|key| boot.gamedata.texts.get(key), report)).collect(), ctx.time());
        self.open = Some(Open { panel, table, bubble, pinned: false, shown: None, aimed: false });
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some(open) = self.open.as_mut() else { return };
        if is_close(path) {
            self.open = None;
        } else if let Some(TableEvent::Button(row)) = open.table.click(path) {
            open.pinned = !open.pinned;
            let row = open.pinned.then_some(row);
            open.focus(ctx.state, row);
        }
    }

    fn click_bubble(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some(open) = self.open.as_mut() else { return };
        let Some(row) = open.shown.and_then(|index| open.table.rows().get(index)) else { return };
        if has(path, APPEAL) {
            ctx.post(&AppealCfh { report_id: row.report.id });
            open.bubble.window.enable(APPEAL, false);
        }
    }
}

impl Module<Client> for ReportStatus {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        if let Ok(reports) = parse_cfh_reports(r) {
            self.show(ctx, reports);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if matches!(event, Event::Help(HelpRequest::ReportStatus)) {
            ctx.post(&GetCfhMyReportStatus);
            return;
        }
        let Some(open) = self.open.as_mut() else { return };
        if open.shown.is_some() {
            if let &Event::Click { x, y } = event
                && open.bubble.window.accepts(&ctx.state.ui, x as i32, y as i32)
                && let Some(link) = open.bubble.labels.link_at(&open.bubble.window, x as i32, y as i32)
            {
                return browser::open(&link);
            }
            if let Some(path) = open.bubble.clicked(&ctx.state.ui, event) {
                return self.click_bubble(ctx, &path);
            }
        }
        if open.pinned
            && let Some(row) = open.hovered(ctx.state, event)
        {
            open.focus(ctx.state, Some(row));
        }
        if let Some(path) = open.panel.clicked(&ctx.state.ui, event) {
            self.click(ctx, &path);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time();
        let Some(open) = self.open.as_mut() else { return };
        open.panel.settle(ctx.state);
        if let Some(container) = open.panel.window.root.find(TABLE) {
            open.table.sync_scroll(container);
        }
        if open.table.is_dirty()
            && let Some(boot) = ctx.state.boot.clone()
        {
            let (ui, text) = (&boot.content.ui, &mut ctx.state.text);
            if let Some(container) = open.panel.window.node_mut(TABLE) {
                open.table.render(container, now, |node| text_width(ui, text, node));
            }
            open.panel.window.arrange();
        }
        open.panel.draw(ctx, frame, &[]);
        if open.shown.is_some() {
            open.aim(ctx.state);
            open.bubble.draw(ctx, frame, &[]);
        }
    }
}
