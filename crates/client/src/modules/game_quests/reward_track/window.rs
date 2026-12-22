use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use proto::messages::{RewardTrack, RewardTrackTask};
use render::Quad;
use ui::layout::Node;
use ui::window::Window;

use super::super::locale::Locale;
use super::super::nodes::{caption, show};
use super::bar::Motion;
use super::details::Details;
use super::prizes::{NEXT, PREVIOUS, PrizeTrack, Turn, prize_of};
use super::tasks::{Filter, Target, TaskList, target};
use super::theme::Theme;
use crate::content::UiContent;
use crate::host::{Frame, State};
use crate::imaging::portrait::Faces;
use crate::imaging::product_icon::Catalogue;
use crate::windows::panel;
use crate::windows::{WindowPainter, autosize};

const AVATAR: &str = "own_avatar";
const SOUTH_EAST: u8 = 2;
const PORTRAIT: Portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: false };
const TITLE_REGION: &str = "track_title_region";
const TASK_REGION: &str = "task_info_name_region";
const CURSOR_DISABLED: &str = "interactive_cursor_disabled";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    TrackName,
    TaskName,
    Turn(Turn),
    Prize(usize),
    Filter(Filter),
    Task(usize),
    Premium,
    Hint,
}

pub fn classify(path: &[String]) -> Option<Click> {
    if panel::is_close(path) {
        return Some(Click::Close);
    }
    match target(path) {
        Some(Target::Tab(filter)) => return Some(Click::Filter(filter)),
        Some(Target::Row(index)) => return Some(Click::Task(index)),
        None => {}
    }
    path.iter().rev().find_map(|name| {
        Some(match name.as_str() {
            TITLE_REGION => Click::TrackName,
            TASK_REGION => Click::TaskName,
            PREVIOUS => Click::Turn(Turn::Previous),
            NEXT => Click::Turn(Turn::Next),
            "get_premium_btn" => Click::Premium,
            "hint_redirect_btn" => Click::Hint,
            other => Click::Prize(prize_of(other)?),
        })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    Staff,
    Player,
}

pub struct Context<'a> {
    pub catalogue: Catalogue<'a>,
    pub task_icon: &'a dyn Fn(&RewardTrackTask) -> String,
    pub now: f64,
}

impl Context<'_> {
    fn locale(&self) -> Locale<'_> {
        Locale::new(self.catalogue.gamedata)
    }
}

pub struct TrackWindow {
    pub track: String,
    pub window: Window,
    prizes: PrizeTrack,
    tasks: TaskList,
    details: Details,
    avatar: Vec<Quad>,
    composer: Composer,
    dirty: bool,
    placed: bool,
}

fn show_rewards(root: &mut Node, track: &RewardTrack, locale: &Locale) {
    let (claimed, total) = (track.claimed_prizes().to_string(), track.prizes.len().to_string());
    let text = locale.with("reward_track.profile.rewards_collected", "", &[("progress", &claimed), ("total", &total)]);
    caption(root, "rewards_collected_txt", &text);
}

fn show_points(root: &mut Node, track: &RewardTrack) {
    caption(root, "points_total_collected_txt", &track.points.to_string());
}

impl TrackWindow {
    pub fn new(track: &RewardTrack, viewer: Viewer, context: &Context) -> Option<Self> {
        let locale = context.locale();
        let theme = Theme::named(&track.theme);
        let mut root = context.catalogue.ui.reward_track.window.root.clone();
        theme.apply(&mut root);
        show(&mut root, "premium_tier_cont", track.premium_offer.is_some());
        for (node, part) in [("track_title_txt", "name"), ("track_desc_txt", "desc"), ("track_instructions_txt", "info")] {
            caption(&mut root, node, &locale.key(&format!("reward_track.{}.{part}", track.id)));
        }
        for region in [TITLE_REGION, TASK_REGION] {
            if let Some(region) = root.find_mut(region) {
                region.vars.insert(CURSOR_DISABLED.into(), if viewer == Viewer::Staff { "false" } else { "true" }.into());
            }
        }
        if let Some(widget) = root.find_mut(AVATAR) {
            widget.kind = "bitmap".into();
        }
        show_points(&mut root, track);
        show_rewards(&mut root, track, &locale);
        let details = Details::new(&mut root, theme)?;
        let tasks = TaskList::new(&mut root, track, theme, &locale, context.task_icon, context.now)?;
        let mut prizes = PrizeTrack::new(&mut root, track)?;
        prizes.show_page(&mut root, track, &context.catalogue, context.now);
        let mut view = Self {
            track: track.id.clone(),
            window: Window::new(root),
            prizes,
            tasks,
            details,
            avatar: Vec::new(),
            composer: Composer::default(),
            dirty: true,
            placed: false,
        };
        view.show_selected(track, context);
        Some(view)
    }

    fn show_selected(&mut self, track: &RewardTrack, context: &Context) {
        let root = &mut self.window.root;
        match self.tasks.selected().and_then(|index| track.tasks.get(index)) {
            Some(task) => self.details.select(root, track, task, &(context.task_icon)(task), &context.locale(), context.now),
            None => self.details.clear(root),
        }
        self.dirty = true;
    }

