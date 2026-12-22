mod views;
mod window;

use assets::fetch::{Fetcher, RequestError};
use assets::image::{Rgba, decode_png_premultiplied};
use bytes::Bytes;
use framework::{Manifest, Module, ModuleDef};

use self::window::{Buttons, Click, PhotoWindow, Sender, classify};
use crate::host::{Alert, AlertKind, CameraOrigin, Client, ConfirmAction, Ctx, Event, Frame};
use crate::imaging::photos::data::{PhotoData, PhotoKind, PhotoSource};
use crate::imaging::photos::extra_data::ExtraDataRequest;
use crate::session::notification::HelpRequest;

const SELFIE_REPORTS: &str = "stories.report.selfie.enabled";
const ROOM_OWNER: i32 = 4;
const FORBIDDEN: u16 = 403;
const LOADERS: usize = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Shown {
    Wall { id: i32 },
    Inventory,
}

struct Viewing {
    shown: Shown,
    class: Box<str>,
    external_id: String,
    sender_id: i32,
    sender_name: String,
}

#[derive(Default)]
pub struct WallPhotos {
    viewing: Option<Viewing>,
    view: Option<PhotoWindow>,
    image: Option<Fetcher<Rgba>>,
    extra: Option<ExtraDataRequest>,
    drag: Option<(i32, i32)>,
}

impl ModuleDef<Client> for WallPhotos {
    const MANIFEST: Manifest = Manifest::new("game_furni_external_image")
        .views(views::VIEWS)
        .describe("Window of the photos hung on walls")
        .deps(&["game_furni_wall_items"])
        .autoload(54)
        .layer(154);
}

fn decode(bytes: Bytes) -> Result<Rgba, String> {
    decode_png_premultiplied(&bytes).map_err(|e| e.to_string())
}

fn source(ctx: &Ctx) -> PhotoSource {
    ctx.state.boot.as_ref().map(|boot| PhotoSource::configured(&boot.gamedata.variables)).unwrap_or_default()
}

fn can_remove(ctx: &Ctx) -> bool {
    ctx.state.room.as_ref().is_some_and(|room| room.rights.owner) || ctx.state.controller_level() >= ROOM_OWNER
}

fn date(taken_ms: i64) -> String {
    let taken = jiff::Timestamp::from_millisecond(taken_ms).map(|t| t.to_zoned_datetime(jiff::tz::TimeZone::system()));
    taken.map(|t| format!("{}-{}-{}", t.day(), t.month(), t.year())).unwrap_or_default()
}

fn neighbours(ctx: &Ctx, class: &str) -> Vec<i32> {
    let mut ids: Vec<i32> = ctx.state.furni.wall.iter().filter(|(_, item)| *item.class == *class).map(|(&id, _)| id).collect();
    ids.sort_unstable();
    ids
}

impl WallPhotos {
    fn open_wall(&mut self, ctx: &mut Ctx, id: i32) {
        let Some((class, data)) = ctx.state.furni.wall.get(&id).map(|item| (item.class.clone(), item.data.clone())) else { return };
        let variables = ctx.state.boot.as_ref().map(|boot| &boot.gamedata.variables);
        let selfies = variables.and_then(|v| v.get(SELFIE_REPORTS)).as_deref() == Some("true");
        let buttons = Buttons {
            remove: can_remove(ctx),
            report: PhotoKind::of(&class) == PhotoKind::Poster || selfies,
            browse: neighbours(ctx, &class).len() > 1,
        };
        self.open(ctx, Shown::Wall { id }, class, &data, buttons);
    }

    fn open_inventory(&mut self, ctx: &mut Ctx, type_id: i32, data: &str) {
        let furnidata = ctx.state.boot.as_ref().map(|boot| &boot.gamedata.furnidata);
        let Some(class) = furnidata.and_then(|f| f.wall(type_id)).map(|kind| kind.classname.clone()) else { return };
        self.open(ctx, Shown::Inventory, class, data, Buttons { remove: false, report: false, browse: false });
    }

    fn open(&mut self, ctx: &mut Ctx, shown: Shown, class: Box<str>, data: &str, buttons: Buttons) {
        let source = source(ctx);
        let Some(boot) = ctx.state.boot.clone().filter(|_| source.image_base.is_some()) else { return };
        self.image = None;
        self.extra = None;
        let view = self.view.get_or_insert_with(|| PhotoWindow::new(&boot.content.ui.camera.photo.root));
        view.clear(buttons, &mut ctx.state.assets);
        view.arrange(ctx.state.screen.size(), &boot.content.ui, &mut ctx.state.text);
        ctx.state.ui.activate(view.window.id());
        self.viewing = Some(Viewing { shown, class, external_id: String::new(), sender_id: 0, sender_name: String::new() });
        let Some(photo) = PhotoData::parse(data) else { return };
        match photo.external_id() {
            Some(id) => {
                self.extra = Some(ExtraDataRequest::start(&ctx.state.assets.http, &source.extra_data, id));
                if let Some(viewing) = self.viewing.as_mut() {
                    viewing.external_id = id.to_string();
                }
            }
            None => self.load(ctx, &photo),
        }
    }

