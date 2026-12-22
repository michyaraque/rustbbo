use assets::gamedata::Variables;
pub use platform::browser::open;

use crate::host::{Alert, AlertKind, Ctx, Event};

const SITE: &str = "url.prefix";
const EXTERNAL_TITLE: &str = "${catalog.alert.external.link.title}";
const EXTERNAL_DESCRIPTION: &str = "${catalog.alert.external.link.desc}";

pub fn open_page(ctx: &mut Ctx, url: &str) {
    if !url.starts_with("http") {
        return;
    }
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: EXTERNAL_TITLE.into(), summary: EXTERNAL_DESCRIPTION.into() }));
    open(url);
}

pub fn resolve(site: &str, url: &str) -> String {
    if url.is_empty() || url.starts_with("http") {
        return url.to_string();
    }
    let path = url.strip_prefix('/').unwrap_or(url);
    match site.strip_suffix('/').unwrap_or(site) {
        "" => path.to_string(),
        site => format!("{site}/{path}"),
    }
}

pub fn open_link(variables: &Variables, url: &str) {
    let url = resolve(&variables.get(SITE).unwrap_or_default(), url);
    if url.starts_with("http") {
        open(&url);
    }
}

pub fn open_site_page(variables: &Variables, page: &str) {
    open_link(variables, &variables.get(page).unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_addresses_resolve_against_the_site() {
        assert_eq!(resolve("https://site.test/", "/shop"), "https://site.test/shop");
        assert_eq!(resolve("https://site.test", "shop"), "https://site.test/shop");
        assert_eq!(resolve("https://site.test", "https://other.test/a"), "https://other.test/a");
        assert_eq!(resolve("https://site.test", ""), "");
    }
}
