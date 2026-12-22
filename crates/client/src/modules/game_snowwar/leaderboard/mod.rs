mod rows;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::GetGroupDetails;
use proto::messages::games::ScoreWeek;
use ui::layout::Node;

use self::rows::{Rows, Shown};
use super::pictures::{caption, picture, set_picture, show, show_default_pictures, text_color};
use super::{Board, Environment, GameCenter, Sizes, SnowWarEvent};
use crate::content::localization::Params;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::view_panel::{Layer, Panel, has, is_close};

const VIEW: &str = "snowwar_leaderboard";
const ROW_VIEW: &str = "snowwar_leaderboard_entry";
const VIEW_SIZE: &str = "games.highscores.viewSize";
const WINDOW_SIZE: &str = "games.highscores.windowSize";
const SCROLLING: &str = "games.highscores.scrolling.enabled";
const DEFAULT_SIZES: Sizes = Sizes { view: 8, window: 50 };
const LIST: &str = "list";
const LIST_BORDER: &str = "listBorder";
const RESET: &str = "reset_text";
const NEXT_WEEK: &str = "nextWeek";
const PREVIOUS_WEEK: &str = "previousWeek";
const CHOSEN_TEXT: u32 = 0xFFFFFF;
const OTHER_TEXT: u32 = 0;
const SECONDS_IN_MINUTE: f64 = 60.0;
const MINUTES_IN_HOUR: i32 = 60;
const MINUTES_IN_DAY: i32 = 24 * MINUTES_IN_HOUR;

fn sizes(state: &State) -> Sizes {
    let number = |key: &str| state.boot.as_ref()?.gamedata.variables.get(key)?.trim().parse().ok();
    Sizes { view: number(VIEW_SIZE).unwrap_or(DEFAULT_SIZES.view), window: number(WINDOW_SIZE).unwrap_or(DEFAULT_SIZES.window) }
}

pub fn open(ctx: &mut Ctx) {
    let Environment { own_user, center, .. } = Environment::of(ctx.state);
    if center == GameCenter::Disabled {
        let sizes = sizes(ctx.state);
        ctx.state.snow_war.open_scores(own_user, sizes, ctx.bus);
    }
}

fn is_weekly(board: Board) -> bool {
    matches!(board, Board::WeeklyFriends | Board::WeeklyEveryone | Board::WeeklyGroups)
}

fn all_time(board: Board) -> Board {
    match board {
        Board::Friends | Board::WeeklyFriends => Board::Friends,
        Board::Everyone | Board::WeeklyEveryone => Board::Everyone,
        Board::Groups | Board::WeeklyGroups => Board::Groups,
    }
}

fn weekly(board: Board) -> Board {
    match board {
        Board::Friends | Board::WeeklyFriends => Board::WeeklyFriends,
        Board::Everyone | Board::WeeklyEveryone => Board::WeeklyEveryone,
        Board::Groups | Board::WeeklyGroups => Board::WeeklyGroups,
    }
}

fn linked(current: Board, family: Board) -> Board {
    if all_time(current) == family { current } else { weekly(family) }
}

struct Reset {
    week: ScoreWeek,
    since: f64,
    shown: Option<i32>,
}

impl Reset {
    fn minutes_left(&self, now: f64) -> i32 {
        (self.week.minutes_until_reset - ((now - self.since) / SECONDS_IN_MINUTE) as i32).max(0)
    }
}

struct View {
    panel: Panel,
    template: Node,
    rows: Rows,
    reset: Option<Reset>,
}

#[derive(Default)]
pub struct Leaderboard {
    view: Option<View>,
}

impl ModuleDef<Client> for Leaderboard {
    const MANIFEST: Manifest = Manifest::new("game_snowwar_leaderboard")
        .views(views::VIEWS)
        .describe("High scores of the snowball fight game")
        .deps(&["game_snowwar"])
        .autoload(49)
        .layer(113);
}

