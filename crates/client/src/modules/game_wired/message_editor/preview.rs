use avatar::compose::Composer;
use proto::messages::BubbleWidth;
use render::{DrawList, Quad};

use super::super::Wired;
use super::super::form::{Control, ControlId};
use super::super::hit::Hit;
use crate::host::{Boot, Ctx, State};
use crate::modules::game_chat::bubble::{self, Bubble, BubblePainter, ChatKind, Images, Layout};

const ROOM_WIDTH: i32 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub text: String,
    pub name: Option<String>,
    pub style: i32,
    pub kind: ChatKind,
    pub width: i32,
}

impl Preview {
    fn bubble(&self) -> Bubble<'_> {
        Bubble {
            name: self.name.as_deref().unwrap_or_default(),
            text: &self.text,
            style: self.style,
            figure: None,
            color: None,
            text_color: None,
            user_x: 0.0,
            kind: self.kind,
            hide_name: self.name.is_none(),
        }
    }

    fn max_width(&self, room: BubbleWidth) -> f32 {
        bubble::max_width(if self.width == ROOM_WIDTH { room } else { BubbleWidth::from_wire(self.width) })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Setting {
    font_mode: i32,
    room_width: BubbleWidth,
}

struct Shown {
    control: ControlId,
    preview: Preview,
    setting: Setting,
    images: Images,
    layout: Layout,
}

#[derive(Default)]
pub struct PreviewBubble {
    shown: Option<Shown>,
    composer: Composer,
    out: DrawList,
}

fn painter<'a>(boot: &'a Boot, state: &'a mut State, out: &'a mut DrawList) -> BubblePainter<'a> {
    BubblePainter {
        skins: &boot.content.chat,
        avatar: &boot.content.avatar,
        gamedata: &boot.gamedata,
        compositions: &mut state.compositions,
        assets: &mut state.assets,
        text: &mut state.text,
        out,
        font_scale: bubble::font_scale(state.chat_style.font_mode),
    }
}

fn size(layout: &Layout) -> (i32, i32) {
    let [left, top, right, bottom] = layout.bounds;
    ((right - left).ceil() as i32, (bottom - top).ceil() as i32)
}

impl PreviewBubble {
    fn measure(&mut self, boot: &Boot, state: &mut State, control: ControlId, preview: Preview) -> Option<(i32, i32)> {
        let setting = Setting { font_mode: state.chat_style.font_mode, room_width: state.preferences.chat.bubble_width };
        let current = |s: &&Shown| s.control == control && s.preview == preview && s.setting == setting && s.images == Images::Loaded;
        if let Some(shown) = self.shown.as_ref().filter(current) {
            return Some(size(&shown.layout));
        }
        let mut painter = painter(boot, state, &mut self.out);
        let limit = (f64::from(bubble::MAX_HEIGHT) * painter.font_scale).trunc() as f32;
        let images = painter.images(preview.style);
        let system = boot.content.chat.is_system(preview.style);
        let layout = painter.layout(&preview.bubble(), preview.max_width(setting.room_width), (!system).then_some(limit));
        self.shown = layout.map(|layout| Shown { control, preview, setting, images, layout });
        self.shown.as_ref().map(|s| size(&s.layout))
    }

    pub fn bitmap(&mut self, boot: &Boot, state: &mut State) -> Option<(String, Vec<Quad>)> {
        let shown = self.shown.as_ref()?;
        self.out.quads.clear();
        painter(boot, state, &mut self.out).draw(&shown.layout, 0.0, 0.0, 0, (None, &mut self.composer), None);
        Some((Hit::message_bubble(shown.control), std::mem::take(&mut self.out.quads)))
    }
}

impl Wired {
    pub(in crate::modules::game_wired) fn refresh_message_preview(&mut self, ctx: &mut Ctx) {
        let asked = self.editor.as_ref().and_then(|e| e.element.message_preview(&e.form));
        let (Some((control, preview)), Some(boot)) = (asked, ctx.state.boot.clone()) else {
            self.message_preview.shown = None;
            return;
        };
        let bubble = self.message_preview.measure(&boot, ctx.state, control, preview);
        if let Some(Control::MessagePreview(size)) = self.editor.as_mut().and_then(|e| e.form.control_mut(control))
            && *size != bubble
        {
            *size = bubble;
            self.dirty = true;
        }
    }
}
