use avatar::figure::parse_figure;

use super::{MARGIN, Pane};
use crate::host::{Frame, State};
use crate::modules::game_snowwar::pictures::{caption, picture, show};
use crate::modules::game_snowwar::slots::{Image, Slots};

const VIEW: &str = "snowwar_own_stats";
const FACE: &str = "user_image";
const FLASH: &str = "backgroundFlashImage";
const FLASH_FRAME_MS: f64 = 50.0;
const FLASH_START_MS: f64 = 1.0;
const GAINED: [&str; 4] = ["ui_me_plus_1", "ui_me_plus_2", "ui_me_plus_3", "ui_me_plus_4"];
const LOST: [&str; 4] = ["ui_me_minus_1", "ui_me_minus_2", "ui_me_minus_3", "ui_me_minus_4"];
const ENERGY: [&str; 6] = ["ui_me_health_0", "ui_me_health_1", "ui_me_health_2", "ui_me_health_3", "ui_me_health_4", "ui_me_health_5"];
const FULL_ENERGY: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flash {
    Gained,
    Lost,
}

pub struct OwnStats {
    pane: Pane,
    face: Slots,
    score: Option<i32>,
    hit_points: i32,
    flash: Option<(Flash, f64)>,
}

impl OwnStats {
    pub fn open(state: &mut State) -> Option<Self> {
        let pane = Pane::open(state, VIEW)?;
        let mut face = Slots::default();
        if let (Some(me), Some(node)) = (&state.me, pane.window.root.find(FACE)) {
            face.add(FACE, (node.rect.w, node.rect.h), Image::Head(parse_figure(&me.figure)));
        }
        Some(Self { pane, face, score: None, hit_points: FULL_ENERGY, flash: None })
    }

    pub fn flash(&mut self, flash: Flash) {
        self.flash = Some((flash, FLASH_START_MS));
    }

    pub fn update(&mut self, score: i32, hit_points: i32) {
        let root = &mut self.pane.window.root;
        if self.score.replace(score) != Some(score) {
            caption(root, "personal_score", &score.to_string());
            self.pane.is_unsettled = true;
        }
        if std::mem::replace(&mut self.hit_points, hit_points) != hit_points {
            picture(&mut self.pane.window.root, "energy_bar", ENERGY[hit_points.clamp(0, FULL_ENERGY) as usize]);
        }
    }

    pub fn advance(&mut self, dt_ms: f64) {
        let Some((flash, elapsed)) = self.flash.as_mut() else { return };
        let frames = if *flash == Flash::Gained { GAINED } else { LOST };
        let frame = frames.get((*elapsed / FLASH_FRAME_MS) as usize);
        *elapsed += dt_ms;
        let root = &mut self.pane.window.root;
        show(root, FLASH, frame.is_some());
        match frame {
            Some(frame) => picture(root, FLASH, frame),
            None => self.flash = None,
        }
    }

    pub fn draw(&mut self, state: &mut State, desktop: (i32, i32), frame: &mut Frame) {
        self.face.update(state);
        self.pane.at(MARGIN, desktop.1 - self.pane.size().1 - MARGIN);
        self.pane.draw(state, frame, &[(FACE, self.face.first())]);
    }
}
