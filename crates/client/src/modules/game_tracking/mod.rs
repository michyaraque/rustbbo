mod latency;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;

use self::latency::LatencyTracker;
use crate::host::{Client, Ctx, Event};

#[derive(Default)]
pub struct Tracking {
    latency: LatencyTracker,
    online: bool,
}

impl ModuleDef<Client> for Tracking {
    const MANIFEST: Manifest =
        Manifest::new("game_tracking").describe("Latency pings and their reports").autoload(30).packets(&["LatencyPingResponse"]);
}

fn now_ms(ctx: &Ctx) -> i64 {
    (ctx.time() * 1000.0) as i64
}

fn variable(ctx: &Ctx, key: &str, default: i32) -> i32 {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

impl Module<Client> for Tracking {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Authenticated { .. } = event {
            self.latency.init(
                variable(ctx, latency::INTERVAL, latency::DEFAULT_INTERVAL),
                variable(ctx, latency::REPORT_INDEX, latency::DEFAULT_REPORT_INDEX),
                variable(ctx, latency::REPORT_DELTA, latency::DEFAULT_REPORT_DELTA),
            );
            self.online = true;
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = now_ms(ctx);
        if self.online && self.latency.due(now) {
            let id = self.latency.ping(now);
            ctx.send("LatencyPingRequest", |w| {
                w.int(id);
            });
        }
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name != "LatencyPingResponse" {
            return;
        }
        let Ok(id) = r.int() else { return };
        let now = now_ms(ctx);
        if let Some(report) = self.latency.pong(id, now) {
            ctx.send("LatencyPingReport", |w| {
                w.int(report.average).int(report.filtered_average).int(report.count);
            });
        }
        ctx.state.net.latency_ms = self.latency.latest();
    }
}
