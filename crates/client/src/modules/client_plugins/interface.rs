use std::collections::VecDeque;

use platform::clock::Instant;
use plugins::actions::Argument;
use plugins::events::{Closed, EventKind, Opened, Opening};
use plugins::keys::Shortcut;
use plugins::limits::{MOST_QUESTIONS, REDRAW};
use plugins::ui::{Change, Kind, Touch, Widget};
use plugins::windows::Page;
use ui::skin::Rect;

use super::cover::Cover;
use super::desk::Wish;
use super::pages::{self, Turned};
use super::roster::running_named;
use super::running::{Cause, Clicked, is_about_the_same};
use super::sight::Sight;
use super::window::{Answer, Asker, Embedded, Outcome, PluginWindow, Purpose, Step, Writes, keep_searching};
use super::{NAME, Plugins};
use crate::additions::AdditionUse;
use crate::engine::pick::Target;
use crate::host::{Ctx, Event, Frame, Placement};

const SEATS: [Seat; 2] = [Seat::SettingsTab, Seat::OwnSettings];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seat {
    SettingsTab,
    OwnSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Window(usize),
    Inside(Seat),
}

#[derive(Default)]
pub struct Interface {
    pub windows: Vec<PluginWindow>,
    askers: Vec<Asker>,
    asked: i32,
    closing: VecDeque<Page>,
    pub tab: Option<Embedded>,
    pub own_settings: Option<Embedded>,
    redrawn: f64,
    carried: Option<Placement>,
    selected: Option<Target>,
    sight: Sight,
}

impl Interface {
    fn is_empty(&self) -> bool {
        self.windows.is_empty() && self.askers.is_empty()
    }

    pub fn is_idle(&self) -> bool {
        self.is_empty() && self.closing.is_empty() && SEATS.into_iter().all(|seat| self.embedded(seat).is_none())
    }

    fn drawn_by(&self, view: View) -> Option<(&str, usize, &Argument)> {
        match view {
            View::Window(window) => self.windows.get(window).map(|window| (window.plugin.as_str(), window.action, &window.given)),
            View::Inside(seat) => self.embedded(seat).map(|view| (view.plugin.as_str(), view.action, &view.given)),
        }
    }

    pub fn show(&mut self, ctx: &mut Ctx, view: View, plugin: &Cover, widgets: Vec<Widget>) {
        match view {
            View::Window(window) => self.windows[window].show(ctx, plugin, widgets),
            View::Inside(seat) => {
                if let Some(view) = self.embedded_mut(seat) {
                    view.show(ctx, plugin, widgets);
                }
            }
        }
    }

    pub fn is_shown(&self, plugin: &str, action: usize) -> bool {
        self.position(plugin, action).is_some()
    }

    fn position(&self, plugin: &str, action: usize) -> Option<usize> {
        self.windows.iter().position(|window| window.plugin == plugin && window.action == action && window.home.is_none())
    }

    fn embedded(&self, seat: Seat) -> Option<&Embedded> {
        match seat {
            Seat::SettingsTab => self.tab.as_ref(),
            Seat::OwnSettings => self.own_settings.as_ref(),
        }
    }

    pub fn embedded_mut(&mut self, seat: Seat) -> &mut Option<Embedded> {
        match seat {
            Seat::SettingsTab => &mut self.tab,
            Seat::OwnSettings => &mut self.own_settings,
        }
    }

    pub fn questions_of(&self, plugin: &str) -> usize {
        self.askers.iter().filter(|asker| asker.plugin == plugin).count()
    }

    pub fn outdate(&mut self) {
        self.redrawn = f64::NEG_INFINITY;
    }
}

