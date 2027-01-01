mod account;
mod achievements;
mod avatar_actions;
mod badges;
mod builders_club;
mod camera;
mod campaigns;
mod catalog;
mod catalog_cases;
mod catalog_clothing;
mod catalog_widgets;
mod chests;
mod cinematics;
mod clothing;
mod club;
mod collectibles;
mod crowd;
mod earnings;
mod effects;
mod floor_plan;
mod forums;
mod furni_activities;
mod furni_by_room;
mod furni_dialogs;
mod garden;
mod glowing;
mod group_invitations;
mod group_manage;
mod groups;
mod habbicons;
mod help;
mod lamps;
mod landing;
mod landing_promos;
mod leaderboard;
mod marketplace;
mod messenger;
mod moderation;
mod music;
mod names;
mod navigator;
mod newcomers;
mod notices;
mod pets;
pub mod picnic;
mod posed;
mod presents;
mod profiles;
mod progression;
mod quests;
mod rollers;
mod raffle;
mod recycler;
pub mod rehearsal;
mod room;
mod room_ads;
mod room_owner;
mod room_selectors;
mod wired_groups;
mod room_settings;
mod room_widgets;
mod server;
mod showcase;
mod signals;
mod snowstorm;
mod special;
mod stickies;
mod stock;
mod talents;
#[cfg(test)]
mod tests;
mod token_trading;
mod trading;
mod thumbnails;
mod variable_fx;
mod variable_leaderboard;
mod wired;
mod wired_classes;
mod wired_context_menu;
mod wired_link;
mod wired_contracts;
mod wired_menu;
mod wired_sources;
mod wired_trade;
mod wired_variable_fx;

use std::sync::Arc;

use framework::{Manifest, Module, ModuleDef};

use crate::host::{Client, Ctx, Event, Stage};

const STACK_LAYERS: &str = "demo.stack.layers";
#[derive(Default)]
pub struct Demo {
    started: bool,
    cues: rehearsal::Cues,
}

impl ModuleDef<Client> for Demo {
    const MANIFEST: Manifest = Manifest::new("client_demo").describe("Offline demo hotel on localhost").autoload(5);
}