impl View {
    fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut template = ctx.state.instantiate(ROW_VIEW)?;
        show_default_pictures(&mut template);
        let mut panel = Panel::open(ctx, VIEW, Layer::Window)?.centred();
        show_default_pictures(&mut panel.window.root);
        for (button, normal) in [("scrollUp", "scroll_up_normal"), ("scrollDown", "scroll_down_normal")] {
            if let Some(image) = panel.window.node_mut(button).and_then(|node| node.children.first_mut()) {
                set_picture(image, normal);
            }
        }
        Some(Self { panel, template, rows: Rows::default(), reset: None })
    }

    fn refresh(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        let state = &*ctx.state;
        let (Some(scores), Some(boot)) = (&state.snow_war.scores, state.boot.as_ref()) else { return };
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        let (board, table) = (scores.board, scores.table());
        let title = if all_time(board) == Board::Friends { "snowwar.leaderboard.friends" } else { "snowwar.leaderboard.all" };
        self.panel.title(&text(title));
        let root = &mut self.panel.window.root;
        let week_images = if is_weekly(board) { ["left_black", "right_blue"] } else { ["left_blue", "right_black"] };
        picture(root, "this_week_image", week_images[0]);
        picture(root, "all_time_image", week_images[1]);
        for (name, is_chosen) in [("this_week_text", is_weekly(board)), ("all_time_text", !is_weekly(board))] {
            if let Some(node) = root.find_mut(name) {
                text_color(node, if is_chosen { CHOSEN_TEXT } else { OTHER_TEXT });
            }
        }
        let (has_newer, has_older) = (is_weekly(board) && table.has_newer_week(), is_weekly(board) && table.has_older_week());
        show(root, NEXT_WEEK, has_newer);
        show(root, PREVIOUS_WEEK, has_older);
        let week = table.week.map(|week| format!("{}/{}", week.year, week.week)).filter(|_| has_newer);
        caption(root, "this_week_text", &week.unwrap_or_else(|| text("snowwar.leaderboard.this_week")));
        let shows_reset = is_weekly(board) && !has_newer;
        show(root, RESET, shows_reset);
        self.reset = table.week.filter(|_| shows_reset).map(|week| match self.reset.take() {
            Some(reset) if reset.week == week => Reset { shown: None, ..reset },
            _ => Reset { week, since: now, shown: None },
        });
        if boot.gamedata.variables.boolean(SCROLLING) {
            show(root, "scrollUp", table.can_scroll_up());
            show(root, "scrollDown", table.can_scroll_down());
        }
        let own_user = state.me.as_ref().map_or(-1, |me| me.id);
        let shown = Shown { board, own_user, view_size: sizes(state).view };
        let has_rows = root.find_mut(LIST).is_some_and(|list| self.rows.fill(list, &self.template, table, shown));
        show(root, LIST, has_rows);
        show(root, LIST_BORDER, has_rows);
        self.panel.resettle();
        self.tick(ctx.state, now);
    }

    fn tick(&mut self, state: &State, now: f64) {
        let Some(reset) = self.reset.as_mut() else { return };
        let left = reset.minutes_left(now);
        if reset.shown.replace(left) == Some(left) {
            return;
        }
        let template = state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get("snowwar.leaderboard.weekly_reset"));
        let text = template
            .unwrap_or_default()
            .fill_param("days", &(left / MINUTES_IN_DAY).to_string())
            .fill_param("hours", &(left % MINUTES_IN_DAY / MINUTES_IN_HOUR).to_string())
            .fill_param("minutes", &(left % MINUTES_IN_HOUR).to_string());
        caption(&mut self.panel.window.root, RESET, &text);
        self.panel.resettle();
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
        if is_close(path) {
            self.panel.window.visible = false;
            return;
        }
        if let Some(owner) = self.rows.owner_at(path) {
            if owner.is_group {
                ctx.post(&GetGroupDetails { group_id: owner.id, open: false });
            } else {
                ctx.send("GetExtendedProfile", |w| {
                    w.int(owner.id).bool(true);
                });
            }
            return;
        }
        let Some(scores) = ctx.state.snow_war.scores.as_deref_mut() else { return };
        let board = scores.board;
        let offset = scores.table().week_offset();
        if has(path, "changeView") {
            scores.show(linked(board, Board::Everyone), ctx.bus);
        } else if has(path, "changeGroupView") {
            scores.show(linked(board, Board::Groups), ctx.bus);
        } else if has(path, "changeFriendsView") {
            scores.show(linked(board, Board::Friends), ctx.bus);
        } else if has(path, NEXT_WEEK) {
            scores.show_week(offset - 1, ctx.bus);
        } else if has(path, PREVIOUS_WEEK) {
            scores.show_week(offset + 1, ctx.bus);
        } else if has(path, "scrollUp") {
            scores.scroll_up(ctx.bus);
        } else if has(path, "scrollDown") {
            scores.scroll_down(ctx.bus);
        } else {
            return;
        }
        self.refresh(ctx);
    }

    fn press(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some(scores) = ctx.state.snow_war.scores.as_deref_mut() else { return };
        let board = scores.board;
        if has(path, "all_time_region") && is_weekly(board) {
            scores.show(all_time(board), ctx.bus);
        } else if has(path, "this_week_region") && !is_weekly(board) {
            scores.show(weekly(board), ctx.bus);
        } else {
            return;
        }
        self.refresh(ctx);
    }

    fn animate_arrows(&mut self, path: &[String], state: &str) {
        for (button, direction) in [("scrollUp", "up"), ("scrollDown", "down")] {
            let state = if has(path, button) { state } else { "normal" };
            if let Some(image) = self.panel.window.node_mut(button).and_then(|node| node.children.first_mut()) {
                set_picture(image, &format!("scroll_{direction}_{state}"));
            }
        }
    }
}

