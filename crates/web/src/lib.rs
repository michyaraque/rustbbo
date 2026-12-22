#![forbid(unsafe_code)]
#![cfg(target_family = "wasm")]

mod console;

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    console::install();
    client::shell::run();
}
