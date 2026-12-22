use crate::exchange::Failure;

const STATE: &str = "state";

fn state(failure: Failure) -> &'static str {
    match failure {
        Failure::Connection => "not-connected",
        Failure::Graphics => "no-graphics",
        Failure::Loading => "not-loaded",
    }
}

pub fn failed(failure: Failure, reason: &str) {
    log::error!("{failure:?}: {reason}");
    if let Some(body) = web_sys::window().and_then(|window| window.document()).and_then(|document| document.body()) {
        let _ = body.dataset().set(STATE, state(failure));
    }
}
