use plugins::api::{NotificationPicture, NotificationsHost};
use plugins::events::EventKind;

use super::{Desk, Wish, short};
use crate::host::{Alert, AlertKind, Event};
use crate::imaging::badge_display::badge_url;
use crate::modules::client_plugins::{images, manager};
use crate::session::notification::{Notification, NotificationIcon, NotificationStyle};

const LONGEST_NOTIFICATION: usize = 500;
const LONGEST_TITLE: usize = 100;
const LONGEST_ALERT: usize = 3_000;

impl Desk<'_, '_> {
    fn notify(&mut self, text: &str, icon: NotificationIcon) {
        self.wishes.push(Wish::Untold(EventKind::Notification));
        let text = short(&self.phrases.say(text), LONGEST_NOTIFICATION);
        self.record_output(&text);
        self.ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::Info).icon(icon).renews()));
    }
}

impl NotificationsHost for Desk<'_, '_> {
    fn show(&mut self, text: &str) {
        self.notify(text, NotificationIcon::Style);
    }

    fn show_with(&mut self, text: &str, picture: NotificationPicture) {
        let icon = match picture {
            NotificationPicture::Image(image) => images::load(&mut self.ctx.state.assets, self.package, image.file())
                .map_or(NotificationIcon::Style, NotificationIcon::Asset),
            NotificationPicture::Face(look) => NotificationIcon::Face(look.figure),
            NotificationPicture::Badge(code) if images::is_badge(&code) => NotificationIcon::Badge(badge_url(&code)),
            NotificationPicture::Badge(_) => NotificationIcon::Style,
        };
        self.notify(text, icon);
    }

    fn alert(&mut self, title: &str, text: &str) {
        let name = manager::name_of(self.ctx.state, &self.package.about);
        let title = short(&self.phrases.say(title), LONGEST_TITLE);
        let title = if title.is_empty() || title == name { name } else { format!("{name}: {title}") };
        let summary = short(&self.phrases.say(text), LONGEST_ALERT);
        self.record_output(&format!("{title}\n{summary}"));
        self.ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title, summary }));
    }
}
