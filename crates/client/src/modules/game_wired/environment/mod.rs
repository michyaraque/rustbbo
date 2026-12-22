#[cfg(test)]
mod tests;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{WiredClickSettings, WiredClickUserResponse, parse_wired_environment};
use proto::wire::Reader;

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event};
use crate::session::notification::{Notification, NotificationId, NotificationStyle};
use crate::wired::clicks::{Notice, Permission};

const SETTINGS_CHANGED: &str = "${notification.click_settings}";
const SETTINGS_IGNORED: &str = "${notification.click_settings_ignored} ${notification.click_settings}";

#[derive(Default)]
pub struct WiredEnvironment;

impl ModuleDef<Client> for WiredEnvironment {
    const MANIFEST: Manifest = Manifest::new("game_wired_environment")
        .describe("Room wired environment: click user wired, click settings and wired achievements")
        .autoload(45)
        .packets(&["WiredEnvironment", "WiredClickUserResponse", "WiredClickSettings"]);
}

fn notification(notice: Notice) -> Notification {
    let text = if notice == Notice::Ignored { SETTINGS_IGNORED } else { SETTINGS_CHANGED };
    let notification = Notification::new(text, NotificationStyle::Wired);
    if notice == Notice::Switchable { notification.id(NotificationId::WiredClickSettings).stays().toggles() } else { notification }
}

fn dismiss(ctx: &mut Ctx) {
    ctx.emit(Event::DismissNotification(NotificationId::WiredClickSettings));
}

fn receive_clicks(ctx: &mut Ctx, settings: WiredClickSettings) {
    let permission = if ctx.state.wired_write() { Permission::Write } else { Permission::None };
    let now = ctx.time() * 1000.0;
    let reaction = ctx.state.wired_clicks.receive(settings, permission, now);
    if reaction.dismiss {
        dismiss(ctx);
    }
    if let Some(notice) = reaction.notice {
        ctx.emit(Event::Notify(notification(notice)));
    }
}

fn leave_room(ctx: &mut Ctx) {
    ctx.state.wired_environment.has_click_user_wired = false;
    ctx.state.wired_clicks.leave_room();
    dismiss(ctx);
}

impl Module<Client> for WiredEnvironment {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "WiredEnvironment" => {
                let Ok(environment) = parse_wired_environment(r) else { return };
                let warn = environment.safety_warning;
                ctx.state.wired_environment = environment;
                ctx.emit(Event::WiredAchievementsUpdated);
                if warn {
                    ctx.emit(Event::WiredSafetyWarning);
                }
            }
            "WiredClickUserResponse" => {
                let Ok(response) = WiredClickUserResponse::parse(r) else { return };
                ctx.emit(Event::WiredUserClickHandled(response));
            }
            "WiredClickSettings" => {
                let Ok(settings) = WiredClickSettings::parse(r) else { return };
                receive_clicks(ctx, settings);
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time() * 1000.0;
        if ctx.state.wired_clicks.hides(now) {
            dismiss(ctx);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomLeft => {
                leave_room(ctx);
                ctx.state.wired_environment.ui_inputs.clear();
            }
            Event::RoomSessionStarted { .. } => leave_room(ctx),
            Event::NotificationToggled { id: NotificationId::WiredClickSettings, stopped } => ctx.state.wired_clicks.ignore(stopped),
            Event::Selected(Some(Target::Unit(index))) if ctx.state.wired_environment.has_click_user_wired => {
                ctx.send("WiredClickUser", |w| {
                    w.int(index);
                });
            }
            _ => {}
        }
    }
}