impl Plugins {
    pub fn close_all(&mut self, ctx: &mut Ctx, plugin: &str) {
        self.themes.forget(ctx.state, plugin);
        ctx.state.additions.friend_bar.forget(plugin);
        self.interface.windows.retain(|window| window.plugin != plugin);
        self.interface.askers.retain(|asker| asker.plugin != plugin);
        for seat in SEATS {
            self.interface.embedded_mut(seat).take_if(|view| view.plugin == plugin);
        }
        self.overlays.forget(plugin);
        self.overlays.paint_floor(&mut ctx.state.dressing.painted_floor);
        ctx.state.additions.toolbar.set(Vec::new());
        let additions = &mut ctx.state.additions;
        let owners = [&mut additions.menu, &mut additions.friend_menu, &mut additions.friend_card].map(|menu| menu.clear());
        for owner in owners.into_iter().flatten() {
            ctx.emit(Event::Addition(AdditionUse::MenuChanged(owner)));
        }
        if ctx.state.focus.as_ref().is_some_and(|focus| focus.owner == NAME) {
            ctx.state.focus = None;
        }
    }

    pub fn toggle(&mut self, ctx: &mut Ctx, index: usize, action: usize, given: Argument) {
        let receives = self.running[index].action(action).is_some_and(|action| !action.parameters.is_empty());
        let given = if receives { given } else { Argument::Nothing };
        match self.interface.position(&self.running[index].about().id, action) {
            Some(window) if self.interface.windows[window].given == given => self.close(ctx, index, action),
            Some(window) => {
                self.interface.windows[window].given = given;
                self.interface.windows[window].raise(ctx);
                self.touch(ctx, View::Window(window), None);
            }
            None => self.open(ctx, index, action, given),
        }
    }

    pub(super) fn open(&mut self, ctx: &mut Ctx, index: usize, action: usize, given: Argument) {
        if let Some(window) = self.interface.position(&self.running[index].about().id, action) {
            return self.interface.windows[window].raise(ctx);
        }
        let (widgets, wishes) = self.running[index].opening_view(ctx, action, given.clone());
        let plugin = &self.running[index];
        let place = plugin.window_place(action);
        if let Some(window) = widgets.and_then(|widgets| PluginWindow::open(ctx, plugin, action, widgets, place)) {
            self.interface.windows.push(window.about(given));
        }
        self.grant(ctx, index, wishes);
    }

    fn close(&mut self, ctx: &mut Ctx, index: usize, action: usize) {
        if let Some(window) = self.interface.position(&self.running[index].about().id, action) {
            self.shut(ctx, window);
        }
    }

    fn shut(&mut self, ctx: &mut Ctx, window: usize) {
        let window = self.interface.windows.remove(window);
        window.leave(ctx);
        self.remember(&window.plugin, window.action, window.kept_place());
    }

    pub(super) fn remember(&mut self, plugin: &str, action: usize, place: Option<Rect>) {
        if let Some((index, place)) = self.index_of(plugin).zip(place) {
            self.running[index].remember_window(action, place);
        }
    }

    fn remember_places(&mut self) {
        for window in &self.interface.windows {
            let plugin = self.running.iter_mut().find(|running| running.about().id == window.plugin);
            if let Some((plugin, place)) = plugin.zip(window.kept_place()) {
                plugin.remember_window(window.action, place);
            }
        }
    }

    pub fn leave_windows(&mut self, ctx: &mut Ctx) {
        while let Some(last) = self.interface.windows.len().checked_sub(1) {
            self.shut(ctx, last);
        }
        self.interface.askers.clear();
    }

    pub fn close_next_page(&mut self, ctx: &mut Ctx) {
        let Some(page) = self.interface.closing.pop_front() else { return };
        let ui = &mut ctx.state.ui;
        let Some(id) = pages::window_of(&ui.roll, page) else { return };
        let Some(button) = ui.close_button_of(id) else {
            return pages::opening(page).into_iter().for_each(|toggle| ctx.emit(toggle));
        };
        let (x, y) = (button.x + button.w / 2, button.y + button.h / 2);
        ui.activate(id);
        ui.aim_at(id, x, y);
        let (x, y) = (x as f32, y as f32);
        for event in [Event::Press { x, y }, Event::Click { x, y }, Event::Release { x, y }] {
            ctx.emit(event);
        }
    }

    pub fn fulfil(&mut self, ctx: &mut Ctx, index: usize, wish: Wish) {
        self.answer_wish(ctx, index, wish);
        if self.manager.is_open() && !self.running[index].is_led() {
            self.manager.stay_on_top(ctx);
        }
    }

