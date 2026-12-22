use proto::messages::games::GameMode;
use render::Quad;

use super::{MARGIN, Pane, is_cooperative};
use crate::content::localization::Params;
use crate::host::{Frame, State};
use crate::modules::game_snowwar::Match;
use crate::modules::game_snowwar::pictures::caption;
use crate::modules::game_wired::variable_fx::boss_bar::{BossBar, Health};

const SCORES_VIEW: &str = "snowwar_team_scores";
const WAVES_VIEW: &str = "snowwar_pve_status";

struct Waves {
    pane: Pane,
    bar: BossBar,
    health: Option<Health>,
    wave: Option<i32>,
    enemies: Option<i32>,
}

pub struct Status {
    scores: Option<Pane>,
    shown_scores: [Option<i32>; 2],
    waves: Option<Waves>,
}

impl Status {
    pub fn open(state: &mut State, mode: GameMode) -> Option<Self> {
        let scores = if mode == GameMode::Teams { Some(Pane::open(state, SCORES_VIEW)?) } else { None };
        let waves = if is_cooperative(mode) {
            let pane = Pane::open(state, WAVES_VIEW)?;
            Some(Waves { pane, bar: BossBar::default(), health: None, wave: None, enemies: None })
        } else {
            None
        };
        Some(Self { scores, shown_scores: [None; 2], waves })
    }

    pub fn close(&mut self, state: &mut State) {
        if let Some(waves) = self.waves.as_mut() {
            waves.bar.clear(state);
        }
    }

    pub fn update(&mut self, state: &State, playing: &Match) {
        let stage = playing.game.stage();
        if let (Some(pane), [blue, red, ..]) = (self.scores.as_mut(), stage.team_scores()) {
            for (index, (name, score)) in [("score_blue", *blue), ("score_red", *red)].into_iter().enumerate() {
                if self.shown_scores[index].replace(score) != Some(score) {
                    caption(&mut pane.window.root, name, &score.to_string());
                    pane.is_unsettled = true;
                }
            }
        }
        let Some(waves) = self.waves.as_mut() else { return };
        let snowman = stage.snowman();
        waves.health = snowman.map(|snowman| Health { points: snowman.hit_points, maximum: snowman.maximum_hit_points });
        let Some(snowman) = snowman else { return };
        let text = |key: &str| state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_default();
        if waves.wave.replace(snowman.current_wave) != Some(snowman.current_wave) {
            let label = text("snowwar.pve.wave")
                .fill_param("current", &snowman.current_wave.to_string())
                .fill_param("total", &snowman.total_waves.to_string());
            caption(&mut waves.pane.window.root, "pve_wave", &label);
            waves.pane.is_unsettled = true;
        }
        if waves.enemies.replace(snowman.enemies_remaining) != Some(snowman.enemies_remaining) {
            let label = text("snowwar.pve.enemies").fill_param("count", &snowman.enemies_remaining.to_string());
            caption(&mut waves.pane.window.root, "pve_enemies", &label);
            waves.pane.is_unsettled = true;
        }
    }

    pub fn draw(&mut self, state: &mut State, desktop: (i32, i32), now_ms: f64, frame: &mut Frame) {
        if let Some(pane) = self.scores.as_mut() {
            pane.at(desktop.0 - pane.size().0 - MARGIN, MARGIN);
            pane.draw(state, frame, &[]);
        }
        let Some(waves) = self.waves.as_mut() else { return };
        let left = desktop.0 - waves.pane.size().0 - MARGIN;
        let mut top = MARGIN;
        if let Some(health) = waves.health {
            waves.bar.show(state, health, now_ms);
            if let Some(image) = waves.bar.image(state, now_ms) {
                let (width, height) = (i32::from(image.w), i32::from(image.h));
                let x = (desktop.0 - width).div_euclid(2);
                frame.overlay.quads.push(Quad::sprite(image, x as f32, MARGIN as f32, false));
                if x + width > left {
                    top = MARGIN + height + MARGIN;
                }
            }
        }
        waves.pane.at(left, top);
        waves.pane.draw(state, frame, &[]);
    }
}