impl Module<Client> for Demo {
    fn load(&mut self, ctx: &mut Ctx) {
        if !ctx.state.settings.demo {
            return;
        }
        match habbicons::serve_assets(ctx.state.assets.http.clone(), ctx.state.settings.client_assets.clone()) {
            Ok(variables) => ctx.state.settings.variables.extend(variables),
            Err(e) => log::error!("demo habbicons: {e}"),
        }
        match camera::serve() {
            Ok(variables) => ctx.state.settings.variables.extend(variables),
            Err(e) => log::error!("demo photos: {e}"),
        }
        match thumbnails::serve() {
            Ok(variables) => ctx.state.settings.variables.extend(variables),
            Err(e) => log::error!("demo thumbnails: {e}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if !ctx.state.settings.demo {
            return;
        }
        if let Event::Rehearse(line) = event {
            return self.cues.push(line);
        }
        let Event::ClientLink(link) = event else { return };
        if let Some(request) = help::linked(link) {
            ctx.emit(Event::Help(request));
        } else if let Some(join) = snowstorm::linked(link) {
            ctx.post(&join);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        while let Some(refusal) = self.cues.refused() {
            ctx.emit(Event::NotRehearsed(refusal));
        }
        if self.started || !ctx.state.settings.demo {
            return;
        }
        if let Some(gamedata) = ctx.state.boot.as_mut().and_then(|boot| Arc::get_mut(&mut boot.gamedata)) {
            newcomers::write_texts(&gamedata.variables, &mut gamedata.texts);
        }
        let Some(boot) = ctx.state.boot.clone() else {
            return;
        };
        self.started = true;
        let furnidata = &boot.gamedata.furnidata;
        let trading = trading::DemoTrading::new(furnidata);
        let marketplace = marketplace::DemoMarketplace::new(furnidata);
        let layers = boot.gamedata.variables.get(STACK_LAYERS).and_then(|v| v.parse().ok()).unwrap_or(1);
        let overlays = boot.gamedata.variables.get(room::OVERLAYS).is_some_and(|v| v == "true");
        let wired_ui = boot.gamedata.variables.get(room::WIRED_UI).unwrap_or_default();
        let wired_ui_config = boot.gamedata.variables.get(room::WIRED_UI_CONFIG).unwrap_or_default();
        let mut room =
            room::DemoRoom::new(furnidata).with_overlays(overlays).stacked(layers).with_wired_ui(&wired_ui).with_wired_ui_config(&wired_ui_config);
        if let Some(total) = boot.gamedata.variables.get(stock::TOTAL).and_then(|v| v.parse().ok()) {
            stock::crowd(furnidata, &mut room.stock, total);
        }
        let gifts = boot.gamedata.variables.get(presents::GIFTS).is_some_and(|v| v == "true");
        room = room.with_presents(furnidata, if gifts { presents::Collection::Complete } else { presents::Collection::Sample });
        room = room.with_furni_dialogs(furnidata, &boot.gamedata.variables.get(furni_dialogs::DIALOGS).unwrap_or_default());
        room = room.with_furni_activities(furnidata, &boot.gamedata.variables.get(furni_activities::ACTIVITIES).unwrap_or_default());
        if boot.gamedata.variables.get(signals::SIGNALS).is_some_and(|v| v == "true") {
            room = room.with_signals(furnidata);
        }
        if boot.gamedata.variables.get(garden::PETS).is_some_and(|v| v == "true") {
            room = room.with_garden(furnidata);
        }
        if boot.gamedata.variables.get(music::MUSIC).is_some_and(|v| v == "true") {
            room = room.with_music(furnidata);
        }
        room = room.with_showcase(furnidata, &boot.gamedata.variables.get(showcase::SHOWCASE).unwrap_or_default());
        let count = |name| boot.gamedata.variables.get(name).and_then(|v| v.parse().ok()).unwrap_or(0);
        room = room.with_crowd(furnidata, count(crowd::CROWD), count(crowd::PILE)).with_glow(furnidata, count(glowing::GLOW));
        if boot.gamedata.variables.get(picnic::SHOW).is_some() {
            room = room.with_picnic(furnidata);
        }
        if boot.gamedata.variables.get(crowd::QUIET).is_some_and(|v| v == "true") {
            room = room.quieted(furnidata);
        }
        if boot.gamedata.variables.get(crowd::EMPTY).is_some_and(|v| v == "true") {
            room = room.emptied();
        }
        if boot.gamedata.variables.get(lamps::LAMPS).is_some_and(|v| v == "true") {
            room = room.with_lamps(furnidata, boot.gamedata.variables.get(lamps::DIMMED).as_deref());
        }
        if ctx.state.settings.stage == Stage::WithoutInterface {
            room = room.posed(furnidata);
        }
        lamps::choose(&boot.gamedata.variables, &mut ctx.state.options.display);
        room.badges = count(badges::TOTAL);
        room.shop_silence = count(catalog::SILENCE);
        room.moderator = boot.gamedata.variables.get(moderation::MODERATOR).is_some_and(|v| v == "true");
        room.spectator = boot.gamedata.variables.get(room_widgets::SPECTATOR).is_some_and(|v| v == "true");
        room.doorbell = boot.gamedata.variables.get(room::DOORBELL).is_some_and(|v| v == "true");
        let landing = landing::DemoLanding {
            refusal: boot.gamedata.variables.get(landing::REFUSAL).and_then(|reason| reason.parse().ok()),
            stay_in_hotel_view: boot.gamedata.variables.get(landing::HOTEL_VIEW).is_some_and(|v| v == "true"),
            newcomers: newcomers::DemoNewcomers::new(&boot.gamedata.variables),
        };
        let try_page = boot.gamedata.variables.get(builders_club::TRY_PAGE).unwrap_or_default();
        let mut catalog = catalog::DemoCatalog::new(furnidata, &try_page);
        catalog.club = club::DemoClub::new(furnidata, &boot.gamedata.variables.get(club::STATUS).unwrap_or_default());
        match server::spawn(boot.protocol.clone(), room, catalog, trading, marketplace, landing, (self.cues.clone(), boot.gamedata.clone())) {
            Ok(url) => {
                log::info!("demo hotel listening on {url}");
                ctx.emit(Event::LocalServer { url });
            }
            Err(e) => log::error!("demo hotel: {e}"),
        }
    }
}
