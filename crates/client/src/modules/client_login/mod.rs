pub mod addresses;
mod boot;
pub mod deeplink;
pub mod hotel;
pub mod identity;
mod release;

use std::sync::Arc;

use framework::{Manifest, Module, ModuleDef};
use platform::notice::{Failure, failed};
use platform::socket::Endpoint;
use proto::session::Credentials;

use self::release::Fit;
use crate::host::{Boot, Client, Ctx, Event, NetCommand, Settings};

pub const TICKET_VARIABLE: &str = "OC_TICKET";
pub const FINGERPRINT_VARIABLE: &str = "OC_FINGERPRINT";
pub const HOTEL_ARGUMENT: &str = "--hotel";

const CLIENT_URL: &str = "flash.client.url";
const INIT_STEPS: usize = 4;
const CONNECTING: &str = "Connecting to game";

#[derive(Default)]
pub struct Login {
    pending: Option<boot::Booting>,
    hotel: String,
    ticket: String,
    is_at_the_door: bool,
}

impl ModuleDef<Client> for Login {
    const MANIFEST: Manifest = Manifest::new("client_login")
        .describe("Resolves the hotel, loads the protocol and gamedata, and connects")
        .autoload(10)
        .fixed()
        .later(&["game_navigator", "game_room", "game_chat"]);
}

fn plays_on_the_hotel(settings: &Settings, ticket: &str) -> bool {
    !settings.demo && !ticket.is_empty()
}

impl Login {
    fn begin(&mut self, ctx: &mut Ctx) {
        ctx.state.net.hotel = Some(self.hotel.clone());
        let settings = ctx.state.settings.clone();
        log::info!("hotel {}: loading protocol and gamedata", self.hotel);
        self.pending = Some(boot::start(
            ctx.state.assets.http.clone(),
            boot::Wanted {
                hotel: self.hotel.clone(),
                gamedata_copy: settings.gamedata,
                client_assets: settings.client_assets,
                overrides: settings.variables,
                views: ctx.state.views.library(),
                connection: if settings.demo { boot::Connection::Demo } else { boot::Connection::Hotel },
            },
        ));
        ctx.state.loading.begin(boot::STEPS.len() + INIT_STEPS);
    }

    fn knock(&mut self, ctx: &mut Ctx) {
        if !self.is_at_the_door {
            return;
        }
        let state = &mut *ctx.state;
        if !plays_on_the_hotel(&state.settings, &self.ticket) || state.updates.admits_login(&self.hotel, &self.ticket) {
            self.is_at_the_door = false;
            self.connect(ctx);
        }
    }

    fn connect(&self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else {
            return;
        };
        let local = ctx.state.local_server.clone();
        if local.is_none() && !plays_on_the_hotel(&ctx.state.settings, &self.ticket) {
            return;
        }
        let identity = crate::modules::client_login::identity::load(ctx.state.settings.cache_dir.as_deref());
        let Some(url) = local.clone().or_else(|| boot.addresses.game(&self.hotel)) else {
            return failed(Failure::Connection, "the configuration has no game address for the hotel");
        };
        let endpoint = Endpoint {
            url,
            subprotocol: boot.protocol.subprotocol.clone(),
            origin: if local.is_none() { boot.addresses.site(&self.hotel) } else { None },
        };
        let credentials = Credentials {
            ticket: self.ticket.clone(),
            machine_id: identity.machine_id,
            fingerprint: ctx.state.settings.fingerprint.clone().unwrap_or(identity.fingerprint),
            client_url: boot.gamedata.variables.get(CLIENT_URL).unwrap_or_default(),
            variables_url: boot.addresses.external_variables(&self.hotel, &boot.gamedata).unwrap_or_default(),
        };
        ctx.state.loading.step(CONNECTING.into());
        ctx.state.net.commands.push(NetCommand::Connect { endpoint, protocol: boot.protocol, credentials });
    }
}

impl Module<Client> for Login {
    fn load(&mut self, ctx: &mut Ctx) {
        let settings = ctx.state.settings.clone();
        let parsed = settings.ticket.as_deref().and_then(hotel::parse_ticket);
        if settings.ticket.is_some() && parsed.is_none() {
            log::warn!("ticket format not recognised: it is sent as is and the hotel comes from --hotel");
        }
        self.hotel = parsed.as_ref().and_then(|t| t.hotel.clone()).or(settings.hotel).unwrap_or_else(|| "com".into());
        self.ticket = parsed.map(|t| t.sso).or(settings.ticket).unwrap_or_default();
        if self.ticket.is_empty() && (!settings.demo || settings.ask_ticket) {
            ctx.emit(Event::TicketRequired);
            return;
        }
        self.begin(ctx);
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if let Some(booting) = self.pending.as_ref() {
            for progress in booting.progress.try_iter() {
                match progress {
                    boot::Progress::Step(file) => ctx.state.loading.step(format!("Downloading {file}")),
                    boot::Progress::Fonts(fonts) => {
                        for (face, font) in fonts {
                            ctx.state.text.add_font(face, font);
                        }
                    }
                }
            }
        }
        self.knock(ctx);
        let Some(Ok(result)) = self.pending.as_ref().map(|b| b.result.try_recv()) else {
            return;
        };
        self.pending = None;
        match result {
            Ok(booted) => {
                let mut protocol = booted.protocol;
                if ctx.state.settings.demo {
                    protocol.key = String::new();
                }
                for include in &booted.content.includes {
                    match crate::engine::assets::decode_parts(include.name, &include.json, include.png.clone()) {
                        Ok(decoded) => ctx.state.assets.keep(include.name, decoded),
                        Err(e) => log::warn!("{}: {e}", include.name),
                    }
                }
                ctx.state.net.is_outdated = booted.fit == Fit::Older;
                let (addresses, gamedata, content) = (booted.addresses, booted.gamedata, booted.content);
                ctx.state.boot = Some(Boot { protocol: Arc::new(protocol), addresses, gamedata, content });
                self.is_at_the_door = true;
                self.knock(ctx);
            }
            Err(e) => failed(Failure::Loading, &format!("boot failed: {e}")),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::LocalServer { url } => {
                ctx.state.local_server = Some(url.clone());
                self.connect(ctx);
            }
            Event::TicketEntered { environment, ticket } if self.pending.is_none() && ctx.state.boot.is_none() => {
                self.hotel = hotel::hotel_for_environment(environment);
                self.ticket = ticket.clone();
                self.begin(ctx);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_demo_never_reaches_the_hotel_even_with_a_ticket() {
        let demo = Settings { demo: true, ask_ticket: true, ..Settings::default() };
        assert!(!plays_on_the_hotel(&demo, "00000000-1111-2222-3333-444444444444-1.V4"));
        assert!(!plays_on_the_hotel(&Settings::default(), ""));
        assert!(plays_on_the_hotel(&Settings::default(), "00000000-1111-2222-3333-444444444444-1.V4"));
    }
}
