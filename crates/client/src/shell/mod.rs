mod alt_code;
mod app;
mod attempts;
#[cfg(not(target_family = "wasm"))]
pub mod folders;
mod gpu;
pub mod help;
mod keys;
#[cfg(not(target_family = "wasm"))]
mod native;
mod recovery;
mod reopening;
mod rhythm;
mod stages;
#[cfg(target_family = "wasm")]
mod web;
#[cfg(all(unix, not(target_os = "macos")))]
mod windowing;

pub use self::app::relaunch;
#[cfg(not(target_family = "wasm"))]
pub use self::native::run;
#[cfg(target_family = "wasm")]
pub use self::web::{run, set_stats};

#[cfg(not(target_family = "wasm"))]
use self::native as host;
#[cfg(target_family = "wasm")]
use self::web as host;

pub const PRODUCT: &str = "Rustbbo";

fn window_title(hotel: Option<&str>, name: Option<&str>) -> String {
    let code = hotel.map(|h| crate::modules::client_login::hotel::code(h).to_uppercase());
    match (code, name) {
        (Some(code), Some(name)) => format!("{PRODUCT} {code} | {name}"),
        (Some(code), None) => format!("{PRODUCT} {code}"),
        (None, _) => PRODUCT.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pacing {
    #[cfg_attr(target_family = "wasm", expect(dead_code, reason = "a page is paced by the display"))]
    Clock,
    Display,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_names_the_hotel_and_then_the_user() {
        assert_eq!(window_title(None, None), "Rustbbo");
        assert_eq!(window_title(Some("es"), None), "Rustbbo ES");
        assert_eq!(window_title(Some("com"), Some("Alma")), "Rustbbo COM | Alma");
        assert_eq!(window_title(Some("com.br"), Some("Nico")), "Rustbbo BR | Nico");
    }
}