    fn load(&mut self, ctx: &mut Ctx, photo: &PhotoData) {
        let (Some(viewing), Some(view), Some(boot)) = (self.viewing.as_mut(), self.view.as_mut(), ctx.state.boot.clone()) else { return };
        if let Some(url) = source(ctx).image_url(photo, PhotoKind::of(&viewing.class)) {
            let mut loader = Fetcher::new(ctx.state.assets.http.clone(), LOADERS);
            loader.request(&url, &url, decode);
            self.image = Some(loader);
        }
        let name = photo.creator_name();
        let sender = (!name.is_empty()).then(|| {
            viewing.sender_id = photo.creator_id();
            viewing.sender_name.clone_from(&name);
            Sender { name, date: photo.taken_ms().map(date).unwrap_or_default() }
        });
        view.describe(sender, photo.text("m", Some("caption")));
        view.arrange(ctx.state.screen.size(), &boot.content.ui, &mut ctx.state.text);
    }

    fn poll(&mut self, ctx: &mut Ctx) {
        if let Some(answer) = self.extra.as_ref().and_then(ExtraDataRequest::poll) {
            self.extra = None;
            match answer {
                Ok(body) => {
                    if let Some(photo) = PhotoData::parse(&body) {
                        self.load(ctx, &photo);
                    }
                }
                Err(RequestError::Status(FORBIDDEN)) if can_remove(ctx) => {
                    if let Some(view) = self.view.as_mut() {
                        view.show_moderated();
                    }
                }
                Err(e) => log::debug!("photo data: {e}"),
            }
        }
        let Some(done) = self.image.as_mut().and_then(Fetcher::poll) else { return };
        self.image = None;
        match (done.result, self.view.as_mut(), ctx.state.boot.clone()) {
            (Ok(image), Some(view), Some(boot)) => {
                view.show_image(&image, &mut ctx.state.assets);
                view.arrange(ctx.state.screen.size(), &boot.content.ui, &mut ctx.state.text);
            }
            (Err(e), ..) => log::debug!("photo: {e}"),
            _ => {}
        }
    }

    fn close(&mut self, ctx: &mut Ctx) {
        if let Some(mut view) = self.view.take() {
            view.dispose(&mut ctx.state.assets);
        }
        *self = Self::default();
    }

    fn browse(&mut self, ctx: &mut Ctx, forward: Click) {
        let Some(Viewing { shown: Shown::Wall { id }, class, .. }) = self.viewing.as_ref() else { return };
        let ids = neighbours(ctx, class);
        let at = ids.iter().position(|other| other == id).unwrap_or_default();
        let step = if forward == Click::Next { 1 } else { ids.len().saturating_sub(1) };
        if let Some(&next) = (at + step).checked_rem(ids.len()).and_then(|at| ids.get(at)) {
            self.open_wall(ctx, next);
        }
    }

    fn confirm_removal(ctx: &mut Ctx, id: i32) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let text = |part: &str| boot.gamedata.texts.get(&format!("inventory.remove.external_image_wallitem_{part}")).unwrap_or_default();
        let alert = Alert {
            kind: AlertKind::ConfirmLabelled { action: ConfirmAction::RemoveWallPhoto(id), ok: text("delete"), cancel: None },
            title: text("header"),
            summary: text("body"),
        };
        ctx.emit(Event::Alert(alert));
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let (Some(view), Some(viewing)) = (self.view.as_ref(), self.viewing.as_ref()) else { return };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        let Some(click) = view.window.hit(x, y).and_then(|path| classify(&path)) else { return };
        match (click, &viewing.shown) {
            (Click::Close, _) => self.close(ctx),
            (Click::Remove, &Shown::Wall { id }) => Self::confirm_removal(ctx, id),
            (Click::Report, &Shown::Wall { id }) => ctx.emit(Event::Help(HelpRequest::ReportPhoto {
                user_id: viewing.sender_id,
                user_name: viewing.sender_name.clone(),
                extra_data_id: viewing.external_id.clone(),
                room_object_id: id,
            })),
            (Click::Remove | Click::Report, Shown::Inventory) => {}
            (Click::MakeOwn, _) => {
                if PhotoKind::of(&viewing.class) == PhotoKind::Poster {
                    ctx.emit(Event::ToggleCamera(CameraOrigin::WallPhoto));
                    self.close(ctx);
                }
            }
            (Click::Sender, _) => {
                let sender = viewing.sender_id;
                ctx.send("GetExtendedProfile", |w| {
                    w.int(sender).bool(true);
                });
            }
            (Click::Next | Click::Previous, _) => self.browse(ctx, click),
        }
    }
}

impl Module<Client> for WallPhotos {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.poll(ctx);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::OpenWallPhoto { id } => self.open_wall(ctx, id),
            Event::OpenInventoryPhoto { type_id, ref data } => self.open_inventory(ctx, type_id, data),
            Event::Confirmed(ConfirmAction::RemoveWallPhoto(id)) => ctx.send("RemoveItem", |w| {
                w.int(id);
            }),
            Event::RoomEntered { .. } | Event::RoomLeft => self.close(ctx),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let grabbed = self.view.as_ref().filter(|v| v.window.accepts(&ctx.state.ui, x, y) && v.window.drag_handle(x, y));
                self.drag = grabbed.map(|v| (x - v.window.origin.0, y - v.window.origin.1));
            }
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(view) = self.view.as_mut() {
                    if let Some((dx, dy)) = self.drag {
                        view.window.origin = (x - dx, y - dy);
                    }
                    view.window.hover(x, y, false);
                }
            }
            Event::Release { .. } => self.drag = None,
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        if let (Some(view), Some(boot)) = (self.view.as_mut(), state.boot.as_ref()) {
            view.draw(&boot.content.ui, &mut state.assets, &mut state.text, &mut state.ui, frame);
        }
    }
}
