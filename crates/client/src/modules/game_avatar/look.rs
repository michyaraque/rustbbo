use std::sync::Arc;

use avatar::compose::{Composed, Composer, Expression, Pose, Scale};
use avatar::figure::{FigureEntry, SetGender};
use avatar::memory::MemoryKey;
use render::{Garment, TexRect};

use super::render::Painting;
use crate::imaging::portrait::StoreSource;
use crate::imaging::tailor::Tailor;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartImage {
    pub garment: Garment,
    pub tex: TexRect,
    pub x: i32,
    pub y: i32,
    pub mirrored: bool,
    pub tint: u32,
    pub alpha: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectImage {
    pub tex: TexRect,
    pub x: i32,
    pub y: i32,
    pub static_y: bool,
    pub depth: f64,
    pub additive: bool,
    pub is_halved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Progress {
    #[default]
    Unseen,
    Waiting {
        arrivals: u64,
    },
    Settled {
        epoch: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Readiness {
    Loading,
    Ready,
}

#[derive(Debug, Default)]
pub struct Look {
    pub composed: Arc<Composed>,
    pub parts: Vec<PartImage>,
    pub effects: Vec<EffectImage>,
    pub is_veiled: bool,
    worn: Vec<FigureEntry>,
    pose: Pose,
    scale: Scale,
    progress: Progress,
    previous: Arc<Composed>,
    repeats: usize,
}

fn placeholder_pose(pose: Pose) -> Pose {
    let expression = pose.expression.filter(|e| matches!(e, Expression::Wave | Expression::Blow | Expression::Jump | Expression::SixSeven));
    Pose { gesture: None, talk: false, sleep: false, expression, ..pose }
}

fn at_rest(pose: Pose) -> Pose {
    Pose { counter: 0, since: 0, ..pose }
}

fn actions(pose: Pose) -> Pose {
    Pose { body: 0, head: 0, ..at_rest(pose) }
}

fn blocked_pose(pose: Pose) -> Pose {
    let expression = pose.expression.filter(|e| matches!(e, Expression::Wave | Expression::Blow | Expression::SixSeven));
    Pose { gesture: None, talk: false, sleep: false, expression, ..pose }
}

#[derive(Debug, Clone, Copy)]
pub enum Wearer<'a> {
    Dressed { figure: &'a [FigureEntry], gender: &'a str },
    Blocked,
}

impl Look {
    pub fn forget(&mut self) {
        self.worn.clear();
        self.progress = Progress::Unseen;
    }

    pub fn is_drawn(&self) -> bool {
        self.progress != Progress::Unseen
    }

    pub fn is_waiting(&self) -> bool {
        !matches!(self.progress, Progress::Settled { .. })
    }

    pub fn rests(&self, pose: Pose) -> bool {
        self.is_drawn() && self.is_still() && at_rest(self.pose) == at_rest(pose)
    }

    fn is_still(&self) -> bool {
        self.composed.period <= 1 || self.repeats >= self.composed.period
    }

    fn count_repeats(&mut self, pose: Pose) {
        let resting = at_rest(self.pose) == at_rest(pose) && (Arc::ptr_eq(&self.composed, &self.previous) || self.composed == self.previous);
        if resting && pose.counter == self.pose.counter + 1 {
            self.repeats += 1;
        } else if !resting || !self.is_still() {
            self.repeats = 0;
        }
    }

    fn is_current(&self, pose: Pose, scale: Scale, painting: &Painting) -> bool {
        let settled = match self.progress {
            Progress::Unseen => false,
            Progress::Waiting { arrivals } => arrivals == painting.assets.arrivals(),
            Progress::Settled { epoch } => epoch == painting.assets.epoch(),
        };
        settled && self.scale == scale && (self.pose == pose || self.rests(pose))
    }

    pub fn refresh(
        &mut self,
        composer: &mut Composer,
        painting: &mut Painting,
        wearer: Wearer,
        mut pose: Pose,
        scale: Scale,
    ) {
        pose.since = if self.is_drawn() && actions(self.pose) == actions(pose) { self.pose.since } else { pose.counter.saturating_sub(1) };
        if self.is_current(pose, scale, painting) {
            return;
        }
        if let Wearer::Dressed { figure, gender } = wearer
            && self.worn.is_empty()
        {
            self.worn.extend_from_slice(figure);
            painting.content.figure.complete(&mut self.worn, SetGender::parse(gender));
        }
        let epoch = painting.assets.epoch();
        let inputs = painting.content.inputs_with(painting.effects);
        let (figure, moves) = match wearer {
            Wearer::Blocked => (painting.placeholder, blocked_pose(pose)),
            Wearer::Dressed { .. } => (self.worn.as_slice(), pose),
        };
        let moment = composer.moment(&inputs, figure, (moves, scale));
        std::mem::swap(&mut self.composed, &mut self.previous);
        let is_pinned = self.progress == Progress::Settled { epoch } || request(composer, painting, figure, moves) == Readiness::Ready;
        if is_pinned && let Some(composed) = composer.recall_in_room(moment, painting.assets.evictions()) {
            self.composed = composed;
            self.is_veiled = matches!(wearer, Wearer::Blocked);
            self.progress = Progress::Settled { epoch };
        } else {
            self.compose(composer, painting, wearer, (moves, scale), moment);
        }
        self.count_repeats(pose);
        (self.pose, self.scale) = (pose, scale);
        self.collect_images(painting);
    }

    fn compose(&mut self, composer: &mut Composer, painting: &mut Painting, wearer: Wearer, (pose, scale): (Pose, Scale), moment: MemoryKey) {
        let (ready, shown, moves): (Readiness, &[FigureEntry], Pose) = match wearer {
            Wearer::Blocked => (Readiness::Ready, painting.placeholder, pose),
            Wearer::Dressed { .. } => match request(composer, painting, &self.worn, Pose::default()) {
                Readiness::Loading => (Readiness::Loading, painting.placeholder, placeholder_pose(pose)),
                Readiness::Ready => (Readiness::Ready, &self.worn, pose),
            },
        };
        self.is_veiled = ready == Readiness::Loading || matches!(wearer, Wearer::Blocked);
        let dressed = request(composer, painting, shown, moves);
        let inputs = painting.content.inputs_with(painting.effects);
        let mut composed = Composed::default();
        composer.compose_in_room(&inputs, &StoreSource(painting.assets), shown, (moves, scale), &mut composed);
        self.composed = Arc::new(composed);
        self.progress = if ready == Readiness::Ready && dressed == Readiness::Ready {
            let epoch = painting.assets.epoch();
            composer.remember_in_room(moment, painting.assets.evictions(), self.composed.clone());
            Progress::Settled { epoch }
        } else {
            Progress::Waiting { arrivals: painting.assets.arrivals() }
        };
    }

    fn collect_images(&mut self, painting: &Painting) {
        let texture = |library, frame: &assets::library::AssetFrame| {
            let sheet = painting.assets.peek(painting.content.map.name(library))?.sheet?;
            sheet.sub(frame.x, frame.y, frame.w, frame.h)
        };
        let canvas = self.composed.canvas;
        self.parts.clear();
        let mut tailor = Tailor::default();
        for part in self.composed.parts.iter().filter_map(|part| part.clipped(canvas)) {
            let garment = tailor.next(part.kind);
            let Some(tex) = texture(part.library, &part.frame) else { continue };
            self.parts.push(PartImage {
                garment,
                tex,
                x: part.x,
                y: part.y,
                mirrored: part.mirrored,
                tint: part.tint.unwrap_or(0xFF_FFFF),
                alpha: part.alpha,
            });
        }
        self.effects.clear();
        for sprite in &self.composed.sprites {
            let Some(tex) = texture(sprite.library, &sprite.frame) else { continue };
            self.effects.push(EffectImage {
                tex,
                x: sprite.x,
                y: sprite.y,
                static_y: sprite.static_y,
                depth: sprite.depth,
                additive: sprite.additive,
                is_halved: sprite.is_halved,
            });
        }
    }
}

fn request(composer: &mut Composer, painting: &mut Painting, figure: &[FigureEntry], pose: Pose) -> Readiness {
    let (gamedata, map) = (painting.gamedata, &painting.content.map);
    let assets = &mut *painting.assets;
    let mut readiness = Readiness::Ready;
    composer.libraries(&painting.content.inputs_with(painting.effects), figure, pose, |library| {
        let (name, revision) = (map.name(library), map.revision(library));
        if assets.library(name, || gamedata.figure_url(name, revision)).is_none() && !assets.is_failed(name) {
            readiness = Readiness::Loading;
        }
    });
    readiness
}

#[cfg(test)]
mod tests {
    use super::*;
    use avatar::compose::Gesture;

    #[test]
    fn a_placeholder_only_repeats_the_actions_of_the_reference() {
        let pose = Pose {
            gesture: Some(Gesture::Smile),
            talk: true,
            sleep: true,
            expression: Some(Expression::Laugh),
            dance: Some(2),
            ..Pose::default()
        };
        let shown = placeholder_pose(pose);
        assert_eq!((shown.gesture, shown.talk, shown.sleep, shown.expression, shown.dance), (None, false, false, None, Some(2)));
        let waving = placeholder_pose(Pose { expression: Some(Expression::Wave), ..pose });
        assert_eq!(waving.expression, Some(Expression::Wave));
    }

    #[test]
    fn a_look_rests_once_a_whole_period_repeats() {
        let composed = Arc::new(Composed { period: 3, ..Composed::default() });
        let mut look = Look { composed: composed.clone(), previous: composed, ..Look::default() };
        let tick = |look: &mut Look, counter| {
            let pose = Pose { counter, ..Pose::default() };
            look.count_repeats(pose);
            look.pose = pose;
            look.is_still()
        };
        assert_eq!([1, 2, 3, 4, 9].map(|counter| tick(&mut look, counter)), [false, false, true, true, true]);
        Arc::make_mut(&mut look.previous).lift = 1;
        assert!(!tick(&mut look, 10));
        Arc::make_mut(&mut look.previous).lift = 0;
        assert_eq!([11, 13, 14].map(|counter| tick(&mut look, counter)), [false; 3]);
    }
}
