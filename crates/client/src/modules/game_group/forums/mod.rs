use framework::{Manifest, Module, ModuleDef};
use proto::messages::GetUnreadForumsCount;
use proto::wire::Reader;

use crate::host::{Client, Ctx, Event};

const POLL_PERIOD: &str = "groupforum.poll.period";
const DEFAULT_PERIOD: f64 = 300.0;

#[derive(Default)]
pub struct Forums {
    next_poll: Option<f64>,
}

impl ModuleDef<Client> for Forums {
    const MANIFEST: Manifest = Manifest::new("game_group_forums")
        .describe("Unread group forums count")
        .deps(&["game_group_info"])
        .autoload(42)
        .packets(&["UnreadForumsCount"]);
}

impl Forums {
    fn poll(&mut self, ctx: &mut Ctx) {
        let period = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(POLL_PERIOD)).and_then(|v| v.trim().parse().ok());
        self.next_poll = Some(ctx.time() + period.unwrap_or(DEFAULT_PERIOD));
        ctx.post(&GetUnreadForumsCount);
    }
}

impl Module<Client> for Forums {
    fn packet(&mut self, ctx: &mut Ctx, _name: &str, r: &mut Reader) {
        if let Ok(count) = r.int() {
            ctx.state.pending.set_forums(count);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Authenticated { .. } = event {
            self.poll(ctx);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if self.next_poll.is_some_and(|at| ctx.time() >= at) {
            self.poll(ctx);
        }
    }
}