impl Module<Client> for Leaderboard {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::SnowWar(SnowWarEvent::ScoresOpened) => {
                if self.view.is_none() {
                    self.view = View::open(ctx);
                }
                let Some(view) = self.view.as_mut() else { return };
                view.panel.window.visible = true;
                ctx.state.ui.activate(view.panel.window.id());
                return view.refresh(ctx);
            }
            Event::SnowWar(SnowWarEvent::ScoresChanged) => {
                return if let Some(view) = self.view.as_mut() {
                    view.refresh(ctx)
                };
            }
            Event::Disconnected { .. } => return self.view = None,
            _ => {}
        }
        let Some(view) = self.view.as_mut().filter(|view| view.panel.window.visible) else { return };
        if let Some(path) = view.panel.clicked(&ctx.state.ui, event) {
            view.click(ctx, &path);
        }
        let pointed = match *event {
            Event::Hover { x, y } => Some((x, y, "hilite")),
            Event::Press { x, y } => Some((x, y, "click")),
            Event::Release { x, y } => Some((x, y, "normal")),
            _ => None,
        };
        let Some((x, y, arrow)) = pointed else { return };
        let accepts = view.panel.window.accepts(&ctx.state.ui, x as i32, y as i32);
        let path = view.panel.window.hit(x as i32, y as i32).filter(|_| accepts).unwrap_or_default();
        view.animate_arrows(&path, arrow);
        if matches!(event, Event::Press { .. }) {
            view.press(ctx, &path);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time();
        let Some(view) = self.view.as_mut().filter(|view| view.panel.window.visible) else { return };
        view.tick(ctx.state, now);
        view.rows.images.update(ctx.state);
        view.rows.update_badges(ctx);
        view.panel.draw(ctx, frame, &view.rows.bitmaps());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_keep_the_open_board_or_start_with_the_week() {
        assert_eq!(linked(Board::Everyone, Board::Everyone), Board::Everyone);
        assert_eq!(linked(Board::WeeklyGroups, Board::Groups), Board::WeeklyGroups);
        assert_eq!(linked(Board::Friends, Board::Everyone), Board::WeeklyEveryone);
        assert_eq!(all_time(weekly(Board::Groups)), Board::Groups);
    }

    #[test]
    fn the_reset_counts_whole_minutes_down_to_zero() {
        let reset = Reset { week: ScoreWeek { minutes_until_reset: 3, ..ScoreWeek::default() }, since: 10.0, shown: None };
        assert_eq!((reset.minutes_left(69.0), reset.minutes_left(70.0), reset.minutes_left(900.0)), (3, 2, 0));
    }
}
