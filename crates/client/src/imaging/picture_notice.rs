use std::io;

use crate::host::{Ctx, Event};
use crate::session::notification::{Notification, NotificationStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    Photo,
    Screenshot,
}

fn text(picture: Picture, is_saved: bool, hotel: Option<&str>) -> &'static str {
    match (hotel, picture, is_saved) {
        (Some("es"), Picture::Photo, true) => "Foto guardada en tu carpeta de descargas.",
        (Some("es"), Picture::Photo, false) => "No se pudo guardar la foto en tu carpeta de descargas.",
        (Some("es"), Picture::Screenshot, true) => "Captura guardada en tu carpeta de descargas.",
        (Some("es"), Picture::Screenshot, false) => "No se pudo guardar la captura en tu carpeta de descargas.",
        (_, Picture::Photo, true) => "Photo saved to your downloads folder.",
        (_, Picture::Photo, false) => "The photo could not be saved to your downloads folder.",
        (_, Picture::Screenshot, true) => "Screenshot saved to your downloads folder.",
        (_, Picture::Screenshot, false) => "The screenshot could not be saved to your downloads folder.",
    }
}

pub fn tell_saved(ctx: &mut Ctx, picture: Picture, saved: &io::Result<String>) {
    match saved {
        Ok(path) => log::info!("{picture:?} saved to {path}"),
        Err(e) => log::warn!("{picture:?} not saved: {e}"),
    }
    let text = text(picture, saved.is_ok(), ctx.state.net.hotel.as_deref());
    ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::Info)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_and_screenshots_say_whether_they_were_saved_in_the_language_of_the_hotel() {
        assert!(text(Picture::Photo, true, Some("es")).starts_with("Foto guardada"));
        assert!(text(Picture::Screenshot, false, Some("es")).starts_with("No se pudo"));
        assert_eq!(text(Picture::Photo, true, None), text(Picture::Photo, true, Some("de")));
        assert_ne!(text(Picture::Photo, true, None), text(Picture::Photo, false, None));
    }
}
