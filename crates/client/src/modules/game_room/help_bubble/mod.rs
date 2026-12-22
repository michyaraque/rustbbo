mod bubble;
mod placement;
mod script;
mod views;

use framework::{Manifest, Module, ModuleDef};

use self::bubble::Bubble;
use self::script::{Command, Script, Step, Tip, parse};
use crate::host::{Client, Ctx, Event, Frame};

const PROCEED: &str = "NewUserExperienceScriptProceed";

enum Search {
    Open(Tip, Step),
    Move(usize),
}

#[derive(Default)]
pub struct HelpBubbles {
    script: Script,
    bubbles: Vec<Bubble>,
    search: Option<Search>,
    pending: usize,
    screen: (i32, i32),
}

impl ModuleDef<Client> for HelpBubbles {
    const MANIFEST: Manifest = Manifest::new("game_room_help_bubble")
        .views(views::VIEWS)
        .describe("Bubbles that point new users at the parts of the interface")
        .deps(&["game_room"])
        .autoload(60)
        .layer(155);
}

impl HelpBubbles {
    fn receive(&mut self, ctx: &mut Ctx, link: &str) {
        let Some(boot) = ctx.state.boot.as_ref().filter(|_| ctx.state.room.is_some()) else { return };
        match parse(link, |key| boot.gamedata.texts.get(key)) {
            Some(Command::Add(tips)) => {
                self.script.push(tips);
                self.pending += 1;
            }
            Some(Command::Remove(element)) => {
                if let Some(at) = self.bubbles.iter().position(|bubble| bubble.element == element) {
                    self.remove(at);
                }
            }
            None => {}
        }
    }

    fn remove(&mut self, at: usize) {
        self.bubbles.remove(at);
        if matches!(self.search, Some(Search::Move(_))) {
            self.search = Some(Search::Move(0));
        }
        self.pending += 1;
    }

    fn dismiss(&mut self, ctx: &mut Ctx, at: usize) {
        if self.bubbles[at].step == Step::Last {
            ctx.send(PROCEED, |_| {});
        }
        self.remove(at);
    }

    fn seek(&mut self, ctx: &mut Ctx) {
        let screen = ctx.state.screen.size();
        if self.search.is_none() && self.screen != screen && !self.bubbles.is_empty() {
            self.search = Some(Search::Move(0));
        }
        self.screen = screen;
        if self.search.is_none() && self.pending > 0 {
            self.pending -= 1;
            self.search = self.script.advance().map(|(tip, step)| Search::Open(tip, step));
        }
        match &self.search {
            Some(Search::Open(tip, _)) => ctx.state.spotlight.seek(tip.target()),
            Some(Search::Move(at)) => match self.bubbles.get(*at) {
                Some(bubble) => ctx.state.spotlight.seek(&bubble.target),
                None => self.search = None,
            },
            None => {}
        }
    }

    fn found(&mut self, ctx: &mut Ctx) {
        let Some(search) = self.search.take() else { return };
        let lit = ctx.state.spotlight.finish();
        match (search, lit) {
            (Search::Open(tip, step), Some(lit)) => {
                self.bubbles.retain(|bubble| bubble.element != tip.element);
                self.bubbles.extend(Bubble::open(ctx, &tip, step, lit));
            }
            (Search::Open(..), None) => self.pending += 1,
            (Search::Move(at), lit) => {
                if let (Some(bubble), Some(lit)) = (self.bubbles.get_mut(at), lit) {
                    bubble.place(lit, self.screen);
                }
                self.search = (at + 1 < self.bubbles.len()).then_some(Search::Move(at + 1));
            }
        }
    }
}

impl Module<Client> for HelpBubbles {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::ClientLink(ref link) => self.receive(ctx, link),
            Event::RoomLeft | Event::RoomSessionStarted { .. } => {
                *self = Self::default();
                ctx.state.spotlight.finish();
            }
            Event::Hover { x, y } => self.bubbles.iter_mut().for_each(|bubble| bubble.hover(x as i32, y as i32)),
            Event::Click { x, y } => {
                let dismissed = self.bubbles.iter().position(|bubble| bubble.is_dismissed_by(&ctx.state.ui, x as i32, y as i32));
                if let Some(at) = dismissed {
                    self.dismiss(ctx, at);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if self.pending > 0 || !self.bubbles.is_empty() || self.search.is_some() {
            self.seek(ctx);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.found(ctx);
        for bubble in &mut self.bubbles {
            bubble.draw(ctx, frame);
        }
    }
}
