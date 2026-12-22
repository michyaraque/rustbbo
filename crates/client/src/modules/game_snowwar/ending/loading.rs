use ui::layout::Node;

use super::rows::{Rows, Seat};
use super::{arena_preview, hide_scores};
use crate::host::State;
use crate::modules::game_snowwar::pictures::{LOADING, Playing, caption, picture, show};

const ICON: &str = "mainLoadingIcon";

#[derive(Default)]
pub struct LoadingView {
    pub rows: Rows,
    is_filled: bool,
    waiting: Option<Playing>,
}

impl LoadingView {
    pub fn refresh(&mut self, root: &mut Node, state: &mut State, now_ms: f64) {
        let Some(boot) = state.boot.clone() else { return };
        let Some(loading) = state.snow_war.loading.clone() else { return };
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        if !std::mem::replace(&mut self.is_filled, true) {
            caption(root, "endingInformation", &text("snowwar.loading.title"));
            for name in ["buttonsContainer", "statusContainer"] {
                show(root, name, false);
            }
            hide_scores(root);
            show(root, "loadingContainer", true);
            arena_preview(root, loading.arena.field_type);
            caption(root, "arenaName", &loading.arena.localized(|key| boot.gamedata.texts.get(key)));
            let own_user = state.me.as_ref().map_or(-1, |me| me.id);
            for player in &loading.players {
                self.rows.add_loading(root, state, &Seat { player, column: player.team }, player.user_id == own_user, now_ms);
            }
        }
        self.rows.finish_loading(root, &loading.pending_players);
        if loading.is_everyone_ready() && self.waiting.is_none() {
            self.waiting = Some(Playing::new(LOADING, now_ms));
            caption(root, "loadingText", &text("snowwar.loading_arena"));
        }
    }

    pub fn animate(&mut self, root: &mut Node, now_ms: f64) {
        if let Some(frame) = self.waiting.as_mut().and_then(|playing| playing.next(now_ms)) {
            picture(root, ICON, frame);
        }
    }
}
