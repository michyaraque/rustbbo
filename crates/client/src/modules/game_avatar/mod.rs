mod motion;
mod render;

use ahash::AHashMap;
use avatar::compose::{Composer, Gesture, Placed};
use avatar::figure::{FigureEntry, parse_figure};
use framework::{Manifest, Module, ModuleDef};
use glam::DVec3;
use proto::messages::{RoomUnit, parse_statuses, parse_units};
use proto::wire::{Reader, WireResult};

use crate::host::{Client, Ctx, Event, Frame};
use motion::Motion;

const USE_MS: f64 = 1500.0;

pub struct Unit {
    pub info: RoomUnit,
    pub figure: Vec<FigureEntry>,
    pub motion: Motion,
    pub body: i32,
    pub head: i32,
    pub posture: Option<String>,
    pub can_stand_up: bool,
    pub gesture: Option<(Gesture, Option<f64>)>,
    pub dance: Option<u8>,
    pub carry: Option<(u32, Option<f64>)>,
}

#[derive(Default)]
pub struct Units {
    pub map: AHashMap<i32, Unit>,
}

impl Units {
    pub fn get(&self, index: i32) -> Option<&Unit> {
        self.map.get(&index)
    }
}

#[derive(Default)]
pub struct Avatars {
    composer: Composer,
    parts: Vec<Placed>,
}

impl ModuleDef<Client> for Avatars {
    const MANIFEST: Manifest = Manifest::new("game_avatar")
        .describe("Users, pets and bots in the room")
        .deps(&["game_room"])
        .packets(&["Users", "UserUpdate", "UserRemove", "UserChange", "Expression", "Sleep", "Dance", "CarryObject", "UseObject"])
        .layer(20);
}

impl Units {
    fn handle(&mut self, name: &str, r: &mut Reader, now_ms: f64) -> WireResult<()> {
        match name {
            "Expression" => {
                let (index, kind) = (r.int()?, r.int()?);
                if let (Some(u), Some((g, ms))) = (self.map.get_mut(&index), Gesture::from_expression(kind)) {
                    u.gesture = Some((g, ms.map(|ms| now_ms + ms as f64)));
                }
            }
            "CarryObject" => {
                let (index, item) = (r.int()?, r.int()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.carry = (item > 0).then_some((item as u32, None));
                }
            }
            "UseObject" => {
                let (index, item) = (r.int()?, r.int()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.carry = (item > 0).then_some((item as u32, Some(now_ms + USE_MS)));
                }
            }
            "Dance" => {
                let (index, style) = (r.int()?, r.int()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.dance = (1..=4).contains(&style).then_some(style as u8);
                }
            }
            "Sleep" => {
                let (index, asleep) = (r.int()?, r.bool()?);
                if let Some(u) = self.map.get_mut(&index) {
                    u.gesture = asleep.then_some((Gesture::Sleep, None));
                }
            }
            "Users" => {
                for info in parse_units(r)? {
                    let at = DVec3::new(info.x as f64, info.y as f64, info.z);
                    let body = info.direction;
                    self.map.insert(
                        info.index,
                        Unit {
                            figure: parse_figure(&info.figure),
                            motion: Motion::at(at),
                            body,
                            head: body,
                            posture: None,
                            can_stand_up: false,
                            gesture: None,
                            dance: None,
                            carry: None,
                            info,
                        },
                    );
                }
            }
            "UserUpdate" => {
                for s in parse_statuses(r)? {
                    let Some(u) = self.map.get_mut(&s.index) else {
                        continue;
                    };
                    let lift = s.posture.as_ref().map_or(0.0, |p| p.1);
                    let here = DVec3::new(s.x as f64, s.y as f64, s.z + lift);
                    match s.target {
                        Some((tx, ty, tz)) => u.motion.walk(here, DVec3::new(tx as f64, ty as f64, tz)),
                        None => u.motion.place(here),
                    }
                    u.body = s.body;
                    u.head = s.head;
                    u.can_stand_up = s.sit_can_stand_up;
                    if s.actions.iter().any(|(k, _)| k == "wav") {
                        u.gesture = Some((Gesture::Wave, Some(now_ms + 5000.0)));
                    } else if s.actions.iter().any(|(k, _)| k == "sign") {
                        u.gesture = Some((Gesture::Sign, Some(now_ms + 5000.0)));
                    }
                    u.posture = s.posture.map(|p| p.0);
                }
            }
            "UserRemove" => {
                let index: i32 = r.str()?.trim().parse().unwrap_or(-1);
                self.map.remove(&index);
            }
            "UserChange" => {
                let index = r.int()?;
                let figure = r.string()?;
                if let Some(u) = self.map.get_mut(&index) {
                    u.figure = parse_figure(&figure);
                    u.info.figure = figure;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl Module<Client> for Avatars {
    fn unload(&mut self, ctx: &mut Ctx) {
        ctx.state.units.map.clear();
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let now_ms = ctx.time() * 1000.0;
        if let Err(e) = ctx.state.units.handle(name, r, now_ms) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::RoomEntered { .. } = event {
            ctx.state.units.map.clear();
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        for u in ctx.state.units.map.values_mut() {
            u.motion.advance(dt as f64 * 1000.0);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let time_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref().filter(|v| v.is_ready()), state.boot.as_ref()) else { return };
        let center = state.screen.center();
        let mut painter = render::AvatarPainter {
            content: &boot.content.avatar,
            gamedata: &boot.gamedata,
            assets: &mut state.assets,
            painter: &mut frame.painter,
            white: state.screen.white,
        };
        for u in state.units.map.values() {
            let Some((sx, sy, depth)) = view.screen(u.motion.position()) else { continue };
            painter.paint(&mut self.composer, &mut self.parts, u, [sx as f32 + center[0], sy as f32 + center[1]], depth, time_ms);
        }
    }
}
