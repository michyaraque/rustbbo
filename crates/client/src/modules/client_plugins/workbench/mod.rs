mod cues;
mod diary;
pub mod hand;
mod panel;
mod terminal;
mod troubles;

use plugin_host::{About, Fault, Package};
use plugins::ui::{Kind, Memory, TextLook, Touch, Ui, Widget};
use ui::skin::Rect;

pub use self::diary::Diary;
use self::hand::Gesture;
use self::panel::{Panel, Report, Request};
use self::terminal::{Terminal, Written};
use self::troubles::Troubles;
pub use self::troubles::{Mistakes, mistakes};
use super::cover::Cover;
use super::places;
use super::running::Running;
use super::window::{Outcome, PluginWindow, Shape, Step};
use crate::additions::CATALOGUE_LINK;
use crate::host::{Ctx, Event, Exit, Frame};
use crate::modules::client_demo::rehearsal::{self, Cue, Refusal, TERMINAL};
use crate::modules::game_chat::commands::KNOWN;

const COMMAND: &str = "dev";
const REHEARSE: &str = "try";
const TITLE: &str = "What your plugins do";
const TO_FIX: &str = "To fix";
const WIDTH: i32 = 400;
const AT: (i32, i32) = (12, 30);
const NOTICE_WIDTH: i32 = 330;
const NOTICE_AT: (i32, i32) = (12, 90);
const MOST_TOLD: usize = 4;
const LOOK_AGAIN: f64 = 0.1;

/// What helps the author of a plugin while they try it. It does nothing unless the client was opened to try plugins.
pub struct Workbench {
    diary: Diary,
    terminal: Option<Terminal>,
    troubles: Troubles,
    cover: Cover,
    panel: Panel,
    memory: Memory,
    window: Option<PluginWindow>,
    notice: Option<PluginWindow>,
    told: Vec<(String, String)>,
    has_failed: bool,
}

impl Default for Workbench {
    fn default() -> Self {
        let about = About { id: COMMAND.to_owned(), name: [("en".to_owned(), TITLE.to_owned())].into(), ..About::default() };
        Self {
            diary: Diary::default(),
            terminal: None,
            troubles: Troubles::default(),
            cover: Cover::new(Package::empty(about), "en"),
            panel: Panel::default(),
            memory: Memory::default(),
            window: None,
            notice: None,
            told: Vec::new(),
            has_failed: false,
        }
    }
}

fn shape(title: &str, width: i32) -> (usize, Shape) {
    (0, Shape { title: title.to_owned(), size: (width, 0), is_resizable: false })
}

fn paragraph(id: usize, text: &str, look: TextLook) -> Widget {
    Widget::new(id as u32, Kind::Text { text: text.to_owned(), look })
}

impl Workbench {
    pub fn start(&mut self, ctx: &Ctx) {
        if ctx.state.settings.follows_terminal {
            self.terminal = Some(Terminal::open());
        }
    }

    /// Somebody who writes plugins is here.
    pub fn turn_on(&mut self, ctx: &Ctx) {
        self.diary.keep();
        self.panel.is_in_demo = ctx.state.settings.demo;
    }

    /// Takes everything for them away from the screen.
    pub fn turn_off(&mut self, ctx: &mut Ctx) {
        if let Some(window) = self.window.take() {
            window.leave(ctx);
        }
        self.diary.put_away();
        self.notice = None;
        self.told.clear();
    }

    pub fn diary(&self) -> &Diary {
        &self.diary
    }

    pub fn is_on(&self) -> bool {
        self.diary.is_kept()
    }

    /// Whether nobody writes plugins here nor is anything waiting to be said to them.
    pub fn is_idle(&self) -> bool {
        !self.is_on() && self.terminal.is_none() && !self.has_failed
    }

    /// How long until the folder of the plugins is looked at again.
    pub fn patience(&self, usual: f64) -> f64 {
        if self.is_on() { LOOK_AGAIN } else { usual }
    }

