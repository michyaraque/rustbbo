use std::path::Path;

const NEW_TAB: &str = "_blank";
const ISOLATED: &str = "noopener,noreferrer";

pub(crate) fn open(url: &str) {
    let opened = web_sys::window().map(|window| window.open_with_url_and_target_and_features(url, NEW_TAB, ISOLATED));
    if let Some(Err(e)) = opened {
        log::warn!("could not open {url}: {}", super::reason(&e));
    }
}

pub(crate) fn show_folder(_: &Path) {}
