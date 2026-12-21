mod card;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{PresentOpen, PresentOpened, ProductKind, StuffValues};
use proto::wire::Reader;
use render::Quad;

use self::card::{Access, Click, PREVIEW, PREVIEW_SIZE};
use super::dialog::Dialog;
use super::picture::{Picture, PicturePainter};
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_ecotron_box";
const MODERATOR: i32 = 5;

#[derive(Default)]
enum Stage {
    #[default]
    Idle,
    Sealed {
        furni_id: i32,
        access: Access,
        dialog: Dialog,
    },
    Opening {
        furni_id: Option<i32>,
        dialog: Option<Dialog>,
    },
}

#[derive(Default)]
pub struct EcotronBoxes {
    stage: Stage,
    class: Box<str>,
    picture: Option<Picture>,
    painter: PicturePainter,
    preview: Vec<Quad>,
    drawn_epoch: Option<u64>,
}

impl ModuleDef<Client> for EcotronBoxes {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Cards of the recycler boxes and what is found inside them")
        .deps(&["game_furni"])
        .packets(&["PresentOpened"])
        .layer(93);
}

fn access(state: &State) -> Access {
    let owner = state.room.as_ref().is_some_and(|room| room.rights.owner);
    let staff = state.me.as_ref().is_some_and(|me| me.security_level >= MODERATOR);
    if owner || staff { Access::Controller } else { Access::Visitor }
}

impl EcotronBoxes {
    fn dialog_mut(&mut self) -> Option<&mut Dialog> {
        match &mut self.stage {
            Stage::Sealed { dialog, .. } => Some(dialog),
            Stage::Opening { dialog, .. } => dialog.as_mut(),
            Stage::Idle => None,
        }
    }

    fn hide(&mut self) {
        match &mut self.stage {
            Stage::Opening { dialog, .. } => *dialog = None,
            stage => *stage = Stage::Idle,
        }
    }

    fn show_sealed(&mut self, ctx: &mut Ctx, furni_id: i32) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(furni) = ctx.state.furni.floor.get(&furni_id) else { return };
        if furni.object.data.values != StuffValues::Legacy {
            return;
        }
        self.class = furni.class.clone();
        self.picture = None;
        let access = access(ctx.state);
        let window = card::sealed(&boot.content.ui.gifts, &self.class, &furni.object.data.state, access);
        self.stage = Stage::Sealed { furni_id, access, dialog: Dialog::open(window, ctx.state) };
    }

    fn open(&mut self, ctx: &mut Ctx) {
        self.stage = match std::mem::take(&mut self.stage) {
            Stage::Sealed { furni_id, access: Access::Controller, dialog } => {
                ctx.post(&PresentOpen { object_id: furni_id });
                Stage::Opening { furni_id: Some(furni_id), dialog: Some(dialog) }
            }
            stage => stage,
        };
    }

    fn show_contents(&mut self, ctx: &mut Ctx, opened: &PresentOpened) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let furnidata = &boot.gamedata.furnidata;
        let furni = match opened.kind {
            ProductKind::Floor => furnidata.floor(opened.class_id),
            ProductKind::Wall => furnidata.wall(opened.class_id),
            _ => return,
        };
        self.hide();
        if !matches!(self.stage, Stage::Opening { .. }) {
            return;
        }
        let window = card::opened(&boot.content.ui.gifts, &self.class, furni.map_or("", |f| &f.name));
        self.picture = furni.map(|f| Picture::Icon(f.classname.to_string()));
        self.drawn_epoch = None;
        self.stage = Stage::Opening { furni_id: None, dialog: Some(Dialog::open(window, ctx.state)) };
    }

    fn follow_furni(&mut self, state: &State) {
        if let Stage::Sealed { furni_id, .. } | Stage::Opening { furni_id: Some(furni_id), dialog: Some(_) } = &self.stage
            && !state.furni.floor.contains_key(furni_id)
        {
            self.hide();
        }
    }

    fn draw_preview(&mut self, state: &mut State) {
        let Some(picture) = self.picture.as_ref() else { return self.preview.clear() };
        let epoch = state.assets.epoch();
        if self.drawn_epoch != Some(epoch) {
            let complete = self.painter.paint(state, picture, PREVIEW_SIZE, &mut self.preview);
            self.drawn_epoch = complete.then_some(epoch);
        }
    }
}

impl Module<Client> for EcotronBoxes {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match PresentOpened::parse(r) {
            Ok(opened) => self.show_contents(ctx, &opened),
            Err(e) => log::warn!("{name}: {e}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::EcotronBox } => self.show_sealed(ctx, furni_id),
            Event::FurniWidget { widget: FurniWidget::Present, .. } => self.hide(),
            Event::RoomEntered { .. } | Event::RoomLeft => self.stage = Stage::Idle,
            _ => {
                let Some(dialog) = self.dialog_mut() else { return };
                match dialog.clicked(&ctx.state.ui, event).and_then(|path| card::classify(&path)) {
                    Some(Click::Open) => self.open(ctx),
                    Some(Click::Close) => self.stage = Stage::Idle,
                    None => {}
                }
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.follow_furni(ctx.state);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.dialog_mut().is_none() {
            return;
        }
        let state = &mut *ctx.state;
        self.draw_preview(state);
        let preview = std::mem::take(&mut self.preview);
        if let (Some(dialog), Some(boot)) = (self.dialog_mut(), state.boot.as_ref()) {
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&[(PREVIEW, &preview)])
                .window(&mut dialog.window, &mut state.ui);
        }
        self.preview = preview;
    }
}
