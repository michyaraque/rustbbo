pub mod browser;
pub mod cache;
pub mod clipboard;
pub mod deeplink;
pub mod files;
pub mod folder;
pub mod handed;
pub mod http;
pub mod language;
pub mod local;
pub mod notice;
pub mod program;
pub mod socket;
mod standing;
pub mod storage;
pub mod task;
pub mod update;
pub mod usage;
pub mod vault;
mod vitals;
pub mod watchdog;

use wasm_bindgen::{JsCast, JsValue};

fn reason(error: &JsValue) -> String {
    match error.dyn_ref::<js_sys::Error>() {
        Some(error) => String::from(error.message()),
        None => error.as_string().unwrap_or_else(|| format!("{error:?}")),
    }
}
