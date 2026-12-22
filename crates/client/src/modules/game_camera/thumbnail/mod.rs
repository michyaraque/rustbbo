mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::ThumbnailStatus;
use proto::wire::Reader;
use render::Quad;
use ui::window::Window;

use super::picture;
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Frame};
use crate::modules::game_sound::{Cue, SoundRequest};
use crate::scene::capture::Finder;
use crate::windows::WindowPainter;

const LINK: &str = "roomThumbnailCamera/open";
const VIEW: &str = "viewfinder";
const CAPTURE: &str = "button_capture";
const CANCEL: &str = "button_cancel";
const URL_BASE: &str = "navigator.thumbnail.url_base";
const ZOOM_TITLE: &str = "Camera only works on normal zoom!";
const ZOOM_SUMMARY: &str = "Return to normal zoom level and try again!";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Aiming,
    Sent,
}

struct ThumbnailCamera {
    window: Window,
    stage: Stage,
    drag: Option<(i32, i32)>,
}

#[derive(Default)]
pub struct RoomThumbnailCamera {
    camera: Option<ThumbnailCamera>,
}

impl ModuleDef<Client> for RoomThumbnailCamera {
    const MANIFEST: Manifest = Manifest::new("game_camera_thumbnail")
        .views(views::VIEWS)
        .describe("Camera that takes the room thumbnail of the navigator")
        .deps(&["game_camera"])
        .autoload(53)
        .layer(153)
        .packets(&["ThumbnailStatus"]);
}

fn alert(ctx: &mut Ctx, title: &str, summary: &str) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: summary.into() }));
}

impl RoomThumbnailCamera {
    fn open(&mut self, ctx: &mut Ctx) {
        if ctx.state.room.is_none() {
            return;
        }
        if ctx.state.screen.room_scale < 1.0 || ctx.state.screen.mirrored {
            return alert(ctx, ZOOM_TITLE, ZOOM_SUMMARY);
        }
        let Some(boot) = ctx.state.boot.as_ref().filter(|_| self.camera.is_none()) else { return };
        let mut window = Window::new(boot.content.ui.camera.thumbnail.root.clone());
        window.arrange();
        window.center(ctx.state.screen.size());
        self.camera = Some(ThumbnailCamera { window, stage: Stage::Aiming, drag: None });
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(camera) = self.camera.as_mut().filter(|c| c.window.accepts(&ctx.state.ui, x, y)) else { return };
        let path = camera.window.hit(x, y).unwrap_or_default();
        let clicked = |name: &str| path.iter().any(|p| p == name);
        if clicked("header_button_close") || (clicked(CANCEL) && camera.stage == Stage::Aiming) {
            self.camera = None;
        } else if clicked(CAPTURE)
            && camera.stage == Stage::Aiming
            && let Some(view) = camera.window.rect_of(VIEW)
        {
            ctx.emit(Event::Sound(SoundRequest::Play(Cue::CameraShutter)));
            ctx.state.capture.shoot(Finder::Thumbnail, view);
        }
    }

    fn send(&mut self, ctx: &mut Ctx) {
        let Some(shot) = ctx.state.capture.take_shot(Finder::Thumbnail) else { return };
        let Some(camera) = self.camera.as_mut() else { return };
        let taken_ms = jiff::Timestamp::now().as_millisecond();
        let sent = picture::describe(&shot, ctx.state, taken_ms).map(|picture| picture.thumbnail());
        let Some(Ok(thumbnail)) = sent else {
            return alert(ctx, "${generic.alert.title}", "${camera.alert.too_much_stuff}");
        };
        ctx.post(&thumbnail);
        camera.stage = Stage::Sent;
        for name in [CAPTURE, CANCEL] {
            camera.window.enable(name, false);
        }
    }

    fn finish(&mut self, ctx: &mut Ctx, status: ThumbnailStatus) {
        self.camera = None;
        match status {
            ThumbnailStatus::Saved => {
                let base = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(URL_BASE)).unwrap_or_default();
                if let Some(room_id) = ctx.state.room.as_ref().map(|r| r.room_id) {
                    let url = format!("{base}{room_id}.png");
                    ctx.state.assets.release(&url);
                }
                alert(ctx, "${navigator.thumbnail.camera.title}", "${navigator.thumbnail.camera.success}");
            }
            ThumbnailStatus::RenderLimitHit => alert(ctx, "${generic.alert.title}", "${camera.render.count.info}"),
            ThumbnailStatus::Failed => {}
        }
    }
}

impl Module<Client> for RoomThumbnailCamera {
    fn packet(&mut self, ctx: &mut Ctx, _name: &str, r: &mut Reader) {
        if let Ok(status) = ThumbnailStatus::parse(r) {
            self.finish(ctx, status);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.send(ctx);
        if ctx.state.screen.room_scale < 1.0 || ctx.state.screen.mirrored {
            self.camera = None;
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::ClientLink(ref link) if link.split('/').take(2).eq(LINK.split('/')) => self.open(ctx),
            Event::RoomEntered { .. } | Event::RoomLeft => self.camera = None,
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(camera) = self.camera.as_mut()
                    && camera.window.accepts(&ctx.state.ui, x, y)
                    && camera.window.drag_handle(x, y)
                {
                    camera.drag = Some((x - camera.window.origin.0, y - camera.window.origin.1));
                }
            }
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(camera) = self.camera.as_mut() {
                    if let Some((dx, dy)) = camera.drag {
                        camera.window.origin = (x - dx, y - dy);
                    }
                    camera.window.hover(x, y, false);
                }
            }
            Event::Release { .. } => {
                if let Some(camera) = self.camera.as_mut() {
                    camera.drag = None;
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(camera), Some(boot)) = (self.camera.as_mut(), state.boot.as_ref()) else { return };
        camera.window.keep_inside(state.ui.desktop);
        match (camera.stage, camera.window.rect_of(VIEW)) {
            (Stage::Aiming, Some(view)) => state.capture.watch(Finder::Thumbnail, view),
            _ => state.capture.freeze(Finder::Thumbnail),
        }
        let picture: Vec<Quad> =
            state.capture.picture(Finder::Thumbnail).map(|tex| Quad::sprite(tex, 0.0, 0.0, false)).into_iter().collect();
        let bitmaps: [(&str, &[Quad]); 1] = [(VIEW, &picture)];
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&bitmaps)
            .window(&mut camera.window, &mut state.ui);
    }
}
