use std::process::Command;

use crate::host::{Alert, AlertKind, Ctx, Event};

const EXTERNAL_TITLE: &str = "${catalog.alert.external.link.title}";
const EXTERNAL_DESCRIPTION: &str = "${catalog.alert.external.link.desc}";

pub fn open_page(ctx: &mut Ctx, url: &str) {
    if !url.starts_with("http") {
        return;
    }
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: EXTERNAL_TITLE.into(), summary: EXTERNAL_DESCRIPTION.into() }));
    open(url);
}

pub fn open(url: &str) {
    #[cfg(windows)]
    let mut command = {
        let mut c = Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    if let Err(e) = command.spawn() {
        log::warn!("could not open {url}: {e}");
    }
}