    fn motion(&self) -> Motion {
        if self.window.visible { Motion::Animated } else { Motion::Snapped }
    }

    pub fn place(&mut self, at: Option<(i32, i32)>, screen: (i32, i32)) {
        if let Some((x, y)) = at {
            let rect = self.window.root.rect;
            self.window.origin = (x - rect.x, y - rect.y);
            self.placed = true;
        } else if !self.placed {
            self.window.center(screen);
            self.placed = true;
        }
    }

    pub fn select_task(&mut self, track: &RewardTrack, index: usize, context: &Context) {
        self.tasks.select(&mut self.window.root, Some(index));
        self.show_selected(track, context);
    }

    pub fn set_filter(&mut self, track: &RewardTrack, filter: Filter, context: &Context) {
        let before = self.tasks.selected();
        self.tasks.set_filter(&mut self.window.root, track, filter);
        if self.tasks.selected() != before {
            self.show_selected(track, context);
        }
        self.dirty = true;
    }

    pub fn turn(&mut self, track: &RewardTrack, turn: Turn, context: &Context) {
        if self.prizes.turn(turn) {
            self.prizes.show_page(&mut self.window.root, track, &context.catalogue, context.now);
            self.dirty = true;
        }
    }

    pub fn progressed(&mut self, track: &RewardTrack, task: usize, context: &Context) {
        let (motion, locale, before) = (self.motion(), context.locale(), self.tasks.selected());
        let root = &mut self.window.root;
        show_points(root, track);
        self.prizes.refresh(root, track, &locale, motion, context.now);
        self.tasks.progressed(root, track, task, &locale, motion, context.now);
        if self.tasks.selected() != before {
            self.show_selected(track, context);
        } else if let Some(data) = track.tasks.get(task).filter(|_| before == Some(task)) {
            self.details.refresh(root, data, motion, context.now);
        }
        self.dirty = true;
    }

    pub fn points_changed(&mut self, track: &RewardTrack, context: &Context) {
        let (motion, locale) = (self.motion(), context.locale());
        let root = &mut self.window.root;
        show_points(root, track);
        show_rewards(root, track, &locale);
        self.tasks.show_premium(root, track);
        self.prizes.refresh(root, track, &locale, motion, context.now);
        self.dirty = true;
    }

    pub fn hint(&self) -> Option<&str> {
        self.details.hint()
    }

    pub fn selected_task<'t>(&self, track: &'t RewardTrack) -> Option<&'t RewardTrackTask> {
        track.tasks.get(self.tasks.selected()?)
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let target = self.window.hit(x, y).and_then(|path| target(&path));
        self.tasks.hover(&mut self.window.root, target);
    }

    pub fn advance(&mut self, now: f64) {
        let root = &mut self.window.root;
        self.tasks.advance(root, now);
        self.details.advance(root, now);
        self.prizes.advance(root, now);
    }

    fn draw_avatar(&mut self, state: &mut State) {
        self.avatar.clear();
        let (Some(boot), Some(me)) = (state.boot.as_ref(), state.me.as_ref()) else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let figure = parse_figure(&me.figure);
        if let Some(image) = faces.avatar_image(&mut self.composer, &mut state.compositions, &figure, PORTRAIT, false, None) {
            self.avatar.push(Quad::sprite(image, 0.0, 0.0, false));
            if let Some(widget) = self.window.node_mut(AVATAR) {
                (widget.rect.w, widget.rect.h) = (image.w.into(), image.h.into());
            }
        }
    }

    pub fn draw(&mut self, ui: &UiContent, state: &mut State, frame: &mut Frame) {
        if !self.window.visible {
            return;
        }
        if std::mem::take(&mut self.dirty) {
            autosize(&mut self.window, ui, &mut state.text);
            if super::tasks::clear_premium_button(&mut self.window.root) {
                autosize(&mut self.window, ui, &mut state.text);
            }
            if self.details.reveal_active_level(&mut self.window.root) {
                self.window.arrange();
            }
        }
        self.draw_avatar(state);
        self.prizes.draw(state);
        let bitmaps: Vec<(&str, &[Quad])> = self.prizes.bitmaps().chain([(AVATAR, self.avatar.as_slice())]).collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&bitmaps)
            .window(&mut self.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_resolve_to_track_actions() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["prize_content", "prize_3", "click_region"])), Some(Click::Prize(3)));
        assert_eq!(classify(&path(&["rewards", "next_btn"])), Some(Click::Turn(Turn::Next)));
        assert_eq!(classify(&path(&["task_list", "filter_1"])), Some(Click::Filter(Filter::InProgress)));
        assert_eq!(classify(&path(&["tasks", "task_row_0"])), Some(Click::Task(0)));
        assert_eq!(classify(&path(&["frame", "header_button_close"])), Some(Click::Close));
        assert_eq!(classify(&path(&["frame", "body"])), None);
    }
}
