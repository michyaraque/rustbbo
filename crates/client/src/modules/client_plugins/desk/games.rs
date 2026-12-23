use plugins::api::{SnowWarHost, SnowWarMatch, SnowWarStage};

use super::Desk;
use crate::host::State;
use crate::modules::game_snowwar::Phase;

fn stage_of(phase: Phase) -> Option<SnowWarStage> {
    Some(match phase {
        Phase::Inactive => return None,
        Phase::GameStarting => SnowWarStage::Gathering,
        Phase::StageLoading | Phase::Rejoining => SnowWarStage::Loading,
        Phase::StageStarting => SnowWarStage::Countdown,
        Phase::StageRunning => SnowWarStage::Playing,
        Phase::StageEnding => SnowWarStage::Ending,
        Phase::GameOver => SnowWarStage::Over,
    })
}

pub fn snow_war_of(state: &State) -> Option<SnowWarMatch> {
    let game = &state.snow_war;
    Some(SnowWarMatch { stage: stage_of(game.phase)?, in_arena: game.is_in_arena() })
}

impl SnowWarHost for Desk<'_, '_> {
    fn current(&mut self) -> Option<SnowWarMatch> {
        snow_war_of(self.ctx.state)
    }

    fn open(&mut self) {
        if self.ctx.state.snow_war.is_idle() {
            self.ctx.state.snow_war.open_from_toolbar(self.ctx.bus);
        }
    }

    fn leave(&mut self) {
        if self.ctx.state.snow_war.is_in_arena() {
            self.ctx.state.snow_war.exit_match(self.ctx.bus);
        }
    }
}
