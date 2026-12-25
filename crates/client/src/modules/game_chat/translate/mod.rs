pub mod engine;
mod texts;

use framework::{Manifest, Module, ModuleDef};

use self::texts::Texts;
use crate::host::{Alert, AlertKind, Client, ConfirmAction, Ctx, Event};
use crate::modules::game_chat::translate::engine::Model;
use crate::session::notification::{Notification, NotificationStyle};

#[derive(Default)]
pub struct ChatTranslate;

impl ModuleDef<Client> for ChatTranslate {
    const MANIFEST: Manifest = Manifest::new("game_chat_translate")
        .deps(&["game_chat"])
        .describe("On-device translation of the room chat, chosen in the settings")
        .autoload(49);
}

fn texts(ctx: &Ctx) -> &'static Texts {
    texts::for_hotel(ctx.state.language_hotel())
}

fn ask_consent(ctx: &mut Ctx) {
    let texts = texts(ctx);
    let pairs: Vec<_> = ctx.state.translation.consent_requests().collect();
    for pair in pairs {
        ctx.emit(Event::Alert(Alert {
            kind: AlertKind::ConfirmThen(ConfirmAction::DownloadTranslation(pair)),
            title: texts.title.to_string(),
            summary: texts.consent(pair),
        }));
    }
}

fn notify(ctx: &mut Ctx) {
    let texts = texts(ctx);
    let notices: Vec<_> = ctx.state.translation.notices().collect();
    for (pair, model) in notices {
        if matches!(model, Model::Ready) && !ctx.state.translation.settings().enabled {
            continue;
        }
        ctx.emit(Event::Notify(Notification::new(texts.model(pair, &model), NotificationStyle::Info)));
    }
}

impl Module<Client> for ChatTranslate {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if ctx.state.boot.is_none() {
            return;
        }
        let state = &mut *ctx.state;
        state.translation.configure(state.settings.cache_dir.as_deref(), state.net.hotel.as_deref());
        state.wear_translation();
        state.translation.pump();
        ask_consent(ctx);
        notify(ctx);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Confirmed(ConfirmAction::DownloadTranslation(pair)) => ctx.state.translation.allow(pair),
            Event::Dismissed(ConfirmAction::DownloadTranslation(pair)) => ctx.state.translation.decline(pair),
            _ => {}
        }
    }
}
