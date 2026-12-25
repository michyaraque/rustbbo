mod lag;
mod latency;
mod performance;

use framework::{Manifest, Module, ModuleDef};
use platform::clock::Instant;
use proto::messages::{LagWarningReport, parse_chat_tracking};
use proto::wire::Reader;

use self::lag::LagWarnings;
use self::latency::LatencyTracker;
use self::performance::{PerformanceTracker, Reports, Rules};
use crate::chat::lag::Echo;
use crate::host::{Client, Ctx, Event};

#[derive(Default)]
pub struct Tracking {
    latency: LatencyTracker,
    lag: LagWarnings,
    performance: PerformanceTracker,
    last_frame: Option<Instant>,
    online: bool,
}

impl ModuleDef<Client> for Tracking {
    const MANIFEST: Manifest =
        Manifest::new("game_tracking").describe("Latency pings, late chat lines and their reports, and the times of the frames only if asked to").autoload(30).packets(&["LatencyPingResponse", "Chat"]);
}

fn now_ms(ctx: &Ctx) -> i64 {
    (ctx.time() * 1000.0) as i64
}

fn variable(ctx: &Ctx, key: &str, default: i32) -> i32 {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

fn is_true(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(key))
}

fn performance_rules(ctx: &Ctx) -> Option<Rules> {
    let percent = variable(ctx, performance::DEVIANCE, performance::DEFAULT_DEVIANCE);
    is_true(ctx, performance::TOLD).then(|| Rules {
        slow_ms: variable(ctx, performance::SLOW_LIMIT, performance::DEFAULT_SLOW_LIMIT),
        interval_seconds: variable(ctx, performance::INTERVAL, performance::DEFAULT_INTERVAL),
        limit: variable(ctx, performance::REPORT_LIMIT, performance::DEFAULT_REPORT_LIMIT),
        reports: if is_true(ctx, performance::DISTRIBUTION) { Reports::WhenChangedBy { percent } } else { Reports::Always },
    })
}

impl Module<Client> for Tracking {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Authenticated { .. } = event {
            self.latency.init(
                variable(ctx, latency::INTERVAL, latency::DEFAULT_INTERVAL),
                variable(ctx, latency::REPORT_INDEX, latency::DEFAULT_REPORT_INDEX),
                variable(ctx, latency::REPORT_DELTA, latency::DEFAULT_REPORT_DELTA),
            );
            self.performance.init(performance_rules(ctx));
            self.lag.init(is_true(ctx, lag::ENABLED), variable(ctx, lag::INTERVAL, lag::DEFAULT_INTERVAL));
            self.online = true;
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = now_ms(ctx);
        let frame_ms = self.last_frame.replace(Instant::now()).map_or(0.0, |last| last.elapsed().as_secs_f64() * 1000.0);
        if let Some(log) = self.performance.update(frame_ms, now).filter(|_| self.online) {
            ctx.post(&log);
        }
        if let Some(warnings) = self.lag.due(now) {
            ctx.post(&LagWarningReport { warnings });
        }
        if self.online && self.latency.due(now) {
            let id = self.latency.ping(now);
            ctx.send("LatencyPingRequest", |w| {
                w.int(id);
            });
        }
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "Chat" {
            let now_ms = ctx.time() * 1000.0;
            let echo = parse_chat_tracking(r).ok().and_then(|tracking| ctx.state.sent_lines.received(tracking, now_ms));
            if echo == Some(Echo::Late) {
                self.lag.warn();
            }
            return;
        }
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
