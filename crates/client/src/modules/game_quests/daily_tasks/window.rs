use assets::gamedata::Gamedata;
use render::Quad;
use ui::layout::Node;
use ui::window::Window;

use super::super::locale::Locale;
use super::super::nodes;
use super::row::{Row, Templates, Transition};
use super::tasks::{Task, Tasks};
use crate::content::UiContent;
use crate::host::{Frame, State};
use crate::imaging::product_icon::{Catalogue, ProductIcons};
use crate::windows::{self, WindowPainter, lists};

const LIST: &str = "tasks_list";
const MAIN: &str = "main_cont";
const EXTRA: &str = "extra_cont";
const CLUB: &str = "hc_info_cont";
const TITLE: &str = "dailytasks.title";
const TITLE_INTERVAL: f64 = 0.5;
const FRAME_TOP: i32 = 33;
const VISIBLE_ROWS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Membership {
    Club,
    None,
}

struct Panel {
    window: Window,
    rows: Vec<Row>,
}

impl Panel {
    fn new(root: Node) -> Self {
        let mut window = Window::new(root);
        window.visible = false;
        window.arrange();
        Self { window, rows: Vec::new() }
    }

    fn clear(&mut self) {
        self.rows.clear();
        if let Some(items) = lists::items_mut(&mut self.window.root, LIST) {
            items.children.clear();
            items.scroll = 0;
        }
    }

    fn push(&mut self, (row, node): (Row, Node)) {
        if let Some(items) = lists::items_mut(&mut self.window.root, LIST) {
            items.children.push(node);
            self.rows.push(row);
        }
    }

    fn update(&mut self, task: &Task, locale: &Locale) -> bool {
        let Some(row) = self.rows.iter_mut().find(|row| row.id == task.data.id) else { return false };
        if let Some(node) = row.node(&mut self.window.root) {
            row.refresh(node, &task.data, locale, Transition::Animated);
        }
        true
    }

    fn claim(&mut self, id: i64) {
        if let Some(row) = self.rows.iter().find(|row| row.id == id)
            && let Some(node) = row.node(&mut self.window.root)
        {
            Row::claim(node);
        }
    }

    fn advance(&mut self, tasks: &Tasks, locale: &Locale, elapsed_ms: f64) -> bool {
        let mut moved = false;
        for row in self.rows.iter_mut().filter(|row| row.is_animating()) {
            if let (Some(task), Some(node)) = (tasks.find(row.id), row.node(&mut self.window.root)) {
                row.advance(node, &task.data, locale, elapsed_ms);
                moved = true;
            }
        }
        moved
    }

    fn measure(&mut self, ui: &UiContent, state: &mut State) {
        windows::autosize(&mut self.window, ui, &mut state.text);
        for row in &self.rows {
            if let Some(node) = row.node(&mut self.window.root) {
                row.place_progress(node);
            }
        }
    }
}

pub struct TasksWindow {
    main: Panel,
    unclaimed: Panel,
    templates: Templates,
    icons: ProductIcons,
    title_shown: Option<f64>,
    dirty: bool,
    activate_unclaimed: bool,
    placed: bool,
}

impl TasksWindow {
    pub fn new(ui: &UiContent) -> Option<Self> {
        let mut root = ui.daily_tasks.window.root.clone();
        let items = lists::items_mut(&mut root, LIST)?;
        let template = (!items.children.is_empty()).then(|| items.children.remove(0))?;
        let mut unclaimed = ui.daily_tasks.unclaimed.root.clone();
        lists::keep_scroll_bar(&mut unclaimed, LIST);
        Some(Self {
            main: Panel::new(root),
            unclaimed: Panel::new(unclaimed),
            templates: Templates::new(template, ui.quests.progress_bar.root.clone())?,
            icons: ProductIcons::default(),
            title_shown: None,
            dirty: true,
            activate_unclaimed: false,
            placed: false,
        })
    }

    pub fn show(&mut self, screen: (i32, i32)) {
        if !std::mem::replace(&mut self.placed, true) {
            self.main.window.center(screen);
        }
        self.main.window.visible = true;
    }

    pub fn show_unclaimed(&mut self) {
        self.unclaimed.window.visible = true;
        self.activate_unclaimed = true;
    }

    pub fn windows(&self) -> [&Window; 2] {
        [&self.unclaimed.window, &self.main.window]
    }

