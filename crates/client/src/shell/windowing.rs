use std::ffi::{OsStr, OsString};
use std::os::unix::net::UnixStream;

use platform::task;
use render::{Hardware, instance_request};

use super::attempts::Attempts;
use super::stages::{MODERN_CARDS, OPENGL_CARDS, Stage, X11_WINDOW};
use crate::engine::options::GraphicsApi;

const SOCKETS: &str = "/tmp/.X11-unix/X";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Windowing {
    Session,
    X11,
}

fn local_display(display: &OsStr) -> Option<u32> {
    let (host, screen) = display.to_str()?.rsplit_once(':')?;
    let number = screen.split('.').next()?.parse().ok()?;
    matches!(host, "" | "unix").then_some(number)
}

fn offers_x11() -> bool {
    let display = std::env::var_os("DISPLAY").as_deref().and_then(local_display);
    display.is_some_and(|number| UnixStream::connect(format!("{SOCKETS}{number}")).is_ok())
        && xkbcommon_dl::x11::xkbcommon_x11_option().is_some()
}

fn is_wayland() -> bool {
    ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"].into_iter().filter_map(std::env::var_os).any(|name: OsString| !name.is_empty())
}

fn has_card(stage: &Stage, attempts: &mut Attempts) -> bool {
    if attempts.avoids(stage.name) {
        return false;
    }
    attempts.begin(stage, "");
    let instance = wgpu::Instance::new(instance_request(stage.backends));
    let found = task::block_on(instance.enumerate_adapters(stage.backends));
    attempts.end();
    found.iter().any(|adapter| Hardware::of(&adapter.get_info()) == Hardware::Card)
}

fn needs_opengl(api: GraphicsApi, attempts: &mut Attempts) -> bool {
    match (api, attempts.worked()) {
        (GraphicsApi::OpenGl, _) | (GraphicsApi::Automatic, Some(wgpu::Backend::Gl)) => true,
        (GraphicsApi::Automatic, None) => !has_card(&MODERN_CARDS, attempts) && has_card(&OPENGL_CARDS, attempts),
        _ => false,
    }
}

// wgpu-hal 31.0.1 only accepts EGL configurations with pbuffers and Mesa offers none on Wayland (gfx-rs/wgpu#11459), so OpenGL gets an X11 window there.
pub fn choose(api: GraphicsApi, attempts: &mut Attempts) -> Windowing {
    if !is_wayland() || attempts.avoids(X11_WINDOW.name) || !offers_x11() || !needs_opengl(api, attempts) {
        return Windowing::Session;
    }
    log::info!("graphics: OpenGL draws in an X11 window");
    attempts.begin(&X11_WINDOW, "");
    Windowing::X11
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_display_of_this_computer_is_tried() {
        assert_eq!(local_display(OsStr::new(":0")), Some(0));
        assert_eq!(local_display(OsStr::new("unix:12.1")), Some(12));
        assert_eq!(local_display(OsStr::new("far.test:10.0")), None);
        assert_eq!(local_display(OsStr::new("")), None);
    }
}
