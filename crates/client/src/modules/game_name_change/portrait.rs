use avatar::compose::Composer;
use avatar::figure::parse_figure;
use glam::DVec3;
use render::{Clip, DrawList, Quad};
use room::motion::MovingObject;

use crate::host::{Boot, State};
use crate::imaging::still::{StillImage, subject};
use crate::modules::game_avatar::Unit;
use crate::modules::game_avatar::render::pose;
use crate::modules::game_chat::bubble::{self, Bubble, BubblePainter, ChatKind, Images, Portrayed};
use crate::scene::avatar_stage::AvatarStage;
use crate::scene::preview::{Lens, RoomPreview, avatar_offset};

const INDEX: i32 = i32::MIN + 2;
const SPOT: DVec3 = DVec3::new(2.0, 2.0, 0.0);
const FACING: i32 = 180;
const SMILE: i32 = 1;
const FLOOR: &str = "301";
const WALL: &str = "501";
const LANDSCAPE: &str = "1.2";
const WORDS: &str = "\u{2026}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Balloon {
    Drawn,
    Missing,
}

#[derive(Default)]
pub struct Portrait {
    stage: AvatarStage,
    room: RoomPreview,
    worn: Option<(String, Unit)>,
    picture: StillImage,
    composer: Composer,
    list: DrawList,
    balloon: Vec<Quad>,
}

impl Portrait {
    pub fn room(&self) -> &[Quad] {
        self.picture.quads()
    }

    pub fn balloon(&self) -> &[Quad] {
        &self.balloon
    }

    pub fn stand(&mut self, boot: &Boot, state: &mut State, canvas: (i32, i32), now_ms: f64) {
        let Some(me) = state.me.as_ref() else { return };
        if self.worn.as_ref().is_none_or(|(figure, _)| *figure != me.figure) {
            let mut unit = Unit::on_display(INDEX, &me.figure, &me.gender, now_ms);
            (unit.body, unit.head, unit.motion) = (FACING, FACING, MovingObject::at(SPOT));
            unit.actions.set_gesture(SMILE, now_ms);
            self.worn = Some((me.figure.clone(), unit));
        }
        let Some((figure, unit)) = self.worn.as_mut() else { return };
        unit.actions.tick(now_ms);
        let mut pose = pose(unit, now_ms);
        if unit.look.rests(pose) {
            pose.counter = 0;
        }
        let subject = subject((&*figure, pose, canvas));
        if self.picture.shows(subject, &state.assets) {
            return;
        }
        self.room.set_surfaces(Some(FLOOR), Some(WALL));
        self.room.set_landscape(Some(LANDSCAPE));
        let white = state.screen.white;
        let State { assets, compositions, .. } = state;
        let stage = &mut self.stage;
        let occupy = |place: crate::scene::preview::PreviewStage| {
            let (x, y) = avatar_offset(canvas, stage.portray(boot, place, compositions, unit, now_ms));
            Lens { origin: ((canvas.0 >> 1) + x, (canvas.1 >> 1) + y), scale: 1 }
        };
        let out = self.picture.begin();
        let surroundings = self.room.paint_occupied(boot, assets, white, occupy, out);
        let clip = Clip::Rect { x: 0.0, y: 0.0, w: canvas.0 as f32, h: canvas.1 as f32 };
        out.iter_mut().for_each(|quad| quad.clip = clip);
        self.picture.finish(subject, surroundings.and(AvatarStage::is_dressed(unit)), &state.assets);
    }

    pub fn speak(&mut self, boot: &Boot, state: &mut State, name: &str, (width, height): (i32, i32)) -> Balloon {
        self.balloon.clear();
        let style = state.chat_style.current();
        let figure = state.me.as_ref().map(|me| parse_figure(&me.figure)).unwrap_or_default();
        self.list.clear();
        let mut painter = BubblePainter {
            skins: &boot.content.chat,
            avatar: &boot.content.avatar,
            gamedata: &boot.gamedata,
            compositions: &mut state.compositions,
            assets: &mut state.assets,
            text: &mut state.text,
            out: &mut self.list,
            font_scale: bubble::font_scale(state.chat_style.font_mode),
        };
        if name.is_empty() || painter.images(style) == Images::Loading {
            return Balloon::Missing;
        }
        let person = Some(Portrayed::Person(&figure));
        let bubble = Bubble {
            name,
            text: WORDS,
            style,
            figure: person,
            color: None,
            text_color: None,
            user_x: 0.0,
            kind: ChatKind::Speak,
            hide_name: false,
        };
        let Some(layout) = painter.layout(&bubble, width as f32, None) else { return Balloon::Missing };
        painter.draw(&layout, 0.0, 0.0, layout.bounds[2] as i32 >> 1, (person, &mut self.composer), None);
        let (x, y) = (((width as f32 - layout.bounds[2]) / 2.0).trunc(), height as f32 - layout.bounds[3]);
        self.balloon.extend(self.list.quads.drain(..).map(|quad| quad.translated(x, y)));
        Balloon::Drawn
    }
}