    pub fn windows_mut(&mut self) -> [&mut Window; 2] {
        [&mut self.unclaimed.window, &mut self.main.window]
    }

    pub fn clear(&mut self) {
        self.icons.clear();
        self.main.clear();
        self.unclaimed.clear();
        self.dirty = true;
    }

    pub fn add(&mut self, task: &Task, catalogue: &Catalogue) {
        let row = Row::build(&task.data, &self.templates, &mut self.icons, catalogue);
        let panel = if task.is_expired() { &mut self.unclaimed } else { &mut self.main };
        panel.push(row);
        self.dirty = true;
    }

    pub fn update(&mut self, task: &Task, gamedata: &Gamedata) {
        let locale = Locale::new(gamedata);
        if !self.main.update(task, &locale) {
            self.unclaimed.update(task, &locale);
        }
        self.dirty = true;
    }

    pub fn claim(&mut self, id: i64) {
        self.main.claim(id);
        self.unclaimed.claim(id);
    }

    pub fn fit(&mut self, gamedata: &Gamedata, membership: Membership) {
        let unclaimed = !self.unclaimed.rows.is_empty();
        let window = &mut self.main.window;
        window.show(EXTRA, unclaimed);
        let number = |name: &str| window.root.find(name).and_then(|n| n.var("spacing")).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let (gap, spacing) = (number(MAIN), number(LIST));
        let height = |name: &str| window.root.find(name).map_or(0, |n| n.rect.h);
        let above = if unclaimed { height(EXTRA) + gap } else { 0 };
        let shown = self.main.rows.len().clamp(1, VISIBLE_ROWS) as i32;
        let list_height = shown * (self.templates.height() + spacing) - spacing;
        let total = FRAME_TOP + above + list_height + gap + height(CLUB) + gap;
        nodes::with(&mut window.root, LIST, |list| list.resize(list.rect.w, list_height));
        window.arrange();
        let (narrow, wide) = window.root.width_limits;
        let width = if self.main.rows.len() > VISIBLE_ROWS { wide } else { narrow };
        window.root.resize(width, total);
        for bar in [EXTRA, CLUB] {
            nodes::with(&mut window.root, bar, |node| node.resize(width, node.rect.h));
        }
        let club = membership == Membership::Club;
        let (key, default) = if club {
            ("hc.has.double_duckets.info", "You get double duckets as you are an HC member!")
        } else {
            ("hc.get.double_duckets.info", "Get HC membership to gain double duckets!")
        };
        window.caption("hc_info_text", Locale::new(gamedata).get(key, default));
        window.show("get_hc_btn", !club);
        self.dirty = true;
    }

    pub fn advance(&mut self, tasks: &Tasks, gamedata: &Gamedata, now: f64, elapsed_ms: f64) {
        let locale = Locale::new(gamedata);
        self.dirty |= self.main.advance(tasks, &locale, elapsed_ms);
        self.dirty |= self.unclaimed.advance(tasks, &locale, elapsed_ms);
        if self.main.window.visible && self.title_shown.is_none_or(|at| now > at + TITLE_INTERVAL) {
            self.title_shown = Some(now);
            let title = title(&locale, tasks.longest_wait(now));
            if self.main.window.root.caption != title {
                self.main.window.root.set_caption(&title);
                self.dirty = true;
            }
        }
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame) {
        if !self.windows().iter().any(|window| window.visible) {
            return;
        }
        if std::mem::take(&mut self.dirty) {
            self.main.measure(ui, state);
            self.unclaimed.measure(ui, state);
        }
        self.icons.draw(state);
        let bitmaps: Vec<(&str, &[Quad])> = self.icons.bitmaps().collect();
        let mut painter = WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).with_bitmaps(&bitmaps);
        painter.window(&mut self.main.window, &mut state.ui);
        painter.window(&mut self.unclaimed.window, &mut state.ui);
        if std::mem::take(&mut self.activate_unclaimed) {
            state.ui.activate(self.unclaimed.window.id());
        }
    }
}

fn title(locale: &Locale, seconds: i64) -> String {
    let title = locale.key(TITLE);
    if seconds <= 0 {
        return title;
    }
    let time = locale.friendly_time(seconds, "");
    format!("{title} - {}", locale.with("dailytasks.refreshes", "Refresh in %time", &[("time", &time)]))
}