    pub fn fail(&mut self, plugin: &str, why: &str, now: f64) {
        self.diary.trouble(plugin, why, now);
        self.troubles.fail(plugin, why);
        self.has_failed = true;
    }

    /// Something the author asked for does not exist.
    pub fn refuse(&mut self, why: &str) {
        log::warn!(target: TERMINAL, "{why}");
        self.has_failed = true;
    }

    /// A line of the chat, or something for the demo hotel, was not understood.
    fn not_rehearsed(&mut self, ctx: &Ctx, refusal: &Refusal) {
        match refusal {
            Refusal::Cue(why) => self.refuse(why),
            Refusal::Command(line) => {
                let Some((name, _)) = places::command(line).filter(|(name, _)| !KNOWN.iter().any(|known| known.name == *name)) else {
                    return;
                };
                let added: Vec<String> = ctx.state.added_commands.iter().map(|command| format!(":{}", command.name)).collect();
                let added = if added.is_empty() { "nothing".to_owned() } else { added.join(", ") };
                self.refuse(&format!("no command is called :{name}. Your plugins have {added}"));
            }
        }
    }

    /// Tells what a plugin uses and does not say, or that it says it all now.
    pub fn show_lie(&mut self, plugin: &str, lie: Option<&Fault>) {
        self.troubles.show_lie(plugin, lie.map(ToString::to_string));
    }

    pub fn is_fixed(&mut self, plugin: &str) {
        self.troubles.is_fixed(plugin);
    }

    /// Shows what does not build, and takes it away when it does.
    pub fn show_mistakes(&mut self, mistakes: Mistakes) {
        self.troubles.builds = mistakes;
    }

    /// Whether a line of the chat box was for the author of the plugins.
    pub fn takes(&mut self, ctx: &mut Ctx, line: &str) -> bool {
        if !self.is_on() {
            return false;
        }
        match places::command(line) {
            Some((command, _)) if command == COMMAND => self.toggle(ctx),
            Some((command, words)) if command == REHEARSE => self.rehearse(ctx, &words),
            _ => return false,
        }
        true
    }

    fn rehearse(&mut self, ctx: &mut Ctx, line: &str) {
        if !ctx.state.settings.demo {
            self.refuse("only the demo hotel can be asked to do things: open the client with --demo");
            return;
        }
        let done = match rehearsal::find(line) {
            Some((Cue::Click, name)) => hand::move_to(ctx, Gesture::Click, name),
            Some((Cue::Select, name)) => hand::move_to(ctx, Gesture::Select, name),
            Some(_) => {
                ctx.emit(Event::Rehearse(line.to_owned()));
                Ok(())
            }
            None => {
                let known: Vec<&str> = Cue::ALL.iter().map(|cue| cue.name()).collect();
                Err(format!("the demo hotel does not know how to \"{line}\". It can: {}", known.join(", ")))
            }
        };
        if let Err(why) = done {
            self.refuse(&why);
        }
    }

    fn follow_terminal(&mut self, ctx: &mut Ctx) {
        while let Some(terminal) = &self.terminal {
            match terminal.next() {
                Written::Nothing => return,
                Written::Gone => {
                    self.terminal = None;
                    ctx.state.exit = Some(Exit::Quit);
                }
                Written::Line(line) if line.trim().is_empty() || !ctx.state.settings.demo => {}
                Written::Line(line) if line.trim_start().starts_with(':') => ctx.emit(Event::Text { line, shift: false }),
                Written::Line(line) => self.rehearse(ctx, &line),
            }
        }
    }

    fn reports(&self, running: &[Running]) -> Vec<Report> {
        let report = |plugin: &Running| {
            let About { id, version, .. } = plugin.about();
            Report {
                id: id.clone(),
                version: version.clone(),
                heard: plugin.heard().to_vec(),
                fault: plugin.fault().map(ToString::to_string),
                memory: plugin.memory_size(),
                effort: self.diary.effort(id),
            }
        };
        running.iter().map(report).collect()
    }