    fn answer_wish(&mut self, ctx: &mut Ctx, index: usize, wish: Wish) {
        match wish {
            Wish::Close(page) if !self.interface.closing.contains(&page) => self.interface.closing.push_back(page),
            Wish::Show { window, shown } => match self.running[index].window_named(&window) {
                Some(action) if shown => self.open(ctx, index, action, Argument::Nothing),
                Some(action) => self.close(ctx, index, action),
                None => {}
            },
            Wish::Theme(change) => {
                let plugin = self.running[index].about().id.clone();
                self.themes.add(ctx.state, &plugin, change);
            }
            Wish::Confirm { question } => self.ask_for_plugin(ctx, index, question, None),
            Wish::Ask { question, first } => self.ask_for_plugin(ctx, index, question, Some(first)),
            _ => {}
        }
    }

    fn ask_for_plugin(&mut self, ctx: &mut Ctx, index: usize, question: String, first: Option<String>) {
        let id = &self.running[index].about().id;
        if self.interface.questions_of(id) >= MOST_QUESTIONS {
            return log::warn!("plugin {id} asks too much: the player has not answered yet");
        }
        self.interface.asked += 1;
        let (number, writes) = (self.interface.asked, if first.is_some() { Writes::Text } else { Writes::Nothing });
        let purpose = Purpose::Tell { number, question: question.clone(), writes };
        let before = self.interface.askers.len();
        self.ask(ctx, index, question, first.unwrap_or_default(), purpose);
        if self.interface.askers.len() > before {
            self.answers.wait_for_user(&self.running[index].about().id, EventKind::Answered, number, ctx.time());
        }
    }

    pub fn ask(&mut self, ctx: &mut Ctx, index: usize, question: String, first: String, purpose: Purpose) {
        let plugin = &self.running[index];
        let title = plugin.cover().name().to_owned();
        let asker = Asker::open(ctx, plugin.cover(), &title, plugin.cover().phrases().say(&question), first, purpose);
        self.interface.askers.extend(asker);
    }

    fn accepted(&mut self, ctx: &mut Ctx, plugin: &str, purpose: Purpose) {
        let Some(index) = self.index_of(plugin) else { return };
        match purpose {
            Purpose::Write { .. } | Purpose::Agree { .. } | Purpose::Tell { .. } => {}
            Purpose::Run { action, given, replies } => self.run(ctx, index, action, (given, replies), Cause::Player),
            Purpose::Touch { action, given, touch } => {
                let clicked = Clicked::by(Some(&touch));
                let (_, wishes) = self.running[index].view_after(ctx, action, given, (Some(touch), clicked));
                self.grant(ctx, index, wishes);
            }
        }
    }

    pub fn tab_of(&mut self, ctx: &mut Ctx, window: usize, wanted: &str) -> Result<Touch, Vec<String>> {
        let Some((plugin, action, given)) = self.interface.drawn_by(View::Window(window)) else { return Err(Vec::new()) };
        let (Some(index), given) = (self.index_of(plugin), given.clone()) else { return Err(Vec::new()) };
        let widgets = self.running[index].view_at_once(ctx, action, given).0.unwrap_or_default();
        let read = self.running[index].cover().phrases().say(wanted);
        let mut known = Vec::new();
        let mut inside: VecDeque<&Widget> = widgets.iter().collect();
        while let Some(widget) = inside.pop_front() {
            if let Kind::Tabs { heads, .. } = &widget.kind {
                if let Some(at) = heads.iter().position(|head| head.title == read || head.title == wanted) {
                    return Ok(Touch { id: widget.id, change: Change::Picked(at as u32) });
                }
                known.extend(heads.iter().map(|head| head.title.clone()));
            }
            inside.extend(widget.kind.inside());
        }
        Err(known)
    }

    pub fn touch(&mut self, ctx: &mut Ctx, view: View, touch: Option<Touch>) {
        let clicked = Clicked::by(touch.as_ref());
        self.touch_after(ctx, view, (touch, clicked));
    }

