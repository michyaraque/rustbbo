mod achievements;
mod badges;
mod catalog;
mod groups;
mod messenger;
mod music;
mod navigator;
mod notices;
mod path;
mod pets;
mod quests;
mod room;
mod room_settings;
mod server;
mod special;
mod stock;
#[cfg(test)]
mod tests;
mod trading;
mod wired;

use framework::{Manifest, Module, ModuleDef};

use crate::host::{Client, Ctx, Event};

#[derive(Default)]
pub struct Demo {
    started: bool,
}

impl ModuleDef<Client> for Demo {
    const MANIFEST: Manifest = Manifest::new("client_demo").describe("Offline demo hotel on localhost").autoload(5);
}

impl Module<Client> for Demo {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if self.started || !ctx.state.settings.demo {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else {
            return;
        };
        self.started = true;
        let furnidata = &boot.gamedata.furnidata;
        let trading = trading::DemoTrading::new(furnidata);
        match server::spawn(boot.protocol.clone(), room::DemoRoom::new(furnidata), catalog::DemoCatalog::new(furnidata), trading) {
            Ok(url) => {
                log::info!("demo hotel listening on {url}");
                ctx.emit(Event::LocalServer { url });
            }
            Err(e) => log::error!("demo hotel: {e}"),
        }
    }
}