    fn widgets(&mut self, ctx: &mut Ctx, running: &[Running], touch: Option<Touch>) -> Vec<Widget> {
        let reports = self.reports(running);
        let mut request = None;
        let Self { panel, memory, diary, .. } = self;
        if touch.is_some() {
            Ui::draw(memory, touch, |ui| request = panel.draw(ui, diary, &reports));
        }
        let widgets = Ui::draw(memory, None, |ui| _ = panel.draw(ui, diary, &reports));
        match request {
            Some(Request::Rehearse(line)) => self.rehearse(ctx, line.trim()),
            Some(Request::Catalogue) => ctx.emit(Event::ClientLink(CATALOGUE_LINK.into())),
            None => {}
        }
        widgets
    }

    /// Opens the developer window, or closes it.
    pub fn toggle(&mut self, ctx: &mut Ctx) {
        if let Some(window) = self.window.take() {
            window.leave(ctx);
            return self.diary.close();
        }
        self.diary.open();
        let widgets = self.widgets(ctx, &[], None);
        self.window = PluginWindow::shaped(ctx, &self.cover, shape(TITLE, WIDTH), widgets, Some(Rect::new(AT.0, AT.1, WIDTH, 0)));
    }

    fn redraw(&mut self, ctx: &mut Ctx, running: &[Running], touch: Option<Touch>) {
        let widgets = self.widgets(ctx, running, touch);
        if let Some(window) = &mut self.window {
            window.show(ctx, &self.cover, widgets);
        }
    }

    /// Moves everything on. `is_time` says that what is on the screen may be drawn again.
    pub fn update(&mut self, ctx: &mut Ctx, running: &[Running], is_time: bool) {
        self.follow_terminal(ctx);
        if self.has_failed && ctx.state.settings.stops_at_trouble {
            ctx.state.exit = Some(Exit::Failed);
        }
        if !self.is_on() {
            return;
        }
        if let Some(Outcome::Touched(touch)) = self.window.as_mut().and_then(|window| window.typed(ctx)) {
            self.redraw(ctx, running, Some(touch));
        }
        if is_time && self.window.is_some() {
            self.redraw(ctx, running, None);
        }
        let told = self.troubles.told();
        if told != self.told {
            self.told = told;
            self.show_troubles(ctx);
        }
    }

    fn show_troubles(&mut self, ctx: &mut Ctx) {
        if self.told.is_empty() {
            return self.notice = None;
        }
        let bold = TextLook { is_bold: true, ..TextLook::default() };
        let mut widgets = Vec::new();
        for (index, (title, text)) in self.told.iter().take(MOST_TOLD).enumerate() {
            let is_of_the_same = index.checked_sub(1).is_some_and(|before| self.told[before].0 == *title);
            if !is_of_the_same {
                widgets.push(paragraph(index * 2, title, bold));
            }
            widgets.push(paragraph(index * 2 + 1, text, TextLook::default()));
        }
        if let Some(more) = self.told.len().checked_sub(MOST_TOLD).filter(|more| *more > 0) {
            widgets.push(paragraph(MOST_TOLD * 2, &format!("and {more} more"), TextLook::default()));
        }
        let at = Rect::new(NOTICE_AT.0, NOTICE_AT.1, NOTICE_WIDTH, 0);
        self.notice = PluginWindow::shaped(ctx, &self.cover, shape(TO_FIX, NOTICE_WIDTH), widgets, Some(at));
    }

    pub fn event(&mut self, ctx: &mut Ctx, running: &[Running], event: &Event) {
        if let Event::NotRehearsed(refusal) = event
            && self.is_on()
        {
            self.not_rehearsed(ctx, refusal);
        }
        if let Some(notice) = &mut self.notice
            && matches!(notice.event(ctx, event), Step::Close)
        {
            self.notice = None;
        }
        match self.window.as_mut().map(|window| window.event(ctx, event)) {
            Some(Step::Close) => self.toggle(ctx),
            Some(Step::Did(Outcome::Touched(touch))) => self.redraw(ctx, running, Some(touch)),
            _ => {}
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        for window in self.notice.iter_mut().chain(&mut self.window) {
            window.draw(ctx, frame, &self.cover);
        }
    }
}
