mod hotels;

use std::sync::Arc;

use assets::gamedata::Gamedata;
use crossbeam_channel::{Receiver, TryRecvError, bounded};
use framework::{Manifest, Module, ModuleDef};
use platform::task;

use crate::host::{Client, Ctx, Event};
use crate::modules::client_login::hotel::gamedata_site;
use crate::session::notification::{Notification, NotificationStyle};

struct Coming {
    hotel: &'static str,
    gamedata: Receiver<Arc<Gamedata>>,
}

struct Chosen {
    hotel: &'static str,
    native: Arc<Gamedata>,
    worded: Arc<Gamedata>,
}

#[derive(Default)]
pub struct Languages {
    coming: Option<Coming>,
    chosen: Option<Chosen>,
}

impl ModuleDef<Client> for Languages {
    const MANIFEST: Manifest = Manifest::new("client_language")
        .describe("Changes the texts and the names of the furni to those of another hotel with :lang")
        .autoload(37);
}

impl Languages {
    fn ask(&mut self, ctx: &Ctx, hotel: &'static str) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let current = boot.gamedata.clone();
        let native = self.chosen.as_ref().map_or_else(|| current.clone(), |chosen| chosen.native.clone());
        let (http, site) = (ctx.state.assets.http.clone(), gamedata_site(&ctx.state.settings.gamedata, hotel));
        let (tx, gamedata) = bounded(1);
        self.coming = Some(Coming { hotel, gamedata });
        task::spawn("language", async move || match current.worded_like(&native.furnidata, &http, &site).await {
            Ok(worded) => drop(tx.send(Arc::new(worded))),
            Err(e) => log::warn!("the texts of {hotel}: {e}"),
        });
    }

    fn arrived(&mut self) -> Option<(&'static str, Arc<Gamedata>)> {
        let coming = self.coming.as_ref()?;
        let arrived = match coming.gamedata.try_recv() {
            Ok(gamedata) => Some((coming.hotel, gamedata)),
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => None,
        };
        self.coming = None;
        arrived
    }

    fn turn(&mut self, ctx: &mut Ctx, hotel: &'static str, worded: Arc<Gamedata>) {
        let Some(boot) = ctx.state.boot.as_mut() else { return };
        let replaced = std::mem::replace(&mut boot.gamedata, worded.clone());
        let native = self.chosen.take().map_or_else(|| replaced.clone(), |chosen| chosen.native);
        task::spawn("language", async move || drop(replaced));
        let texts = worded.clone();
        ctx.state.ui.wording.change(move |key| texts.texts.get(key));
        ctx.state.language = Some(hotel);
        self.chosen = Some(Chosen { hotel, native, worded });
        ctx.emit(Event::FurnidataUpdated);
        ctx.emit(Event::LanguageChanged);
    }

    fn follow_furnidata(&mut self, ctx: &Ctx) {
        let (Some(boot), Some(chosen)) = (ctx.state.boot.as_ref(), self.chosen.as_mut()) else { return };
        if Arc::ptr_eq(&boot.gamedata, &chosen.worded) {
            return;
        }
        chosen.native = boot.gamedata.clone();
        let hotel = chosen.hotel;
        self.ask(ctx, hotel);
    }
}

impl Module<Client> for Languages {
    fn update(&mut self, ctx: &mut Ctx, _: f32) {
        if let Some((hotel, gamedata)) = self.arrived() {
            self.turn(ctx, hotel, gamedata);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::ChangeLanguage(language) => match hotels::hotel_of(language) {
                Some(hotel) => self.ask(ctx, hotel),
                None => ctx.emit(Event::Notify(Notification::new(format!(":lang {}", hotels::known()), NotificationStyle::Info))),
            },
            Event::FurnidataUpdated => self.follow_furnidata(ctx),
            _ => {}
        }
    }
}
