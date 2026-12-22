mod chatter;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::BotCommandConfiguration;
use proto::wire::Reader;

use self::window::{Click, SkillWindow, classify};
use crate::engine::browser;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;

const NAME: &str = "game_avatar_bot_skills";
const HELP_PAGE: &str = "link.format.bots.help";

#[derive(Default)]
pub struct BotSkills {
    open: Vec<SkillWindow>,
}

impl ModuleDef<Client> for BotSkills {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Name and speech settings of the rentable bots")
        .deps(&["game_avatar_menu"])
        .packets(&["BotCommandConfiguration"])
        .autoload(44)
        .layer(95);
}

fn release_focus(state: &mut State) {
    if state.focus.as_ref().is_some_and(|focus| focus.owner == NAME) {
        state.focus = None;
    }
}

impl BotSkills {
    fn configure(&mut self, ctx: &mut Ctx, bot_id: i32, skill: i32, at: (i32, i32)) {
        let Some(open) = SkillWindow::open(ctx.state, bot_id, skill, at) else { return };
        self.open.retain(|window| window.skill != skill);
        ctx.post(&open.request());
        self.open.push(open);
    }

    fn close_all(&mut self, state: &mut State) {
        if !self.open.is_empty() {
            self.open.clear();
            release_focus(state);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, event: &Event) {
        let handled = self.open.iter_mut().enumerate().find_map(|(at, window)| Some((at, window.dialog.handle(&ctx.state.ui, event)?)));
        let Some((at, click)) = handled.and_then(|(at, path)| Some((at, classify(&path)?))) else { return };
        match click {
            Click::Save | Click::Cancel => {
                let window = self.open.remove(at);
                release_focus(ctx.state);
                if click == Click::Save {
                    ctx.post(&window.command());
                }
            }
            Click::Help => {
                if let Some(boot) = ctx.state.boot.as_ref() {
                    browser::open_site_page(&boot.gamedata.variables, HELP_PAGE);
                }
            }
            Click::Automatic | Click::Mixed => self.open[at].toggle(click),
            Click::Edit(_) if ctx.state.focus.as_ref().is_some_and(|focus| focus.owner == NAME) => {}
            Click::Edit(field) => ctx.state.focus = self.open[at].focus(field),
        }
    }
}

impl Module<Client> for BotSkills {
    fn packet(&mut self, _ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match BotCommandConfiguration::parse(r) {
            Ok(configuration) => {
                let mut open = self.open.iter_mut();
                if let Some(window) = open.find(|w| w.bot_id == configuration.bot_id && w.skill == configuration.skill) {
                    window.configure(configuration.data);
                }
            }
            Err(e) => log::warn!("{name}: {e}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            &Event::ConfigureBotSkill { bot_id, skill, at } => self.configure(ctx, bot_id, skill, at),
            Event::RoomEntered { .. } | Event::RoomLeft => self.close_all(ctx.state),
            Event::Submit { focus } if focus.is(NAME, window::TEXT) => {
                if let Some(focus) = ctx.state.focus.as_mut() {
                    focus.insert("\r");
                }
            }
            _ => self.click(ctx, event),
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        for open in &mut self.open {
            open.sync(state.focus.as_ref());
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .window(&mut open.dialog.window, &mut state.ui);
        }
    }
}