    pub(super) fn redraw(&mut self, ctx: &mut Ctx, view: View) {
        let plugin = self.interface.drawn_by(view).and_then(|(plugin, ..)| self.index_of(plugin));
        if plugin.is_some_and(|plugin| !self.running[plugin].effort().rests()) {
            self.touch(ctx, view, None);
        }
    }

    pub(super) fn view_of(&self, index: usize, action: usize, given: &Argument) -> Option<View> {
        let id = self.running[index].about().id.as_str();
        let views = SEATS.into_iter().map(View::Inside).chain((0..self.interface.windows.len()).map(View::Window));
        views.into_iter().find(|&view| {
            let drawn = self.interface.drawn_by(view);
            drawn.is_some_and(|(plugin, shown, about)| (plugin, shown) == (id, action) && is_about_the_same(about, given))
        })
    }

    fn touch_after(&mut self, ctx: &mut Ctx, view: View, (touch, clicked): (Option<Touch>, Clicked)) {
        let Some((plugin, action, given)) = self.interface.drawn_by(view) else { return };
        let (Some(index), given) = (self.index_of(plugin), given.clone()) else { return };
        let is_touched = touch.is_some();
        let (widgets, wishes) = self.running[index].view_after(ctx, action, given, (touch, clicked));
        if let Some(widgets) = widgets {
            let start = Instant::now();
            self.interface.show(ctx, view, self.running[index].cover(), widgets);
            self.running[index].count(start.elapsed());
        }
        if is_touched {
            self.renew_words(ctx, index, Cause::Player);
        }
        if is_touched || !wishes.is_empty() {
            self.grant(ctx, index, wishes);
        }
    }

    pub fn press_over_a_window(&mut self, ctx: &mut Ctx, shortcut: Shortcut) -> bool {
        let mut windows = self.interface.windows.iter().enumerate();
        let Some((window, touch)) = windows.find_map(|(at, window)| Some((at, window.key(ctx, shortcut)?))) else { return false };
        self.touch(ctx, View::Window(window), Some(touch));
        true
    }

    pub fn react(&mut self, ctx: &mut Ctx, view: View, outcome: Outcome) {
        match outcome {
            Outcome::Touched(touch) => self.touch(ctx, view, Some(touch)),
            Outcome::Left(touch) => self.touch_after(ctx, view, (Some(touch), Clicked::Nowhere)),
            Outcome::Asked { question, touch } => {
                let Some((plugin, action, given)) = self.interface.drawn_by(view) else { return };
                let purpose = Purpose::Touch { action, given: given.clone(), touch };
                if let Some(index) = self.index_of(plugin) {
                    self.ask(ctx, index, question, String::new(), purpose);
                }
            }
        }
    }

    fn show_tab(&mut self, ctx: &mut Ctx) {
        let Some(tab) = self.interface.tab.as_mut() else { return };
        let Some(plugin) = running_named(&self.running, &tab.plugin) else { return };
        let bitmaps = tab.bitmaps(ctx, plugin.cover());
        let Some((node, revision)) = tab.node(ctx) else { return };
        let Some(shown) = ctx.state.additions.settings.shown_mut() else { return };
        shown.bitmaps = bitmaps;
        if shown.revision != revision {
            shown.revision = revision;
            shown.body = node.clone();
        }
    }

    pub fn follow_interface(&mut self, ctx: &mut Ctx, event: &Event) {
        self.follow_additions(ctx, event);
        for seat in SEATS {
            if let Some(outcome) = self.interface.embedded_mut(seat).as_mut().and_then(|view| view.follow(ctx, event)) {
                self.react(ctx, View::Inside(seat), outcome);
            }
        }
        if self.interface.is_empty() {
            return;
        }
        for index in (0..self.interface.askers.len()).rev() {
            let answer = self.interface.askers[index].event(ctx, event);
            if matches!(answer, Answer::Waiting) {
                continue;
            }
            let asker = self.interface.askers.remove(index);
            asker.leave(ctx);
            if let Some((number, answer)) = asker.told(&answer) {
                self.answer(ctx, number, &answer.into());
            } else if let Answer::Yes(purpose) = answer {
                self.accepted(ctx, &asker.plugin, *purpose);
            }
        }
        let steps: Vec<Step> = self.interface.windows.iter_mut().map(|window| window.event(ctx, event)).collect();
        for (window, step) in steps.into_iter().enumerate().rev() {
            match step {
                Step::Nothing => {}
                Step::Close if window < self.interface.windows.len() => self.shut(ctx, window),
                Step::Did(outcome) => self.react(ctx, View::Window(window), outcome),
                Step::Close => {}
            }
        }
    }

