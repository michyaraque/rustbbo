mod row;
#[cfg(test)]
mod tests;
mod widget;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{AvatarEffectActivated, AvatarEffectAdded, parse_avatar_effects};
use proto::wire::{Reader, WireResult};

use self::widget::{Click, EffectsWidget};
use crate::modules::game_avatar::avatar_effects::Outgoing;
use crate::host::{Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const WHEEL_STEP: i32 = 20;
const NO_EFFECT: i32 = -1;

#[derive(Default)]
pub struct Effects {
    widget: Option<EffectsWidget>,
}

impl ModuleDef<Client> for Effects {
    const MANIFEST: Manifest = Manifest::new("game_avatar_effects").views(views::VIEWS)
        .describe("Avatar effects inventory and the effects widget")
        .deps(&["game_room"])
        .packets(&["AvatarEffects", "AvatarEffectAdded", "AvatarEffectActivated", "AvatarEffectExpired", "RoomEntryInfo"])
        .autoload(40)
        .layer(90);
}

fn flag(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(key)).is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

fn send(ctx: &mut Ctx, out: Vec<Outgoing>) {
    for message in out {
        match message {
            Outgoing::Activated(kind) => ctx.send("AvatarEffectActivated", |w| {
                w.int(kind);
            }),
            Outgoing::Selected(kind) => ctx.send("AvatarEffectSelected", |w| {
                w.int(kind);
            }),
        }
    }
}

impl Effects {
    fn handle(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) -> WireResult<()> {
        let now = ctx.time();
        let effects = &mut ctx.state.avatar_effects;
        match name {
            "AvatarEffects" => effects.receive(&parse_avatar_effects(r)?, now),
            "AvatarEffectAdded" => effects.added(AvatarEffectAdded::parse(r)?),
            "AvatarEffectActivated" => effects.activated(AvatarEffectActivated::parse(r)?.kind, now),
            "AvatarEffectExpired" => effects.expired(r.int()?),
            "RoomEntryInfo" => {
                if flag(ctx, "effects.reactivate.on.room.entry") {
                    let mut out = Vec::new();
                    ctx.state.avatar_effects.reactivate_last(&mut out);
                    send(ctx, out);
                }
                return Ok(());
            }
            _ => return Ok(()),
        }
        self.open(ctx);
        Ok(())
    }

    fn open(&mut self, ctx: &mut Ctx) {
        let Some(widget) = self.widget.as_mut() else { return };
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let texts = |key: &str| boot.gamedata.texts.get(key);
        widget.update(&boot.content.ui.effects, &ctx.state.avatar_effects, ctx.time(), &texts);
        widget.window.visible = true;
    }

    fn select(&mut self, ctx: &mut Ctx, kind: i32, in_use: bool) {
        let mut out = Vec::new();
        if in_use {
            ctx.state.avatar_effects.stop_using(kind, &mut out);
        } else {
            ctx.state.avatar_effects.use_effect(kind, &mut out);
        }
        send(ctx, out);
        self.open(ctx);
    }

    fn choose(&mut self, ctx: &mut Ctx, kind: i32) {
        let mut out = Vec::new();
        if kind == NO_EFFECT {
            ctx.state.avatar_effects.stop_using_all(true, true, &mut out);
        } else {
            ctx.state.avatar_effects.use_effect(kind, &mut out);
        }
        send(ctx, out);
        self.open(ctx);
    }

    fn create(&mut self, ctx: &Ctx) {
        if flag(ctx, "memenu.effects.widget.disabled") {
            return;
        }
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let bottom = ctx.state.screen.height as i32;
        self.widget = Some(EffectsWidget::new(&boot.content.ui.effects, ctx.state.hud.toolbar_right, bottom));
    }
}

impl Module<Client> for Effects {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if let Err(e) = self.handle(ctx, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomEntered { .. } => self.create(ctx),
            Event::RoomLeft => {
                self.widget = None;
                let mut out = Vec::new();
                ctx.state.avatar_effects.stop_using_all(true, false, &mut out);
                send(ctx, out);
            }
            Event::RequestEffects => self.open(ctx),
            Event::SelectAvatarEffect(kind) => self.choose(ctx, kind),
            _ => {}
        }
        let Some(widget) = self.widget.as_mut().filter(|w| w.window.visible) else { return };
        match *event {
            Event::Hover { x, y } => widget.hover(&ctx.state.avatar_effects, x as i32, y as i32),
            Event::Wheel { steps, x, y } if widget.window.contains(x as i32, y as i32) => {
                widget.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
            }
            Event::Click { x, y } => match widget.click(&ctx.state.avatar_effects, x as i32, y as i32) {
                Some(Click::Close) => widget.window.visible = false,
                Some(Click::Select { kind, in_use }) => self.select(ctx, kind, in_use),
                None => {}
            },
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(widget) = self.widget.as_mut().filter(|w| w.window.visible) else { return };
        let now = ctx.time();
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let texts = |key: &str| boot.gamedata.texts.get(key);
        widget.tick(&state.avatar_effects, now, &texts);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut widget.window, &mut state.ui);
    }
}
