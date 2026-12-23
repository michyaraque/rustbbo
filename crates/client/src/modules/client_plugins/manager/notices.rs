use plugin_host::About;

use super::handed::Useless;
use super::shelf::Shelf;
use super::shop::Shop;
use super::{name_of, pages, texts};
use crate::additions::PLUGINS_LINK;
use crate::content::localization::Params;
use crate::host::{Ctx, Event};
use crate::session::notification::{Notification, NotificationStyle};

fn tell(ctx: &mut Ctx, words: impl Into<String>) {
    ctx.emit(Event::Notify(Notification::new(words, NotificationStyle::Info).link(PLUGINS_LINK)));
}

pub fn tell_stopped(ctx: &mut Ctx, about: &About) {
    let words = texts(ctx.state).stopped.fill_param("name", &name_of(ctx.state, about));
    tell(ctx, words);
}

pub fn tell_updated(ctx: &mut Ctx, about: &About) {
    let words = texts(ctx.state).updated.fill_param("name", &name_of(ctx.state, about)).fill_param("version", &about.version);
    tell(ctx, words);
}

pub fn tell_useless(ctx: &mut Ctx, useless: Useless) {
    let texts = texts(ctx.state);
    let words = match useless {
        Useless::Trouble(trouble) => pages::trouble(texts, trouble),
        Useless::Problem(problem) => pages::problem(texts, problem),
    };
    tell(ctx, words);
}

pub fn announce(ctx: &mut Ctx, shelf: &Shelf, shop: &Shop) {
    if shelf.installed().iter().any(|installed| shop.news(installed).is_some()) {
        tell(ctx, texts(ctx.state).found_updates);
    }
}