    pub fn keep_searching(&self, ctx: &mut Ctx) {
        let embedded = SEATS.into_iter().filter_map(|seat| self.interface.embedded(seat)?.searching());
        let searching = self.interface.windows.iter().filter_map(PluginWindow::searching).chain(embedded).next().map(str::to_owned);
        keep_searching(ctx, searching.as_deref());
    }

    pub fn update_interface(&mut self, ctx: &mut Ctx, now: f64) -> bool {
        for window in (0..self.interface.windows.len()).rev() {
            if let Some(outcome) = self.interface.windows.get_mut(window).and_then(|window| window.typed(ctx)) {
                self.react(ctx, View::Window(window), outcome);
            }
        }
        for seat in SEATS {
            if let Some(typed) = self.interface.embedded_mut(seat).as_mut().and_then(|view| view.typed(ctx)) {
                self.react(ctx, View::Inside(seat), typed);
            }
        }
        self.keep_icons(ctx);
        self.tell_pages(ctx);
        let has_changed_hands = std::mem::replace(&mut self.interface.carried, ctx.state.placing) != ctx.state.placing;
        let has_selected = std::mem::replace(&mut self.interface.selected, ctx.state.selected) != ctx.state.selected;
        let is_time = has_changed_hands || has_selected || now - self.interface.redrawn >= REDRAW.as_secs_f64();
        if is_time {
            self.interface.redrawn = now;
            self.running.iter_mut().for_each(|plugin| plugin.effort_mut().begin_drawing(now));
            self.settle_fixtures(ctx);
            self.settle_own_settings(ctx);
            if !ctx.state.ui.down {
                self.remember_places();
            }
            for window in (0..self.interface.windows.len()).rev() {
                self.redraw(ctx, View::Window(window));
            }
        } else if self.draws_over() && self.interface.sight.has_changed(ctx.state) {
            self.follow_sight(ctx);
        }
        is_time
    }

    fn tell_pages(&mut self, ctx: &mut Ctx) {
        let Turned { opened, closed } = self.pages.follow(&ctx.state.ui.roll);
        for page in opened {
            self.tell(ctx, Opened { page }.into());
        }
        for page in closed {
            self.tell(ctx, Closed { page }.into());
        }
    }

    pub fn lets_open(&mut self, ctx: &mut Ctx, event: &Event) -> bool {
        let Some(page) = pages::opened_by(event).filter(|_| self.hears(EventKind::PageOpening)) else { return true };
        if pages::window_of(&ctx.state.ui.roll, page).is_some() {
            return true;
        }
        !self.tell(ctx, Opening::new(page).into()).is_cancelled() || page == Page::Settings
    }

    pub fn draw_interface(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.place_cards(ctx);
        self.show_tab(ctx);
        self.overlays.draw(ctx, frame, &mut self.running);
        let Self { interface, running, .. } = self;
        for window in &mut interface.windows {
            if let Some(plugin) = running.iter_mut().find(|running| running.about().id == window.plugin) {
                let start = Instant::now();
                window.draw(ctx, frame, plugin.cover());
                plugin.count(start.elapsed());
            }
        }
        if let Some(tab) = &mut interface.tab {
            tab.draw_popup(ctx, frame);
        }
        for asker in &mut interface.askers {
            if let Some(plugin) = running_named(running, &asker.plugin) {
                asker.draw(ctx, frame, plugin.cover());
            }
        }
    }
}
