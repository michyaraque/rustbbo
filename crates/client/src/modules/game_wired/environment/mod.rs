#[cfg(test)]
mod tests;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{WiredClickUserResponse, parse_wired_environment};
use proto::wire::Reader;

use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event};

#[derive(Default)]
pub struct WiredEnvironment;

impl ModuleDef<Client> for WiredEnvironment {
    const MANIFEST: Manifest = Manifest::new("game_wired_environment")
        .describe("Room wired environment: click user wired and wired achievements")
        .autoload(45)
        .packets(&["WiredEnvironment", "WiredClickUserResponse"]);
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
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomLeft => {
                ctx.state.wired_environment.has_click_user_wired = false;
                ctx.state.wired_environment.ui_inputs.clear();
            }
            Event::RoomSessionStarted { .. } => ctx.state.wired_environment.has_click_user_wired = false,
            Event::Selected(Some(Target::Unit(index))) if ctx.state.wired_environment.has_click_user_wired => {
                ctx.send("WiredClickUser", |w| {
                    w.int(index);
                });
            }
            _ => {}
        }
    }
}
