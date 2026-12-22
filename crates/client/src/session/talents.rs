use proto::messages::{GetTalentTrack, TALENT_CITIZENSHIP, TALENT_HELPER};

use crate::host::{Ctx, State};

const CITIZENSHIP_ENABLED: &str = "talent.track.citizenship.enabled";
pub const ENABLED: &str = "talent.track.enabled";

fn flag(state: &State, key: &str) -> bool {
    state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(key))
}

pub fn enabled(state: &State) -> bool {
    flag(state, ENABLED)
}

pub fn citizenship_enabled(state: &State) -> bool {
    flag(state, CITIZENSHIP_ENABLED)
}

pub fn current_track(state: &State) -> &'static str {
    if citizenship_enabled(state) && !state.hotel.citizen { TALENT_CITIZENSHIP } else { TALENT_HELPER }
}

pub fn request_track(ctx: &mut Ctx, track: &str) {
    ctx.post(&GetTalentTrack(track.to_owned()));
}

pub fn open_track(ctx: &mut Ctx, track: &str, source: &str) {
    ctx.send("EventLog", |w| {
        w.str("Talent").str(track).str("talent.open").str(source).int(0);
    });
    request_track(ctx, track);
}
